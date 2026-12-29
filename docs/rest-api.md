# REST API v1

Give other programs JSON access to your resources. You enable the API on the
panel, say which operations each resource exposes, and check the bearer token
yourself:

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

Your verifier returns the owner's user PID and the credential's grants, or `None`
for an invalid, expired or revoked one. Your app owns token issuance, storage,
expiry and revocation. It gets ActiveAdmin's `Context` for the identity database;
Loco apps reach their `AppContext` with `ctx.host::<AppContext>()`.

Clients send `Authorization: Bearer <token>` with every request. REST v1 has its
own verifier; the browser panel keeps its sign-in.

## Who may do what

An operation must be granted by the API declaration, the credential **and** the
panel, and all operations also need `Action::Read`.

- `mount` rejects empty declarations, duplicate or unknown resource names and
  unsupported operations. Names are ASCII letters, digits, hyphens and
  underscores.
- **Tenants:** bind the credential with `.tenant(key)` and use
  `/backoffice/api/v1/tenants/{key}` as the base. The owner must still be a
  member.
- **MFA:** return `.session(verified_session_id)` with the session identifier of
  the panel's proof. The request must carry that session's `X-MFA-Token`.

## Endpoints

Paths are relative to `/backoffice/api/v1` or the tenant's base.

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

### Lists

Lists use the resource's default sort and page settings. `page` starts at 1, and
`per_page` must be a size the resource allows. With countless pagination, `total`
and `total_pages` are `null`; use `more`.

With [cursor pagination](lists.md#cursor-pagination) the answer also has
`cursors`: `{ "next": "…", "previous": "…" }`, `null` where there is no page. Ask
with `?cursor=`, keeping `per_page`; `page` above 1 is refused, and it is always
1.

### Writing

Send a JSON object with `Content-Type: application/json`, with only direct
writable fields. With optimistic locking, pass the last `_version` in `PATCH`.
Writes use the panel's validations, hooks and history, and `DELETE` follows the
trash setting.

Row rules and list or record field visibility apply, so a field whose visibility
varies by row can be missing from some records. Trashed records aren't returned.
Custom actions, nested writes, `through` editing and token administration are not
part of v1.

### Errors

Errors have a `message` and may have per-field `errors`.

| Status | Meaning |
|---|---|
| 401 | No valid credential. |
| 403 | Outside the caller's grants. |
| 404 | Unexposed or inaccessible record. |
| 409 | Conflicting version. |
| 422 | Validation error. |

Send `X-Locale` to get another configured language.

## Command-line client

```sh
cargo install activeadmin-cli

export ACTIVEADMIN_URL=https://example.com/backoffice/api/v1

cargo activeadmin records list products --page 2 --per-page 20
cargo activeadmin records show products 42
cargo activeadmin records create products --input product.json
printf '%s\n' '{"name":"Pencil","_version":3}' |
  cargo activeadmin records update products 42 --input -
cargo activeadmin records delete products 42
cargo activeadmin records openapi > openapi.json
```

It works from any directory, using the API you enabled above, with the same
grants and rules.

| Variable | What it is |
|---|---|
| `ACTIVEADMIN_URL` | Full API base URL, with `/tenants/{key}` for a tenant. Must be `https`, except `localhost`, `127.0.0.1` and `::1`, since every request carries the token. |
| `ACTIVEADMIN_API_TOKEN` | The token. |
| `ACTIVEADMIN_MFA_TOKEN` | The session proof, when required. |
| `ACTIVEADMIN_LOCALE` | `vi` for Vietnamese messages and responses; English by default. |

`create` and `update` read a JSON object from `--input <file>`, or stdin with
`--input -`. Lists print one page with the pagination fields. Success prints JSON
to stdout (`delete` prints `null`). Errors go to stderr with a nonzero exit, and
HTTP errors include the status and any JSON error.
