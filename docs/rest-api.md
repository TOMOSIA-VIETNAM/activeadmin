# REST API v1

Enable the versioned JSON API on a panel and declare the operations each
resource exposes. The host verifies bearer credentials and supplies an
existing user PID together with the credential's grants. The verifier receives
ActiveAdmin's `Context` for the identity database. Loco apps can access their
full `AppContext` using `ctx.host::<AppContext>()`.

```rust
use activeadmin::{Action, ActiveAdmin, RestApi, RestToken};

let api = RestApi::new(|ctx, bearer| async move {
    // Application code checks the credential and returns its owner and grants.
    let credential = verify_integration_token(&ctx, &bearer).await?;
    Some(
        RestToken::new(credential.user_pid)
            .allow("products", &[Action::Read, Action::Update]),
    )
})
.resource("products", &[Action::Read, Action::Create, Action::Update]);

let active_admin = ActiveAdmin::new("Back office")
    .path("/backoffice")
    .authorize(authorize_staff)
    .resource(products_resource())
    .rest_api(api);
```

The sample models a credential stored with read and update access to products.
Use the grants assigned to each credential in your own verifier. The host owns
token issuance, secure storage, expiry, and revocation. Return `None` for an
invalid, expired, or revoked credential. Clients send
`Authorization: Bearer <token>` with every request. REST v1 has its own
credential verifier. The browser panel keeps its existing sign-in.

An operation must be granted by the API declaration, the credential, and the
panel. All operations also require `Action::Read`. Mount rejects empty
declarations, duplicate or unknown resource names, and unsupported operation
lists. Resource names use ASCII letters, digits, hyphens, and underscores.
For a tenant panel, bind the credential with `.tenant(key)` and use
`/backoffice/api/v1/tenants/{key}` as the API base. The owner must still be a
member of that tenant. When the panel uses MFA, return
`.session(verified_session_id)` with the session identifier used for the
panel's proof. The request must carry that session's `X-MFA-Token`.

## Endpoints

Paths below are relative to `/backoffice/api/v1` or the tenant's API base.

| Method | Path | Response |
| --- | --- | --- |
| GET | `/openapi.json` | OpenAPI 3.1 document for the current credential and user |
| GET | `/resources/{name}` | Page with `rows`, `page`, `per_page`, `total`, `total_pages`, and `more` |
| GET | `/resources/{name}/{id}` | Record |
| POST | `/resources/{name}` | Created record and HTTP 201 |
| PATCH | `/resources/{name}/{id}` | Updated record |
| DELETE | `/resources/{name}/{id}` | HTTP 204 |

```sh
curl -H "Authorization: Bearer $ACTIVEADMIN_API_TOKEN" \
  'https://example.com/backoffice/api/v1/resources/products?page=1&per_page=20'
```

Lists use the resource's default sort and pagination settings. `page` starts
at 1, and `per_page` must match an allowed size for the resource. When the
resource uses countless pagination, `total` and `total_pages` are `null`.
Use `more` to tell whether another page exists.

A resource with [cursor pagination](lists.md#cursor-pagination) answers with
`cursors` too: `{ "next": "…", "previous": "…" }`, `null` where there is no
page that way. Ask for one with `?cursor=`, keeping `per_page`; `page` above 1
is refused. `total` and `total_pages` are `null`, and `page` is always 1.

The API applies the panel's row rules and index or detail field visibility.
Field visibility that varies by row can omit a documented field from individual
records. Send a JSON object with `Content-Type: application/json` for POST
and PATCH. Include only direct writable fields. With optimistic locking,
pass the last read `_version` in PATCH. Writes use the panel's validations,
hooks, and history. DELETE uses the configured trash behavior. Trashed records
are omitted from reads. Custom actions, nested writes, editing through tables,
and token administration are outside v1.

Error responses contain a `message` and may include per-field `errors`.
Requests without a valid credential receive 401, and requests outside the
caller's grants receive 403. Unexposed or inaccessible records return 404.
Validation errors return 422, and conflicting versions return 409. Use the
panel's locale header `X-Locale` to request a configured language.

## Command-line client

Install the CLI with `cargo install activeadmin-cli`.
Use `cargo activeadmin records` from any directory. Set `ACTIVEADMIN_URL` to the
full REST API base URL and supply `ACTIVEADMIN_API_TOKEN` through the
environment. The URL must be `https`; plain `http` is accepted only for
`localhost`, `127.0.0.1` and `::1`, since every request carries the token. The
MCP server follows the same rule. For a tenant panel, include `/tenants/{key}`
in the base URL. Set `ACTIVEADMIN_MFA_TOKEN` when the server requires a session
proof. Use `ACTIVEADMIN_LOCALE=vi` for Vietnamese CLI messages and API responses
on a panel configured for Vietnamese. The default locale is English.

```sh
export ACTIVEADMIN_URL=https://example.com/backoffice/api/v1

cargo activeadmin records list products --page 2 --per-page 20
cargo activeadmin records show products 42
cargo activeadmin records create products --input product.json
printf '%s\n' '{"name":"Pencil","_version":3}' |
  cargo activeadmin records update products 42 --input -
cargo activeadmin records delete products 42
cargo activeadmin records openapi > openapi.json
```

Create and update read a JSON object from the file named by `--input`, or from
stdin with `--input -`. Include the last observed `_version` when the resource
uses optimistic locking. Lists return one page and retain the server's
pagination fields. Successful commands print JSON to stdout. Delete prints
`null` when the server returns HTTP 204. Errors go to stderr and set a nonzero
exit status. For HTTP errors, stderr includes the status code and any JSON
error supplied by ActiveAdmin.

The CLI uses the panel's REST declarations. Enable and validate them at
mount as shown above. The API enforces credential grants and the panel's
authorization, row rules, field visibility, and write behavior for every command.
