use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, ChildStdin, Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use serde_json::{json, Value};

const BASE: &str = "/backoffice/api/v1/tenants/north";
const AUTH: &str = "Bearer fixture-token";

fn cli(url: &str, locale: &str) -> Command {
    let mut cli = active_admin(url, locale);
    cli.arg("records");
    cli
}

fn active_admin(url: &str, locale: &str) -> Command {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_cargo-activeadmin"));
    cli.arg("activeadmin")
        .current_dir(std::env::temp_dir())
        .env("ACTIVEADMIN_URL", url)
        .env("ACTIVEADMIN_API_TOKEN", "fixture-token")
        .env("ACTIVEADMIN_LOCALE", locale)
        .env_remove("ACTIVEADMIN_MFA_TOKEN")
        .env_remove("STATION_URL")
        .env_remove("STATION_API_TOKEN")
        .env_remove("STATION_LOCALE")
        .env_remove("STATION_MFA_TOKEN")
        .env("NO_PROXY", "*");
    cli
}

fn invoke(mut cli: Command, args: &[&str], input: Option<&str>) -> Output {
    cli.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(input) = input {
        cli.stdin(Stdio::piped());
        let mut child = cli.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    } else {
        cli.output().unwrap()
    }
}

struct Request {
    line: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Request {
    fn read(socket: &mut TcpStream) -> Self {
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(socket);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let mut headers = Vec::new();
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).unwrap();
            if header == "\r\n" {
                break;
            }
            let (name, value) = header.split_once(':').unwrap();
            headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
        }
        let mut body = vec![
            0;
            headers
                .iter()
                .find(|(name, _)| name == "content-length")
                .map_or(0, |(_, value)| value.parse().unwrap())
        ];
        reader.read_exact(&mut body).unwrap();
        Self {
            line,
            headers,
            body: String::from_utf8(body).unwrap(),
        }
    }

    fn header(&self, key: &str) -> &str {
        self.headers
            .iter()
            .find(|(name, _)| name == key)
            .map_or("", |(_, value)| value.as_str())
    }
}

fn exchange(
    args: &[&str],
    input: Option<&str>,
    locale: &str,
    status: &str,
    extra: &str,
    response: &str,
) -> (Request, Output) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let mut command = cli(&format!("http://{addr}{BASE}/"), locale);
    command.env("ACTIVEADMIN_MFA_TOKEN", "fixture-proof");
    thread::scope(|scope| {
        let running = scope.spawn(move || invoke(command, args, input));
        let until = std::time::Instant::now() + Duration::from_secs(8);
        let socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if running.is_finished() || std::time::Instant::now() >= until {
                        panic!("CLI did not reach API: {:?}", running.join().unwrap());
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("{error}"),
            }
        };
        let mut socket = socket;
        let request = Request::read(&mut socket);
        write!(
            socket,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{response}",
            response.len()
        )
        .unwrap();
        drop(socket);
        drop(listener);
        (request, running.join().unwrap())
    })
}

#[test]
fn all_commands_use_the_scoped_rest_routes_and_emit_json() {
    let record = r#"{"id":42,"_version":3,"name":"Pencil"}"#;
    let patch = r#"{"name":"Pen","_version":3}"#;
    let page = r#"{"rows":[],"page":2,"per_page":20,"total":0,"total_pages":1,"more":false}"#;
    let spec = r#"{"openapi":"3.1.1","paths":{}}"#;
    let cases: &[(&[&str], _, _, _, _, _)] = &[
        (
            &["list", "products", "--per-page", "20", "--page", "2"],
            "GET",
            "/resources/products?page=2&per_page=20",
            None,
            "200 OK",
            page,
        ),
        (
            &["show", "products", "42"],
            "GET",
            "/resources/products/42",
            None,
            "200 OK",
            record,
        ),
        (
            &["create", "products", "--input", "-"],
            "POST",
            "/resources/products",
            Some(record),
            "201 Created",
            record,
        ),
        (
            &["update", "products", "42", "--input", "-"],
            "PATCH",
            "/resources/products/42",
            Some(patch),
            "200 OK",
            record,
        ),
        (
            &["delete", "products", "42"],
            "DELETE",
            "/resources/products/42",
            None,
            "204 No Content",
            "",
        ),
        (&["openapi"], "GET", "/openapi.json", None, "200 OK", spec),
    ];
    for (args, method, path, input, status, body) in cases {
        let (request, output) = exchange(args, *input, "vi", status, "", body);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(request.line, format!("{method} {BASE}{path} HTTP/1.1\r\n"));
        assert_eq!(request.header("authorization"), AUTH);
        assert_eq!(request.header("x-locale"), "vi");
        assert_eq!(request.header("x-mfa-token"), "fixture-proof");
        if let Some(input) = input {
            assert_eq!(request.header("content-type"), "application/json");
            assert_eq!(request.body, *input);
        }
        assert!(output.stderr.is_empty());
        let expected = if body.is_empty() { "null" } else { body };
        assert_eq!(output.stdout, format!("{expected}\n").as_bytes());
    }
}

#[test]
fn failures_keep_stdout_empty_and_report_the_localized_error() {
    let body = r#"{"message":"Token này không cấp quyền cho thao tác REST đó."}"#;
    let (_, output) = exchange(&["list", "products"], None, "vi", "403 Forbidden", "", body);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("ActiveAdmin đã từ chối yêu cầu. (HTTP 403)"));
    assert!(error.contains(body));
    assert!(!error.contains("fixture-token"));

    let (_, output) = exchange(
        &["openapi"],
        None,
        "en",
        "302 Found",
        "Location: http://127.0.0.1:1/other\r\n",
        "",
    );
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        output.stderr,
        b"ActiveAdmin rejected the request. (HTTP 302)\n"
    );
}

#[test]
fn credentials_and_input_are_validated_locally() {
    let url = "http://127.0.0.1:1/admin/api/v1";
    let mut command = cli(url, "vi");
    command.env_remove("ACTIVEADMIN_API_TOKEN");
    let output = invoke(command, &["openapi"], None);
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("bearer token hợp lệ"));

    let output = invoke(
        cli(url, "en"),
        &["create", "products", "--input", "-"],
        Some("[]"),
    );
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, b"Provide a JSON object as request input.\n");

    let output = invoke(cli(url, "en"), &["list", "products", "--page", "0"], None);
    assert!(!output.status.success());
    assert_eq!(
        output.stderr,
        b"Use positive integers for --page and --per-page.\n"
    );

    let output = invoke(cli("file:///tmp/admin", "en"), &["openapi"], None);
    assert!(!output.status.success());
    assert_eq!(
        output.stderr,
        b"Set ACTIVEADMIN_URL to the full HTTP or HTTPS base URL of REST API v1.\n"
    );

    // The token doesn't cross a network unencrypted.
    let output = invoke(
        cli("http://example.com/admin/api/v1", "en"),
        &["openapi"],
        None,
    );
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .starts_with("Use HTTPS for ACTIVEADMIN_URL."));
}

#[test]
fn settings_go_by_their_old_names_when_the_new_are_absent() {
    let refusal = |command| {
        let output = invoke(command, &["openapi"], None);
        assert!(!output.status.success());
        String::from_utf8(output.stderr).unwrap()
    };
    // An address that is refused before anything is sent.
    let far = "http://example.com/admin/api/v1";
    let old = |url: &str| {
        let mut command = cli(url, "en");
        for (name, value) in [
            ("URL", far),
            ("API_TOKEN", "fixture-token"),
            ("LOCALE", "vi"),
        ] {
            command.env(format!("STATION_{name}"), value);
        }
        command
    };
    let mut command = old("unused");
    for name in ["URL", "API_TOKEN", "LOCALE"] {
        command.env_remove(format!("ACTIVEADMIN_{name}"));
    }
    assert!(refusal(command).starts_with("Hãy dùng HTTPS cho ACTIVEADMIN_URL."));

    // A new one that is wrong is refused, not passed over.
    assert!(refusal(old("file:///tmp/admin")).starts_with("Set ACTIVEADMIN_URL"));
}

struct Mcp {
    child: Child,
    input: ChildStdin,
    responses: mpsc::Receiver<String>,
    id: u32,
}

impl Mcp {
    fn start(url: &str, options: &[&str]) -> Self {
        let mut child = active_admin(url, "vi")
            .arg("mcp")
            .args(options)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let (send, responses) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut mcp = Self {
            child,
            input,
            responses,
            id: 0,
        };
        let info = mcp.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "ActiveAdmin tests", "version": "1"},
            }),
        );
        assert_eq!(info["result"]["protocolVersion"], "2025-11-25", "{info}");
        assert!(info["result"]["capabilities"]["tools"].is_object());
        writeln!(
            mcp.input,
            "{}",
            json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized",
            })
        )
        .unwrap();
        mcp
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        writeln!(
            self.input,
            "{}",
            json!({
                "jsonrpc": "2.0", "id": self.id, "method": method, "params": params,
            })
        )
        .unwrap();
        let line = self
            .responses
            .recv_timeout(Duration::from_secs(12))
            .unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], self.id, "{response}");
        response
    }

    fn call(&mut self, name: &str, arguments: Value, success: bool) -> String {
        let response = self.request("tools/call", json!({"name": name, "arguments": arguments}));
        let result = &response["result"];
        assert_eq!(result["isError"], !success, "{response}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn expect_request(
    listener: &TcpListener,
    method: &str,
    path: &str,
    request_body: Option<Value>,
    status: &str,
    body: &str,
) {
    let until = std::time::Instant::now() + Duration::from_secs(8);
    let mut socket = loop {
        match listener.accept() {
            Ok((socket, _)) => break socket,
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    && std::time::Instant::now() < until =>
            {
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("Missing MCP request for {method} {path}: {error}"),
        }
    };
    let request = Request::read(&mut socket);
    assert_eq!(request.line, format!("{method} {BASE}{path} HTTP/1.1\r\n"));
    assert_eq!(request.header("authorization"), AUTH);
    assert_eq!(request.header("x-locale"), "vi");
    if let Some(expected) = request_body {
        assert_eq!(request.header("content-type"), "application/json");
        assert_eq!(
            serde_json::from_str::<Value>(&request.body).unwrap(),
            expected
        );
    } else {
        assert!(request.body.is_empty());
    }
    write!(
        socket,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ).unwrap();
}

#[test]
fn mcp_only_reads_unless_writes_are_allowed() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let contract = json!({
        "openapi": "3.1.1",
        "paths": {
            "/resources/products": {"get": {}, "post": {}},
            "/resources/products/{id}": {"get": {}, "patch": {}, "delete": {}},
        },
    })
    .to_string();
    thread::scope(|scope| {
        scope.spawn(|| {
            expect_request(&listener, "GET", "/openapi.json", None, "200 OK", &contract);
        });
        let mut mcp = Mcp::start(&format!("http://{addr}{BASE}/"), &[]);
        let listed = mcp.request("tools/list", json!({}));
        let names: Vec<&Value> = listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| &tool["name"])
            .collect();
        assert_eq!(
            names,
            [
                "activeadmin_openapi",
                "activeadmin_list_records",
                "activeadmin_get_record"
            ]
        );
        for name in [
            "activeadmin_create_record",
            "activeadmin_update_record",
            "activeadmin_delete_record",
            // The names they had before are no way around it.
            "station_create_record",
            "station_update_record",
            "station_delete_record",
        ] {
            let refused = mcp.call(name, json!({"resource":"products","id":1}), false);
            assert!(refused.contains("--allow-writes"), "{refused}");
        }
    });
    // Nothing else was asked of the panel.
    assert!(listener.accept().is_err());
}

#[test]
fn mcp_discovers_scoped_tools_and_rechecks_permissions_on_each_call() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let fixture = json!({
        "openapi": "3.1.1",
        "paths": {
            "/resources/categories": {"get": {}, "post": {}},
            "/resources/categories/{id}": {"get": {}, "patch": {}, "delete": {}},
            "/resources/products": {"get": {}},
            "/resources/products/{id}": {"get": {}},
        },
    });
    let record = r#"{"id":42,"name":"Pens"}"#;
    thread::scope(|scope| {
        scope.spawn(|| {
            let contract = fixture.to_string();
            for _ in 0..2 {
                expect_request(&listener, "GET", "/openapi.json", None, "200 OK", &contract);
            }
            expect_request(
                &listener,
                "GET",
                "/resources/products?page=2",
                None,
                "200 OK",
                r#"{"rows":[],"more":false}"#,
            );
            expect_request(
                &listener,
                "GET",
                "/resources/categories/42",
                None,
                "200 OK",
                record,
            );
            expect_request(
                &listener,
                "POST",
                "/resources/categories",
                Some(json!({"name":"Pens"})),
                "201 Created",
                record,
            );
            expect_request(
                &listener,
                "PATCH",
                "/resources/categories/42",
                Some(json!({"name":"Pens","_version":3})),
                "200 OK",
                record,
            );
            expect_request(
                &listener,
                "DELETE",
                "/resources/categories/42",
                None,
                "204 No Content",
                "",
            );
            expect_request(
                &listener,
                "DELETE",
                "/resources/products/42",
                None,
                "403 Forbidden",
                r#"{"message":"Token này không cấp quyền."}"#,
            );
            expect_request(
                &listener,
                "GET",
                "/resources/products",
                None,
                "401 Unauthorized",
                r#"{"message":"Phiên không hợp lệ"}"#,
            );
        });
        let mut mcp = Mcp::start(&format!("http://{addr}{BASE}/"), &["--allow-writes"]);
        let listed = mcp.request("tools/list", json!({}));
        let tools = listed["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 6);
        let tool = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap();
        let resources = |name| &tool(name)["inputSchema"]["properties"]["resource"]["enum"];
        assert_eq!(
            resources("activeadmin_list_records"),
            &json!(["categories", "products"])
        );
        assert_eq!(
            resources("activeadmin_delete_record"),
            &json!(["categories"])
        );
        assert_eq!(
            tool("activeadmin_delete_record")["annotations"]["destructiveHint"],
            true
        );
        assert_eq!(
            tool("activeadmin_list_records")["annotations"]["readOnlyHint"],
            true
        );
        assert!(tool("activeadmin_list_records")["description"]
            .as_str()
            .unwrap()
            .contains("Đọc một trang"));

        let invalid = mcp.request(
            "tools/call",
            json!({"name":"activeadmin_list_records","arguments":{"resource":"products","page":0}}),
        );
        assert_eq!(invalid["error"]["code"], -32602);
        let invalid_id = mcp.request(
            "tools/call",
            json!({"name":"activeadmin_get_record","arguments":{"resource":"products","id":"../openapi.json"}}),
        );
        assert_eq!(invalid_id["error"]["code"], -32602);
        let openapi = mcp.call("activeadmin_openapi", json!({}), true);
        assert_eq!(serde_json::from_str::<Value>(&openapi).unwrap(), fixture);
        assert!(mcp
            .call(
                "activeadmin_list_records",
                json!({"resource":"products","page":2}),
                true
            )
            .contains("rows"));
        assert_eq!(
            mcp.call(
                // By the name it had before.
                "station_get_record",
                json!({"resource":"categories","id":42}),
                true
            ),
            record
        );
        assert_eq!(
            mcp.call(
                "activeadmin_create_record",
                json!({"resource":"categories","data":{"name":"Pens"}}),
                true
            ),
            record
        );
        assert_eq!(
            mcp.call(
                "activeadmin_update_record",
                json!({"resource":"categories","id":"42","data":{"name":"Pens","_version":3}}),
                true
            ),
            record
        );
        assert_eq!(
            mcp.call(
                "activeadmin_delete_record",
                json!({"resource":"categories","id":42}),
                true
            ),
            "null"
        );
        let denied = mcp.call(
            "activeadmin_delete_record",
            json!({"resource":"products","id":42}),
            false,
        );
        assert!(
            denied.contains("HTTP 403") && denied.contains("không cấp quyền"),
            "{denied}"
        );
        assert!(mcp
            .call(
                "activeadmin_list_records",
                json!({"resource":"products"}),
                false
            )
            .contains("HTTP 401"));
    });
}
