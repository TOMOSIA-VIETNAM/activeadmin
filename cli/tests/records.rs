use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Output, Stdio},
    thread,
    time::Duration,
};

const BASE: &str = "/backoffice/api/v1/tenants/north";
const AUTH: &str = "Bearer fixture-token";

fn cli(url: &str, locale: &str) -> Command {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_cargo-station"));
    cli.args(["station", "records"])
        .current_dir(std::env::temp_dir())
        .env("STATION_URL", url)
        .env("STATION_API_TOKEN", "fixture-token")
        .env("STATION_LOCALE", locale)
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
    command.env("STATION_MFA_TOKEN", "fixture-proof");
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
    assert!(error.contains("Station đã từ chối yêu cầu. (HTTP 403)"));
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
    assert_eq!(output.stderr, b"Station rejected the request. (HTTP 302)\n");
}

#[test]
fn credentials_and_input_are_validated_locally() {
    let url = "http://127.0.0.1:1/admin/api/v1";
    let mut command = cli(url, "vi");
    command.env_remove("STATION_API_TOKEN");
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
        b"Set STATION_URL to the full HTTP or HTTPS base URL of REST API v1.\n"
    );
}
