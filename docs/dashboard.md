# Dashboard

The front page of the panel: numbers, charts and tables from your own queries. You
can also put [cards on resource pages](#cards-on-resource-pages).

![A dashboard with four metric cards, an area chart and a donut chart](./images/dashboard.webp)

Add cards and the panel opens on a dashboard:

```rust
use activeadmin::Card;

ActiveAdmin::new("My App")
    .card(Card::value("users", "Users", |ctx| async move {
        users::Entity::find().count(&ctx.db).await.map_err(|e| e.to_string())
    }))
    .card(Card::bars("by_status", "Products by status", |ctx| async move {
        Ok(vec![("Draft".into(), 3.0), ("Published".into(), 12.0)])
    }))
```

Limit a card to some users with `.authorize(|ctx, user_pid| async move { ... })`.
Translate headings under `groups.Shop` and card titles under `cards.users`.

## More than one dashboard

Cards added as above stay on the front page. Add a named dashboard when some cards
need their own page, menu entry and permission:

```rust
use activeadmin::{ActiveAdmin, Card, Dashboard};

ActiveAdmin::new("Shop").dashboard(
    Dashboard::new("sales", "Sales")
        .description("What sold this week.")
        .group("Shop")
        .icon("chart")
        .card(Card::value("orders", "Orders", |_| async { Ok(12) }))
        .authorize(|_ctx, pid| async move { pid == "admin" }),
)
```

It's at `/admin/_dashboards/sales`.

- Keys are letters, digits, `-` and `_`, unique among dashboards. Card keys are unique
  per dashboard, so the front page may reuse one.
- A dashboard needs at least one card, and a divider needs a label and a card after it.
  `mount` refuses otherwise.
- People failing `.authorize` get no menu entry, and the page and card addresses answer
  as if it didn't exist. A card can still hide itself with its own `.authorize`.
- Translate the name and heading with `dashboards.sales`, the line under it with
  `dashboards.sales.description`. Untranslated text shows as written in code.

## Buttons and links on a dashboard

Put controls beside a named dashboard's heading, in the order you add them:

```rust
Dashboard::new("sales", "Sales")
    .card(orders_card())
    .controls(|c| {
        c.refresh()
            .action("products", "sync")
            .link("Reports", "/reports")
    })
```

| Control | Effect |
|---|---|
| `refresh` | Loads every card again, past `cache_for`. |
| `action` | Runs a resource's [standalone action](actions.md#without-a-record), with its confirmation, form and background job, then reloads cards. Hidden from people who may not run it. |
| `link` | Goes to a path on your site or an HTTP(S) address. Translate at `dashboards.sales.links.Reports`. |

With `refresh` or an `action`, anyone who sees a card can load it past its cache, and
every card needs a key of letters, digits, `-` and `_`. `mount` refuses an action that
doesn't exist or isn't standalone, and links to anything else, such as `javascript:`.

## Chart cards

`Card::line`, `Card::area`, `Card::column` and `Card::stacked` take named series.
`Card::pie` and `Card::donut` take one list of (label, value) pairs.

```rust
use activeadmin::{ActiveAdmin, Card, ChartSeries};

ActiveAdmin::new("Shop")
    .card(Card::line("activity", "Sales and returns", |_| async {
        Ok(vec![
            ChartSeries::new("Sales", vec![("Jan".into(), 12.0), ("Feb".into(), 17.0)]),
            ChartSeries::new("Returns", vec![("Jan".into(), 2.0), ("Feb".into(), 3.0)]),
        ])
    }))
    .card(Card::pie("stock", "Stock by status", |_| async {
        Ok(vec![("Draft".into(), 3.0), ("Published".into(), 12.0)])
    }));
```

To colour a slice or series like a status in a list, give its label a tone:

```rust
Card::donut("orders_by_status", "Orders by status", orders_by_status)
    .color("Shipped", Tone::Success)
    .color("Cancelled", Tone::Danger)
```

**Data rules**

- Use the same category labels across series to compare them. Categories appear in the
  order first seen, and missing values leave gaps. For time charts, give the full
  sequence in the first series if you can.
- Use each category once per series. Values must be finite, and pie and donut values
  nonnegative. An invalid result shows an error on the card.

Empty charts, including all-zero pies, show the empty message: change it with
`.empty_message(...)` or `card_empty.<key>`. Labels come from your query. The first
series uses the brand colour, charts follow the colour scheme, and each has a
keyboard-accessible data table.

## Metric cards

Format a single number and compare it with the previous period:

```rust
use activeadmin::{ActiveAdmin, Card, MetricFormat};

ActiveAdmin::new("Shop").card(
    Card::value("sales", "Weekly sales", |_| async { Ok(1250.5) })
        .prefix("$")
        .suffix(" USD")
        .format(MetricFormat::Decimal { digits: 2 })
        .trend(|_| async { Ok(1000.4) }),
);
```

`MetricFormat::Decimal { digits }` gives fixed precision (0–20 places), and
`MetricFormat::Compact` short numbers in the viewer's locale. `trend` is a query for
the previous period.

The change is computed from the raw numbers: difference divided by the absolute
previous value, so rising from a negative stays positive. Equal values show 0%. A zero
previous value with a nonzero current one has no percentage.

Format and trend need numeric results. `mount` refuses them on other card types, and
precision above 20.

## Table and list cards

A **table** card shows your query's rows. Give a key and label per column, and return
one cell per column:

```rust
use sea_orm::{EntityTrait, QueryOrder, QuerySelect};
use serde_json::json;
use activeadmin::{Card, CardRow, Density};

let latest = Card::table(
    "latest_products",
    "Latest products",
    &[("name", "Product"), ("status", "Status")],
    |ctx| async move {
        let latest = products::Entity::find()
            .order_by_desc(products::Column::Id)
            .limit(5)
            .all(&ctx.db)
            .await
            .map_err(|e| e.to_string())?;
        Ok(latest.into_iter().map(|product| {
            CardRow::new([json!(product.name), json!(product.status)]).record(i64::from(product.id))
        }).collect())
    },
)
.row_links("products")
.density(Density::Tight);

ActiveAdmin::new("My App")
    .resource(products::resource())
    .card(latest)
    .card(Card::list("product_list", "Products", "products", &["name", "status"], 5)
        .empty_message("No products yet"));
```

`.row_links` names a resource, and `.record(id)` links a row to one of its records. A
linked table needs access to the resource and omits rows you can't read or that are
trashed. The cells come from your query, so set the card's `authorize` and return only
what viewers may see.

A **list** card shows up to 100 records of a resource in its default order, with the
index fields you name. The first visible field leads each item, without headers, and
each item opens its record. Read permissions, `rows`, `list_where`, field visibility
and trash rules apply.

Both take `Density::{Tight, Normal, Relaxed}` and `.empty_message(...)`. Translate a
header at `card_headers.latest_products.name` and an empty message at
`card_empty.product_list`. `mount` checks header keys, resource names, list fields and
limits. A malformed row shows an error on the card.

## Card layout

Size cards and group them under headings:

```rust
use activeadmin::{ActiveAdmin, Card};

let active_admin = ActiveAdmin::new("Shop")
    .card_divider("Sales")
    .card(Card::value("orders", "Orders", |_| async { Ok(42) }).size(2, 2))
    .card(Card::value("returns", "Returns", |_| async { Ok(3) }).display_header(false));
```

`size(columns, rows)` spans 1–4 columns and 1–12 rows on a wide screen. From 640 to
1023px there are two columns, and below 640px one, sized to content. Without a size, a
value takes one column and a chart, table or list two when there's room.

A divider needs a label and at least one card after it, and shows when you can see a
card in its group. Translate it under `card_dividers`, keyed by the heading. With
`.display_header(false)` the card keeps its label for screen readers.

## Custom dashboard cards

Draw a card yourself. The loader returns JSON and your script renders it:

```rust,ignore
ActiveAdmin::new("Shop")
    .card(
        Card::custom("map", "Store map", |_selection| async {
            Ok(serde_json::json!({ "address": "18 Market Street" }))
        })
        .component("map-card"),
    )
    .script(include_str!("admin.js"))
```

```js
activeadmin.card("map-card", {
  render(el, data, { locale }) {
    const address = document.createElement("p");
    address.lang = locale;
    address.textContent = data.address;
    el.append(address);
  },
});
```

It works on the front page or a named dashboard, with the usual visibility, layout and
refresh options.

- The loader gets a `DashboardCardContext`: the Loco app, viewer PID, locale and
  selected range.
- `render` gets a host element, the JSON and `{ label, locale, range }`. Return a
  cleanup function to remove listeners or widgets.
- Translate the title at `cards.map`, and use `locale` for text your script draws.
- Card and component keys are letters, digits, `-` and `_`. `mount` requires a label,
  component key and script. If the renderer is missing or throws, the card shows a
  message.
- Use trusted scripts, and render record text with `textContent`.

## Refresh and cache dashboard cards

Choose how a card loads:

```rust
use std::time::Duration;
use activeadmin::{ActiveAdmin, Card};

ActiveAdmin::new("Shop").card(
    Card::dashboard_value("orders", "Orders", |selection| async move {
        let range = selection.range.as_deref().unwrap_or("week");
        count_orders(&selection.app.db, &selection.user_pid, range).await
    })
    .ranges(&[("week", "Last 7 days"), ("month", "Last 30 days")])
    .initial_range("month")
    .cache_for(Duration::from_secs(60))
    .refresh_every(Duration::from_secs(15))
    .refresh_button()
    .lazy(),
);
```

| Option | Effect |
|---|---|
| `.ranges(...)` | A picker, in this order. The first is used unless `.initial_range(...)` says otherwise. |
| `.cache_for(d)` | Keeps successful loads in memory, per card, viewer, locale and range. Polling respects it. |
| `.refresh_every(d)` | Polls while the dashboard is open. |
| `.refresh_button()` | Manual refresh: keeps the range, updates the cache, restarts the countdown. |
| `.lazy()` | Waits until the card is on screen. |

`dashboard_value` gets the Loco context, viewer PID, locale and range. Translate a
range at `cards.<card-key>.ranges.<range-key>`.

Card permissions are checked on every request, and resource-backed tables and lists
check row permissions even on a cache hit. Failed loads can be retried. Invalid
durations or ranges fail at `mount`.

## One range for a whole dashboard

One picker for all cards:

```rust
use activeadmin::{ActiveAdmin, Card, Dashboard};

ActiveAdmin::new("Shop").dashboard(
    Dashboard::new("sales", "Sales")
        .ranges(&[("week", "Last 7 days"), ("month", "Last 30 days")])
        .initial_range("month")
        .card(Card::dashboard_value("orders", "Orders", |selection| async move {
            let range = selection.range.as_deref().unwrap_or("month");
            count_orders(&selection.app.db, range).await
        }))
        .card(Card::dashboard_bars("channels", "By channel", |selection| async move {
            let range = selection.range.as_deref().unwrap_or("month");
            orders_by_channel(&selection.app.db, range).await
        })),
);
```

It applies to every `dashboard_*` or custom card without its own `.ranges(...)`:
`dashboard_value`, `dashboard_bars`, `dashboard_line`, `dashboard_area`,
`dashboard_column`, `dashboard_stacked`, `dashboard_pie` and `dashboard_donut`. Cards
that don't read a range are left alone. On the front page use
`ActiveAdmin::card_ranges` and `ActiveAdmin::initial_card_range`.

The range is in the address (`?range=week`), so you can reload or share it; one no
longer offered falls back to the initial one. Translate at
`dashboards.<dashboard-key>.ranges.<range-key>`, or `dashboard_ranges.<range-key>` on
the front page. `mount` refuses ranges no card reads.

## My recent actions

Show the signed-in user's last actions. It needs
[`ActiveAdmin::history`](records.md#history):

```rust
ActiveAdmin::new("Shop")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .card(Card::recent_actions())
```

It lists up to ten actions, with the record's current title, resource and time, on
records you can still open. Links go only to live records your read and row rules
allow; if several resources share a table, to the first that permits it. Field changes
stay on the record's History panel. Access is checked on every load, and it supports
refresh, polling and lazy loading.

Translate the title at `cards.recent_actions` and the empty state at
`card_empty.recent_actions`.

## Cards on resource pages

Put a number above a resource's list or record page:

```rust
use activeadmin::{Card, View};

products::resource()
    .card(
        Card::resource_value("matches", "Matching products", |selection| async move {
            selection.count().await
        })
        .visible_on(View::Index),
    )
    .card(
        Card::resource_value("record_id", "Product ID", |selection| async move {
            Ok(selection.record_id().map(|id| id.to_string()))
        })
        .visible_on(View::Show),
    )
```

Without `visible_on`, a card shows on both.

- **On the list**, `count()` covers all pages of the filtered list, with search, scope
  and row permissions. For your own metric, `ids(offset, limit)` returns up to 100
  matching IDs in list order.
- **On a record**, `record_id()` gives the open record's ID. The card loads after
  access is checked.

`.authorize(...)` limits a card further. Resource cards support format, prefix and
suffix, but not `.trend(...)`. Translate at `cards.<key>`, with a key unique per
resource. Page APIs include cards with `cards=1`: the list returns `cards`, the record
page `_cards`.
