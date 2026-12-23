//! Local MCP server. REST v1 determines the tools and authorizes every call.

use std::{collections::BTreeMap, num::NonZeroU64};

use reqwest::Method;
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
        PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
    },
    service::{RequestContext, RoleServer},
    transport::stdio,
    ErrorData, ServerHandler, ServiceExt,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::api::{self, Api, Catalog, Target};

pub(crate) async fn run(args: &[&str]) -> Result<(), String> {
    let (locale, messages) = api::messages();
    match args {
        ["--help" | "-h" | "help"] => {
            println!("{}", messages.mcp("usage"));
            Ok(())
        }
        [] | ["--allow-writes"] => {
            let api = Api::from_env(&locale, messages)?;
            let failure = api.messages.mcp("stream").to_string();
            let writes = !args.is_empty();
            Server { api, writes }
                .serve(stdio())
                .await
                .map_err(|_| failure.clone())?
                .waiting()
                .await
                .map_err(|_| failure)?;
            Ok(())
        }
        _ => Err(messages.mcp("usage").into()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    OpenApi,
    List,
    Get,
    Create,
    Update,
    Delete,
}

impl Operation {
    const RECORDS: [Self; 5] = [
        Self::List,
        Self::Get,
        Self::Create,
        Self::Update,
        Self::Delete,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::OpenApi => "activeadmin_openapi",
            Self::List => "activeadmin_list_records",
            Self::Get => "activeadmin_get_record",
            Self::Create => "activeadmin_create_record",
            Self::Update => "activeadmin_update_record",
            Self::Delete => "activeadmin_delete_record",
        }
    }

    /// Whether a tool call by `name` is for this. The tools were called
    /// `station_...` before.
    fn is_called(self, name: &str) -> bool {
        let now = self.name();
        name == now || name.strip_prefix("station") == now.strip_prefix("activeadmin")
    }

    fn method(self) -> Method {
        match self {
            Self::OpenApi | Self::List | Self::Get => Method::GET,
            Self::Create => Method::POST,
            Self::Update => Method::PATCH,
            Self::Delete => Method::DELETE,
        }
    }

    fn needs_id(self) -> bool {
        matches!(self, Self::Get | Self::Update | Self::Delete)
    }

    fn takes_data(self) -> bool {
        matches!(self, Self::Create | Self::Update)
    }

    /// Whether it changes records: offered only with `--allow-writes`.
    fn writes(self) -> bool {
        self.method() != Method::GET
    }

    fn tool(self, resources: &[&str], messages: &Catalog) -> Tool {
        let mut fields = Map::new();
        let mut required = Vec::new();
        if self != Self::OpenApi {
            fields.insert(
                "resource".into(),
                json!({"type": "string", "enum": resources}),
            );
            required.push("resource");
        }
        if self.needs_id() {
            fields.insert("id".into(), json!({"type": ["string", "integer"]}));
            required.push("id");
        }
        if self.takes_data() {
            fields.insert("data".into(), json!({"type": "object"}));
            required.push("data");
        }
        if self == Self::List {
            for key in ["page", "per_page"] {
                fields.insert(key.into(), json!({"type": "integer", "minimum": 1}));
            }
        }
        let schema = Map::from_iter([
            ("type".into(), json!("object")),
            ("properties".into(), Value::Object(fields)),
            ("required".into(), json!(required)),
            ("additionalProperties".into(), Value::Bool(false)),
        ]);
        Tool::new(self.name(), messages.mcp(self.name()).to_string(), schema).with_annotations(
            ToolAnnotations::new()
                .read_only(self.method() == Method::GET)
                .destructive(matches!(self, Self::Update | Self::Delete)),
        )
    }
}

#[derive(Deserialize)]
struct Contract {
    paths: BTreeMap<String, Map<String, Value>>,
}

impl Contract {
    fn resources(&self, operation: Operation) -> Vec<&str> {
        let prefix = "/resources/";
        let method = operation.method().as_str().to_ascii_lowercase();
        self.paths
            .iter()
            .filter(|(_, item)| item.contains_key(&method))
            .filter_map(|(path, _)| {
                let name = path.strip_prefix(prefix)?;
                let name = if operation.needs_id() {
                    name.strip_suffix("/{id}")?
                } else {
                    name
                };
                (!name.is_empty() && !name.contains('/')).then_some(name)
            })
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RecordId {
    Number(i64),
    Text(String),
}

impl RecordId {
    fn into_string(self) -> String {
        match self {
            Self::Number(id) => id.to_string(),
            Self::Text(id) => id,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
    resource: Option<String>,
    id: Option<RecordId>,
    data: Option<Map<String, Value>>,
    page: Option<NonZeroU64>,
    per_page: Option<NonZeroU64>,
}

impl Arguments {
    fn validate(&self, operation: Operation, messages: &Catalog) -> Result<(), ErrorData> {
        if self.resource.is_some() != (operation != Operation::OpenApi)
            || self.id.is_some() != operation.needs_id()
            || self.data.is_some() != operation.takes_data()
            || (operation != Operation::List && (self.page.is_some() || self.per_page.is_some()))
        {
            return Err(ErrorData::invalid_params(
                messages.mcp("arguments").to_string(),
                None,
            ));
        }
        Ok(())
    }
}

struct Server {
    api: Api,
    writes: bool,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(self.api.messages.mcp("instructions"))
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let messages = &self.api.messages;
        let document = self
            .api
            .send(Method::GET, &Target::default(), None)
            .await
            .map_err(|error| ErrorData::internal_error(error, None))?;
        let contract: Contract = serde_json::from_str(document.get())
            .map_err(|_| ErrorData::internal_error(messages.mcp("contract").to_string(), None))?;
        let mut tools = vec![Operation::OpenApi.tool(&[], messages)];
        for operation in Operation::RECORDS {
            if operation.writes() && !self.writes {
                continue;
            }
            let resources = contract.resources(operation);
            if !resources.is_empty() {
                tools.push(operation.tool(&resources, messages));
            }
        }
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let messages = &self.api.messages;
        let operation = [Operation::OpenApi]
            .into_iter()
            .chain(Operation::RECORDS)
            .find(|operation| operation.is_called(&request.name))
            .ok_or_else(|| ErrorData::invalid_params(messages.mcp("tool").to_string(), None))?;
        if operation.writes() && !self.writes {
            let refused = ContentBlock::text(messages.mcp("read_only"));
            return Ok(CallToolResult::error(vec![refused]).into());
        }
        let args: Arguments = serde_json::from_value(Value::Object(
            request.arguments.unwrap_or_default(),
        ))
        .map_err(|_| ErrorData::invalid_params(messages.mcp("arguments").to_string(), None))?;
        args.validate(operation, messages)?;
        let id = args.id.map(RecordId::into_string);
        let record = args.resource.as_deref().map(|name| (name, id.as_deref()));
        let mut target = Target::new(record, messages)
            .map_err(|error| ErrorData::invalid_params(error, None))?;
        target.page = args.page;
        target.per_page = args.per_page;
        let body = args
            .data
            .map(|data| serde_json::to_vec(&data))
            .transpose()
            .map_err(|_| ErrorData::invalid_params(messages.mcp("arguments").to_string(), None))?;
        Ok(
            match self.api.send(operation.method(), &target, body).await {
                Ok(body) => CallToolResult::success(vec![ContentBlock::text(body.get())]),
                Err(error) => CallToolResult::error(vec![ContentBlock::text(error)]),
            }
            .into(),
        )
    }
}
