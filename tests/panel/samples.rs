//! What the server sends, written as TypeScript for `tsc` to check against the frontend's types.
//! `UPDATE_SAMPLES=1 cargo test --test panel samples` rewrites the file.

mod panel;
mod tables;

use axum::http::StatusCode;
use serde_json::{json, Map, Value};

use crate::support::App;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/activeadmin-ui/frontend/src/api/samples.ts"
);

const HEADER: &str = "\
// Written by `tests/panel/samples.rs`: what the server really sends, checked against the types by \
`tsc`.
import type { ActionDone, Card, Choice, Field, List, Meta, Row } from './api';
import type { Group } from '../app/GlobalSearch';
import type { Loaded } from '../features/dashboard/Dashboard';
import type { SavedView } from '../features/list/savedViews';
import type { Level } from '../features/list/tree';
import type { FacetCounts } from '../features/list/facets';
import type { Offered as AttachOffered } from '../features/list/AttachDialog';
import type { Result as BulkEditResult } from '../features/list/BulkEdit';
import type { Result as BulkDeleteResult } from '../features/list/BulkDelete';
import type { Offered as DateOffered } from '../features/list/DateHierarchy';
import type { Impact } from '../features/list/deleteImpact';
import type { Counts } from '../features/list/Distribution';
import type { Preview as ImportPreview } from '../features/list/ImportDialog';
import type { Result as CalendarResult } from '../features/list/ListCalendar';
import type { Preview as RecordPreview } from '../features/list/RecordPreview';
import type { Page as NoticePage } from '../features/notifications/Notifications';
import type { Page as PivotPage } from '../features/record/AssociationTable';
import type { Page as AuditPage } from '../features/record/AuditLog';
import type { Page as CommentPage } from '../features/record/Comments';
import type { Entry } from '../features/record/History';
import type { Taken } from '../features/record/useRecordLock';
import type { Version } from '../features/record/Versions';
import type { Locale } from '../lib/i18n';
import type { Configuration } from '../pages/StatusPage';
";

/// The wording kept in the locale sample; the rest changes with every new text.
const MESSAGES: [&str; 2] = ["language.name", "dashboard.recent_actions"];

/// The most choices a field keeps in a sample: a `country` field has hundreds.
const CHOICES: usize = 3;

/// Keys sorted, and long lists of choices cut short.
fn settled(value: Value) -> Value {
    match value {
        Value::Array(items) => items.into_iter().map(settled).collect(),
        Value::Object(object) => {
            let mut entries: Vec<_> = object.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let entries = entries.into_iter().map(|(key, mut value)| {
                if let Some(choices) = value.as_array_mut().filter(|_| key == "options") {
                    choices.truncate(CHOICES);
                }
                (key, settled(value))
            });
            Value::Object(entries.collect::<Map<_, _>>())
        }
        other => other,
    }
}

struct Samples {
    app: App,
    text: String,
}

impl Samples {
    fn add(&mut self, name: &str, kind: &str, value: Value) {
        let value = serde_json::to_string_pretty(&settled(value)).unwrap();
        self.text.push_str(&format!(
            "\nexport const {name} = {value} satisfies {kind};\n"
        ));
    }

    async fn answer(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let url = format!("/admin/api/{path}");
        let (status, answer) = self.app.send(method, &url, Some("admin"), body, None).await;
        assert!(status.is_success(), "{method} {url}: {status} {answer}");
        assert_ne!(status, StatusCode::NO_CONTENT, "{method} {url}");
        answer
    }

    async fn get(&mut self, name: &str, kind: &str, path: &str) {
        let answer = self.answer("GET", path, None).await;
        self.add(name, kind, answer);
    }

    async fn post(&mut self, name: &str, kind: &str, path: &str, body: Value) {
        let answer = self.answer("POST", path, Some(body)).await;
        self.add(name, kind, answer);
    }

    /// Like [`Samples::post`], with what the server makes up at `at` replaced by `fixed`.
    async fn post_fixed(&mut self, name: &str, path: &str, body: Value, kind: &str, at: &str) {
        let mut answer = self.answer("POST", path, Some(body)).await;
        fix(&mut answer, at);
        self.add(name, kind, answer);
    }
}

/// Replace the text at `at`, which differs between runs or releases.
fn fix(answer: &mut Value, at: &str) {
    let found = answer
        .pointer_mut(at)
        .unwrap_or_else(|| panic!("nothing at {at}"));
    assert!(found.is_string(), "{at}: {found}");
    *found = "fixed".into();
}

/// The answers to read, as name, type and path.
const READS: &[(&str, &str, &str)] = &[
    ("meta", "Meta", "meta"),
    ("list", "List", "resources/products?cards=1&summaries=1"),
    ("gadgetList", "List", "resources/gadgets"),
    ("record", "Row", "resources/products/1?cards=1"),
    ("gadget", "Row", "resources/gadgets/1"),
    (
        "relatedList",
        "List",
        "resources/categories/1/has_many/products/category_id",
    ),
    (
        "attachOptions",
        "AttachOffered",
        "resources/categories/1/has_many/products/category_id/options",
    ),
    (
        "pivot",
        "PivotPage",
        "resources/products/1/many_to_many/members",
    ),
    (
        "choices",
        "Choice[]",
        "resources/products/options/category_id",
    ),
    ("facets", "FacetCounts", "resources/products/facets"),
    (
        "distribution",
        "Counts",
        "resources/products/summary/status",
    ),
    ("preview", "RecordPreview", "resources/products/1/preview"),
    ("tree", "Level", "resources/gadgets/tree"),
    (
        "calendar",
        "CalendarResult",
        "resources/gadgets/calendar?start=2026-01-01&end=2026-02-01",
    ),
    (
        "dateHierarchy",
        "DateOffered",
        "resources/gadgets/date_hierarchy",
    ),
    (
        "views",
        "{ views: SavedView[] }",
        "resources/products/views",
    ),
    ("comments", "CommentPage", "resources/products/1/comments"),
    ("versions", "Version[]", "resources/products/1/versions"),
    (
        "comparison",
        "Pick<Entry, 'changes'>",
        "resources/products/1/versions/compare?from=1",
    ),
    ("history", "Entry[]", "resources/products/1/history"),
    ("auditLog", "AuditPage", "history"),
    ("search", "Group[]", "search?q=Mouse"),
    ("dashboard", "Loaded", "dashboard"),
    ("card", "Card", "dashboard/slow"),
    ("namedDashboard", "Loaded", "dashboards/sales"),
    ("notifications", "NoticePage", "notifications?page=1"),
    ("unread", "{ unread: number }", "notifications/unread"),
    ("customPage", "{ data: unknown }", "pages/reports"),
    ("pageForm", "{ fields: Field[] }", "pages/invite/form"),
];

async fn samples() -> String {
    let mut samples = Samples {
        app: tables::app().await,
        text: HEADER.to_string(),
    };

    let mut locale = samples.answer("GET", "locale", None).await;
    locale["messages"]
        .as_object_mut()
        .unwrap()
        .retain(|key, _| MESSAGES.contains(&key.as_str()));
    samples.add("locale", "Locale", locale);
    let mut status = samples.answer("GET", "status", None).await;
    fix(&mut status, "/version");
    samples.add("status", "Configuration", status);
    for (name, kind, path) in READS {
        samples.get(name, kind, path).await;
    }

    // What changes data comes after everything that reads it.
    let one = json!({ "ids": [1] });
    samples
        .post("lock", "Taken", "resources/products/1/lock", json!({}))
        .await;
    samples
        .post(
            "actionDone",
            "ActionDone",
            "resources/products/actions/publish",
            one,
        )
        .await;
    samples
        .post_fixed(
            "actionStep",
            "resources/products/actions/ask",
            json!({ "ids": [1], "input": { "reason": "Stock" } }),
            "ActionDone",
            "/next/token",
        )
        .await;
    samples
        .post(
            "fieldAction",
            "{ value: unknown }",
            "resources/gadgets/fields/email/action",
            json!({ "values": { "name": "Widget" } }),
        )
        .await;
    samples
        .post(
            "derived",
            "{ value: string | null }",
            "resources/gadgets/derive/slug",
            json!({ "value": "Widget" }),
        )
        .await;
    samples
        .post_fixed(
            "importPreview",
            "resources/products/import/preview",
            json!({ "csv": "name,price,status\nPen,2,draft\n" }),
            "ImportPreview",
            "/token",
        )
        .await;
    samples
        .post(
            "deleteImpact",
            "Impact",
            "resources/categories/delete-impact",
            json!({ "ids": [2], "forever": false }),
        )
        .await;
    samples
        .post(
            "bulkEdit",
            "BulkEditResult",
            "resources/products/bulk",
            json!({ "ids": [2], "changes": { "status": "published" } }),
        )
        .await;
    samples
        .post(
            "bulkDelete",
            "BulkDeleteResult",
            "resources/products/bulk-delete",
            json!({ "ids": [3] }),
        )
        .await;
    samples.text
}

#[tokio::test]
async fn the_committed_samples_are_what_the_server_sends() {
    let text = samples().await;
    if std::env::var_os("UPDATE_SAMPLES").is_some() {
        std::fs::write(FILE, text).unwrap();
        return;
    }
    let committed = std::fs::read_to_string(FILE).unwrap_or_default();
    assert!(
        committed.replace("\r\n", "\n") == text,
        "{FILE} is not what the server sends now. Refresh it with \
         `UPDATE_SAMPLES=1 cargo test --test panel samples`, then run `npm run typecheck` in \
         `activeadmin-ui/frontend`."
    );
}
