# Panel assistant

Enable read-only chat with a host-provided model callback. The assistant button
appears on authenticated panel pages. Users can ask a general question or
choose to attach context on an opted-in list or record page.

```rust
use activeadmin::{ActiveAdmin, Assistant};

let assistant = Assistant::new(|request| async move {
    // Application code calls its chosen model and returns a text answer.
    complete_chat(request.messages, request.context, request.locale)
        .await
        .ok()
})
.resource("products", &["name", "price", "status"]);

let active_admin = ActiveAdmin::new("Back office")
    .authorize(authorize_staff)
    .resource(products_resource())
    .assistant(assistant);
```

Declare each resource and up to 12 fields to share. Mount checks resource
names, duplicates and field kinds. Use scalar text, numeric, boolean, choice
and date fields visible on a list or record page. The configured fields are
an upper bound. ActiveAdmin applies the authenticated user's resource
permissions, tenant membership, row restrictions, and field visibility on each
request.

When the user attaches a record, the context contains its ID and the allowed,
visible detail fields. An overview contains up to five rows with their IDs and
visible list fields. It uses the resource's default list, including its
configured default filters, and supplies the total when the resource counts
rows. String values are limited to 512 characters. The attachment stays
unchecked when opening chat, and the overview is based on the default list. The browser's temporary filters apply only to the panel list.

The host callback receives the current user PID, tenant, locale, up to four
previous exchanges and the new question. ActiveAdmin waits up to 30 seconds for
a reply and displays it as plain text. Closing the dialog or changing pages
clears its transcript. The host manages credentials, model selection, retention
and rate limits. Treat questions, prior replies and attached field values as
untrusted model input. Keep provider credentials on the server.

The assistant supplies data for answers. Use the panel's forms and actions to
make changes.
