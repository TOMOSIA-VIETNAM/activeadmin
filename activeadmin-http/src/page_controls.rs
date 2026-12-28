use std::{future::Future, pin::Pin};

use serde_json::{json, Value};

use super::{auth::Admin, AppState};
use activeadmin_core::{resource::page_controls::Item, PageControls};

pub(super) fn present<'a>(
    admin: &'a Admin,
    state: &'a AppState,
    controls: &'a PageControls,
    actions: &'a [Value],
) -> Pin<Box<dyn Future<Output = Vec<Value>> + Send + 'a>> {
    Box::pin(async move {
        let mut shown = Vec::new();
        let label = |text: &str| admin.lang.messages.menu_label(text);
        for control in &controls.items {
            if let Some(check) = &control.visible {
                if !check(state.ctx.clone(), admin.pid.clone()).await {
                    continue;
                }
            }
            let item = match &control.item {
                Item::Builtin(key) => json!({ "kind": "builtin", "key": key }),
                Item::Link { label: text, href } => {
                    json!({ "kind": "link", "label": label(text), "href": href })
                }
                Item::Action(key) => {
                    if !actions.iter().any(|action| action["key"] == *key) {
                        continue;
                    }
                    json!({ "kind": "action", "key": key })
                }
                Item::Group {
                    label: text,
                    controls,
                } => {
                    let items = present(admin, state, controls, actions).await;
                    if items.is_empty() {
                        continue;
                    }
                    json!({ "kind": "group", "label": label(text), "items": items })
                }
            };
            shown.push(item);
        }
        shown
    })
}
