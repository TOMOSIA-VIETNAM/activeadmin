# MCP server

Let an AI client such as Claude Desktop or Cursor work with your panel's data. The
server runs as a local subprocess of the client and talks to the panel's
[REST API v1](rest-api.md), so first:

1. Enable the REST API and declare the resources at `mount`.
2. Create a scoped REST credential for the panel user whose permissions the client
   should use.

## Connect a client

Install the binary with `cargo install activeadmin-cli`, then configure your
client to run `cargo-activeadmin mcp` over stdio. In the `mcpServers` format:

```json
{
  "mcpServers": {
    "activeadmin": {
      "command": "cargo-activeadmin",
      "args": ["mcp"],
      "env": {
        "ACTIVEADMIN_URL": "https://example.com/backoffice/api/v1",
        "ACTIVEADMIN_API_TOKEN": "<scoped REST credential>",
        "ACTIVEADMIN_LOCALE": "en"
      }
    }
  }
}
```

If the binary is outside your client's PATH, use its absolute path.

**The server only reads by default.** To let the client create, update and delete,
use `"args": ["mcp", "--allow-writes"]`.

- `ACTIVEADMIN_URL` must be `https`, except on `localhost`, `127.0.0.1` or `::1`.
  For a tenant-bound token, include `/tenants/{key}`.
- With MFA, give the verified session's proof in `ACTIVEADMIN_MFA_TOKEN`.
- `ACTIVEADMIN_LOCALE=vi` gives Vietnamese tool descriptions and responses, if the
  panel has that locale.

## Use the tools

| Tool | Arguments | Result |
| --- | --- | --- |
| `activeadmin_openapi` | | Operations and fields available to the credential |
| `activeadmin_list_records` | `resource`, optional `page` and `per_page` | One page and its pagination fields |
| `activeadmin_get_record` | `resource`, `id` | One record |
| `activeadmin_create_record` | `resource`, `data` | Created record |
| `activeadmin_update_record` | `resource`, `id`, `data` | Updated record |
| `activeadmin_delete_record` | `resource`, `id` | JSON `null` on success |

The last three are listed, and callable, only with `--allow-writes`.

Each tool only offers the resources the credential's OpenAPI document declares.
Pass a JSON object as `data`, with the last `_version` when the resource uses
optimistic locking.

The REST endpoint rechecks token scope, permissions, row rules and field
visibility on every call, so a revoked credential loses access on the next one.
Writes use the resource's hooks, history and trash. Your app owns token issuance,
revocation and rate limits.
