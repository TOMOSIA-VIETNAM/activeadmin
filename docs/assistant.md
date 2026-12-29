# Panel assistant

Add a read-only chat button to your panel, answered by a model you call. Users can
ask a general question, or attach context from a list or record page you opted in.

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

## What can be shared

Declare each resource with up to 12 fields: text, numeric, boolean, choice or date
fields shown on a list or record page. `mount` checks names, duplicates and kinds.

The list is an upper bound: the user's permissions, tenant membership, row rules
and field visibility apply on every request.

| Attached from | The context holds |
|---|---|
| A record | Its ID and the allowed, visible detail fields. |
| A list | Up to five rows with IDs and visible list fields, plus the total if the resource counts rows. |

A list overview uses the default list, default filters included, not the filters
you've set in the browser. Strings are cut at 512 characters. Attaching is
unchecked when the chat opens.

## Your callback

It gets the user PID, tenant, locale, up to four previous exchanges and the new
question. The panel waits up to 30 seconds and shows the reply as plain text.
Closing the dialog or changing page clears the transcript.

You manage credentials, model choice, retention and rate limits. Treat questions,
earlier replies and field values as untrusted model input, and keep provider keys
on the server.

The assistant only answers. Use the panel's forms and actions to change data.
