# MCP server

Run Station as a local MCP subprocess in a client such as Claude Desktop or
Cursor. The MCP server connects to the station's [REST API v1](rest-api.md).
Enable the REST API and declare the resources at mount. Provision a scoped REST
credential for the panel user whose permissions the client should use.

## Connect a client

Install the binary with `cargo install activeadmin-cli`.
Configure the client to run `cargo-activeadmin mcp` over stdio. This example uses
the `mcpServers` configuration format. Set the command to the binary's
absolute path if it is outside your client's PATH.

The server only reads by default. To let the client create, update and delete
records too, use `"args": ["mcp", "--allow-writes"]`. `STATION_URL` must be
`https`, except on `localhost`, `127.0.0.1` or `::1`.

```json
{
  "mcpServers": {
    "station": {
      "command": "cargo-activeadmin",
      "args": ["mcp"],
      "env": {
        "STATION_URL": "https://example.com/backoffice/api/v1",
        "STATION_API_TOKEN": "<scoped REST credential>",
        "STATION_LOCALE": "en"
      }
    }
  }
}
```

For a tenant-bound token, include `/tenants/{key}` in `STATION_URL`. If
the station requires MFA, supply the verified session's proof through
`STATION_MFA_TOKEN`. Set `STATION_LOCALE=vi` to use Vietnamese tool descriptions
and request Vietnamese responses from a station configured for that locale.

## Use the tools

| Tool | Arguments | Result |
| --- | --- | --- |
| `station_openapi` | | Operations and fields available to the credential |
| `station_list_records` | `resource`, optional `page` and `per_page` | One page and its pagination fields |
| `station_get_record` | `resource`, `id` | One record |
| `station_create_record` | `resource`, `data` | Created record |
| `station_update_record` | `resource`, `id`, `data` | Updated record |
| `station_delete_record` | `resource`, `id` | JSON `null` on success |

The last three are listed, and can be called, only with `--allow-writes`.

Tool discovery requests the caller's OpenAPI document and limits each tool's
resource choices to operations declared there. Pass a JSON object as `data`
for create and update. Include the last observed `_version` in `data` when
a resource uses optimistic locking. The REST endpoint rechecks token scope,
resource permissions, row rules and field visibility on each call. A revoked
credential loses access on the next request. Writes use the existing hooks,
history and trash behavior of the resource.

The host owns token issuance, revocation and HTTP rate limits. The local
subprocess uses the existing bearer credential and app mount.
