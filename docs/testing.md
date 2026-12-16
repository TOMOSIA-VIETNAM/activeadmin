# Testing the panel

Enable the `testing` feature for your app's tests. Use the same version or
Git revision for the normal and dev dependencies.

```toml
[dev-dependencies]
stationmaster = { git = "https://github.com/tungnt1203/stationmaster", features = ["testing"] }
```

`Client::mount(station, &ctx)` mounts the panel using your Loco test context.
It returns declaration errors immediately. If your app has already mounted
the panel, use `Client::new(router, &ctx)`.

Use `.as_user(pid)` with a user ID from your fixtures. This builds the Loco
JWT using your test configuration and sends it in the configured bearer
header, cookie or query parameter. The panel checks authorization, row and
field access as usual. Leave the user unset to test anonymous requests.
Use `.locale("vi")` to ask for Vietnamese responses on panels that offer it.

```rust
use serde_json::json;
use stationmaster::testing::{ActionRequest, Client};

let admin = Client::mount(station, &ctx)?.as_user("admin-pid");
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

Request methods return the HTTP status and body together. The status lets
assertions cover refusals like 403 and 422. JSON responses are parsed, plain
text is a JSON string, and an empty body is `Value::Null`. A problem
constructing the request or reading its response is returned as a Rust error.
