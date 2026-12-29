# Testing the panel

Test your panel's permissions, forms and actions from your app's tests, over the same
HTTP API the panel uses.

## Set up

Enable the `testing` feature, with the same version or Git revision as your normal
dependency:

```toml
[dev-dependencies]
activeadmin = { version = "0.3", features = ["testing"] }
```

## Send requests

```rust
use serde_json::json;
use activeadmin::testing::{ActionRequest, Client};

let admin = Client::mount(active_admin, &ctx)?.as_user("admin-pid");
let (status, row) = admin.create("products", json!({
    "name": "Keyboard",
    "price": 20,
    "status": "draft"
})).await?;
assert_eq!(status.as_u16(), 201);

let (status, page) = admin.list("products", &[("q", "Keyboard")]).await?;
assert!(status.is_success(), "{page}");

let id = serde_json::from_value(row["id"].clone())?;
let (status, result) = admin.action("products", "publish", ActionRequest {
    ids: &[id],
    input: serde_json::from_value(json!({ "note": "Reviewed" }))?,
    confirmation: "PUBLISH",
}).await?;
assert!(status.is_success(), "{result}");
```

- `Client::mount(active_admin, &ctx)` mounts the panel with your Loco test context and
  returns declaration errors at once. If your app already mounted it, use
  `Client::new(router, &ctx)`.
- `.as_user(pid)` takes a user ID from your fixtures. It builds the Loco JWT from your
  test configuration and sends it in the configured header, cookie or query parameter,
  so authorization, row and field access apply as usual. Leave it out to test anonymous
  requests.
- `.locale("vi")` asks for Vietnamese responses, on panels that offer it.

Each request method returns the HTTP status and body, so you can assert refusals such as
403 and 422. JSON is parsed, plain text is a JSON string, and an empty body is
`Value::Null`. A problem building the request or reading the response is a Rust error.
