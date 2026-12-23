# Your own UI

## Dashboard

Add cards and the panel opens on a dashboard. Metrics and charts run a query
you supply:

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

### More than one dashboard

The cards above stay on the front page. Add a named dashboard when a set of
cards needs its own page, menu entry and permission:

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

`sales` is the address `/admin/_dashboards/sales`. The key is letters, digits,
`-` and `_`, and it is unique among dashboards. Card keys are unique on that
dashboard, so the front page may use the same card key. A dashboard needs at
least one card, and a divider needs a label and a card after it. A bad
declaration is refused at `mount`.

Someone who fails `.authorize` does not see the menu entry. The page and its
card addresses then answer as if that dashboard were not there. A card can
still hide itself from some of the people who can open the dashboard, with
the same `.authorize` a front-page card uses.

In the app's locale files, `dashboards.sales` translates the menu name and
heading, and `dashboards.sales.description` translates the line under the
heading. Anything left untranslated shows the text written in code.

### Buttons and links on a dashboard

A named dashboard can have controls beside its heading, in the order you add
them:

```rust
Dashboard::new("sales", "Sales")
    .card(orders_card())
    .controls(|c| {
        c.refresh()
            .action("products", "sync")
            .link("Reports", "/reports")
    })
```

- `refresh` loads every card again, past `cache_for`.
- `action` runs a [standalone action](actions.md#without-a-record) of a
  resource, with its confirmation, form and background job. Someone who may not
  run it there doesn't get the button. The cards load again when it's done.
- `link` goes to a path on your site or an HTTP(S) address. Translate its label
  under `dashboards.sales.links.Reports`.

With `refresh` or an `action`, anyone who can see a card here can load it past
its cache, and every card needs a key of letters, digits, `-` and `_`. `mount`
refuses an action that doesn't exist or isn't standalone, and a link to
anything else, such as `javascript:`.

### Chart cards

`Card::line`, `Card::area`, `Card::column` and `Card::stacked` take named
series. Use the same category labels across series to compare values.
`Card::pie` and `Card::donut` take a single list of (label, value) pairs.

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

Categories appear in the order they first occur across series. Missing values
leave gaps. For chronological charts, include the complete sequence of
categories in your first series when possible. Values must be finite, and pie
and donut values must be nonnegative. Use each category at most once within a
series. An invalid query result shows an error on its card.

Empty charts, including pies with only zero values, show the usual empty card
message. Customize it with `.empty_message(...)` or `card_empty.<key>` in app
locales. Category and series labels come from the query. Charts use the panel's
brand color for the first series or slice, follow the system color scheme, and
offer a keyboard-accessible table of their data.

To draw a slice or series in the color its status has in a list, give its
label a tone:

```rust
Card::donut("orders_by_status", "Orders by status", orders_by_status)
    .color("Shipped", Tone::Success)
    .color("Cancelled", Tone::Danger)
```

### Metric cards

Use `prefix` and `suffix` on a `Card::value` to add text around the value.
Use `MetricFormat::Decimal { digits }` for fixed precision (0–20 places) or
`MetricFormat::Compact` for short numbers in the viewer's locale.
`trend` takes a separate query for the previous period.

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

The comparison uses the original numbers, before rounding or adding affixes.
It divides the difference by the absolute previous value, so an increase
from a negative value still has a positive sign. Two equal values show 0%.
A zero previous value with a nonzero current value has no percentage change.
Format and comparison require numeric results. Boot validation rejects these
options on other card types and rejects a decimal precision above 20.

### Table and list cards

Use a table for custom query results, with a key and label per header. Return
one scalar cell per header in each row, in the same order. Add `.row_links`
to name a resource and `.record(id)` to link individual rows to it:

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
            CardRow::new([json!(product.name), json!(product.status)]).record(product.id)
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

A list card takes up to 100 records in the resource's default sort order,
with the chosen index fields in order. The first visible field leads each
item, without column headers. Each item opens its record. The list applies
resource read permissions, `rows`, `list_where`, field visibility and trash
rules. A linked table card also requires access to its resource and omits
linked rows the viewer cannot read or that are in the trash. Table cells
are supplied by your query, so use the card's authorization rule and return
only values its viewers may see.

Both layouts take `Density::{Tight, Normal, Relaxed}` and a custom
`.empty_message(...)`. Translate a header under
`card_headers.latest_products.name` and an empty message under
`card_empty.product_list` in the app's locale files. ActiveAdmin checks
header keys, resource names, list fields and limits when mounting. A malformed
row returned by a query shows an error on its card.

### Card layout

Use `Card::size(columns, rows)` to span 1–4 columns and 1–12 rows on a wide
dashboard. At 640–1023px there are two columns. Below 640px all cards use
one column and size to their content. Cards without an explicit size use
one column for a value or two for a chart, table or list when space allows.

```rust
use activeadmin::{ActiveAdmin, Card};

let active_admin = ActiveAdmin::new("Shop")
    .card_divider("Sales")
    .card(Card::value("orders", "Orders", |_| async { Ok(42) }).size(2, 2))
    .card(Card::value("returns", "Returns", |_| async { Ok(3) }).display_header(false));
```

Each divider starts a group and must have a label and at least one declared
card after it. A divider is displayed when the user can see a card in its
group. Translate the heading under `card_dividers` in the app's locale
catalog, using the declared heading as the key. With `.display_header(false)`,
the card keeps its label for assistive technology.

### Custom dashboard cards

Use `Card::custom` on the front page or on a named dashboard. Its loader
returns JSON for your app's script to render. The loader receives a
`DashboardCardContext` with the Loco app, viewer PID, locale and selected
range. Custom cards support the usual visibility, layout and refresh options.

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

The renderer receives a host element, the loaded JSON, and an object with
`label`, `locale` and the selected `range` (if any). It can return a cleanup
function to remove listeners or dispose of widgets before redraw or unmount.
Use `cards.map` in your locale files to translate the title, and use the given
locale for text drawn by the script.

The card and component keys use letters, digits, `-` and `_`. Mount requires
a label, a component key and an app script. If the script fails to register
the named renderer or the renderer throws, the card shows a localized message.
Use trusted app scripts, and render text from records with `textContent`.

### Refresh and cache dashboard cards

Choose how each dashboard card loads. `.refresh_button()` adds a manual
refresh control. `.refresh_every(duration)` polls while the dashboard is open.
`.lazy()` waits until the card enters the viewport.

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

`Card::dashboard_value` receives the Loco context, the viewer's PID and locale,
and the selected range. `.ranges(...)` declares the picker choices in order.
The first range is used unless `.initial_range(...)` selects another. To
translate a range label, add `cards.<card-key>.ranges.<range-key>` to the app
locale catalog.

`.cache_for(duration)` keeps successful loads in the mounted panel's bounded
in-memory cache, keyed by card, viewer, locale and range. Polling respects that
duration. Manual refresh keeps the selected range, updates the cache, and
restarts the polling countdown. Card permissions are checked on every request.
Resource-backed tables and lists check current row permissions even on a cache
hit. Failed loads can be retried. Loading declarations with invalid durations
or range options fail when the panel mounts.

### One range for a whole dashboard

Declare the ranges on the dashboard to get a single picker above its cards.
Every `dashboard_*` or custom card without `.ranges(...)` of its own loads with the range
picked there: `Card::dashboard_value`, `dashboard_bars`, `dashboard_line`,
`dashboard_area`, `dashboard_column`, `dashboard_stacked`, `dashboard_pie` and
`dashboard_donut`.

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

On the front page the same two are `ActiveAdmin::card_ranges` and
`ActiveAdmin::initial_card_range`. A card with its own `.ranges(...)` keeps its
own picker, and cards that don't read a range are left alone.

The picked range is kept in the address (`?range=week`), so the page can be
reloaded or sent to someone. A range in the address that is no longer offered
falls back to the initial one. Translate a label under
`dashboards.<dashboard-key>.ranges.<range-key>`, or `dashboard_ranges.<range-key>`
on the front page. The panel refuses to mount if ranges are declared and no
card reads them.

### My recent actions

Add `Card::recent_actions()` to a panel that already configures
[`ActiveAdmin::history`](records.md#history). The card shows up to ten of the
signed-in user's most recent recorded actions on records they can still open.
It links only to live records allowed by the resource's read and row rules.
If several resources share a table, the link uses the first declared resource
that permits the record. The card shows the action, current record title,
resource, and time. Field changes remain on the record's History panel. The card checks access
again each time it loads. It supports manual refresh, polling, and lazy loading.

```rust
ActiveAdmin::new("Shop")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .card(Card::recent_actions())
```

The card uses the panel's language. Override its title under
`cards.recent_actions` and its empty state under `card_empty.recent_actions`.

## Cards on resource pages

Use `Resource::card` to put a metric above a resource's list (Index) or record
page (Show). A `Card::resource_value` appears in both views unless you specify
one with `.visible_on(View::Index)` or `.visible_on(View::Show)`.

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

On Index, `count()` spans all pages of the filtered list. Search, the selected
scope, and the resource's row permissions apply. To compute a custom metric,
`ids(offset, limit)` returns up to 100 matching IDs per call in list order.
On Show, the selection holds the open record, and `record_id()` gives its ID.
The card loads after the panel checks access to the resource and record.

Use `.authorize(...)` to limit a card further. Resource cards support metric
formatting, prefixes and suffixes. The previous-period `.trend(...)` option is
for dashboard cards. Translate the resource card title under
`cards.<key>` in the app's locale catalog, and use a unique key per resource.
The page APIs include cards when requested with `cards=1`. Index returns
`cards` and Show returns `_cards`.

## Resource page controls

Declare a toolbar to choose which controls appear and in which order. Use
`show_controls` for the record page, `index_controls` for the list header,
and `edit_controls` for the full-page Edit and New forms. Omitted controls
are hidden. An empty declaration hides the entire toolbar. Pages with no
declaration use their usual layout.

```rust,ignore
products::resource()
    .show_controls(|c| c.back().edit().action("publish")
        .group("More", |g| g.link("Storefront", "/shop")))
    .index_controls(|c| c.create().export().actions())
    .edit_controls(|c| c.save().cancel())
```

- Show offers `back`, `edit`, `delete`, `duplicate`, `public_page`, `editor`,
  `trash_actions`, and `actions`.
- Index offers `create`, `export`, `trash`, `views`, `columns`, `layouts`,
  `editor`, and `actions`.
- Edit and New offer `save`, `cancel`, `publish`, and `save_another`.

`action` takes a registered action key. Use a standalone action on Index,
and a record action on Show or Edit. New has no record until it is saved.
`actions` offers the remaining eligible actions. `group` holds links and
named actions. Translate link and group labels with `menu.<label>`. Add
`.visible(|ctx, pid| async move { ... })` after a control to filter it by
the signed-in viewer. Record and resource permissions still govern every
built-in control and action.

Mount refuses repeated controls, invalid links, nested or empty groups,
and controls or actions unavailable in the declared toolbar.

## Keyboard shortcuts

Press `?` or use **Keyboard shortcuts** in the header to see the shortcuts
available on the current page, including the visible menu commands.

| Key | Action |
| --- | --- |
| `/` | Focus list search, or open global search if the page has no list search |
| `Mod+K` | Open global search |
| `N` | Create a record from Index when allowed |
| `E` | Edit the record from Show when allowed |
| `J` and `K` | Open the next or previous record in the current list |
| `Mod+Enter` or `Mod+S` | Use the visible Save or dialog confirmation button |
| `Shift+T` | Cycle the scheme when theme switching is available |
| `Esc` | Close the active dialog |

`Mod` is Command on macOS or Control. Plain shortcuts pause while typing.
A modal takes priority over the page underneath. Existing menu sequences such
as `g p` remain available from the page.

```rust,ignore
use activeadmin::{ActiveAdmin, Hotkeys};

ActiveAdmin::new("Shop").hotkeys(
    Hotkeys::new()
        .bind("create", Some("Shift+n"))
        .bind("theme", None)
        .badges(false),
)
```

Use `.enabled(false)` to turn off shortcut handling and badges. To rebind one
built-in shortcut, use `help`, `search`, `global_search`, `create`, `edit`,
`save`, `save_alternate` `theme`, `next_record` or `previous_record`. Chords use lowercase letters, digits,
`/`, `?`, or modified `Enter`. Show a modifier with `Mod+`, `Alt+`, or `Shift+` with a letter. Mount refuses unknown actions, invalid chords and conflicts with
other bindings or menu sequence prefixes.

## Appearance

Use `ActiveAdmin::appearance` to set the scheme and brand. `Appearance::auto()`
follows the operating system and reacts when it changes. Use
`Appearance::light()` or `Appearance::dark()` to start in a fixed scheme.
Without a declaration, the panel starts in light mode. The theme selector
stores the visitor's choice in the browser. Use `.lock()` to enforce the
configured scheme and hide the selector.

```rust,ignore
use activeadmin::{ActiveAdmin, Appearance};

ActiveAdmin::new("Shop").appearance(
    Appearance::auto()
        .accent("#4f46e5")
        .neutral("#64748b")
        .logo("/brand/shop.svg")
        .logo_dark("/brand/shop-dark.svg")
        .logo_mobile("/brand/mark.svg")
        .favicon("/brand/icon.png"),
)
```

Serve the logo and favicon from same-origin paths in the host app. The mobile
logo applies on narrow screens. The dark logo applies when dark mode is active.
The application name still appears in the header and page title. Palette colors
use six-digit hex. An optional `.chart_colors([…])` supplies six dashboard
series colors. App CSS can use the panel's Tailwind color and chart variables.
Mount reports malformed colors and asset paths before serving the panel.

## Account profiles and staff roles

The header's account menu shows the signed-in person's name and avatar.
Supply a profile lookup and use the existing profile menu for app links.

```rust,ignore
use activeadmin::{ActiveAdmin, MenuBar, MenuTarget, Profile, StaffRole};

ActiveAdmin::new("Shop")
    .user_profile(|app, pid| async move {
        let person = users::find_by_pid(&app.db, &pid).await?;
        Some(Profile { name: person.name, avatar: person.avatar_url })
    })
    .profile_menu(MenuBar::new().link("Edit profile", "/account", MenuTarget::Here))
    .staff_role(|app, pid| async move {
        match users::staff_role(&app.db, &pid).await {
            Some("developer") => Some(StaffRole::Developer),
            Some("admin") => Some(StaffRole::Admin),
            _ => None,
        }
    })
```

Both lookups receive the mount context and the authenticated PID, including
on tenant panels. For an unknown profile or blank name, the panel uses
`user_name` and then the translated account label. Supply a same-origin
absolute path or an HTTP(S) avatar URL. The menu uses initials if the image is missing or fails to load. If you use strict CSP, allow your avatar host with
`img-src`. Language selection, two-step setup, and sign-out are included
according to the panel's configuration.

The menu labels users with a staff role. Both roles can open
[Configuration status](#configuration-status) after authorization. A
developer also sees the environment name and database backend. An explicit
`status_page` rule controls access if you declare one. Record and resource
permissions continue to come from their usual rules.

## Configuration status

Turn on the optional status page for staff or give it a rule that checks
the signed-in user's PID. The viewer must also be allowed into the panel by
`ActiveAdmin::authorize`.

```rust
ActiveAdmin::new("Shop").status_page(|ctx, pid| async move {
    is_developer(&ctx, &pid).await
})
```

Allowed viewers can open **Configuration status** from the menu or visit
`/admin/status`. It lists the ActiveAdmin crate version, the Loco storage
configuration category, history setup, and configuration warnings. Resource
links follow resource read rules and omit resources whose row rule returns
`Rows::None`. The page reads configuration metadata only. Its response includes the storage
category without configuration values. The storage category reflects
Loco configuration. Apps that replace the storage driver at runtime should
verify that override in their host app.

The **Security overview** section shows whether resources without a rule are
closed (they are, unless the panel is `ActiveAdmin::open_by_default`), whether
`ActiveAdmin::csp` is configured, and whether any rich-text field visible to the viewer enables public pictures.
[Database-backed resource roles](permissions.md#roles-in-the-database) deny
access unless granted and use their own configuration. Review permissions and
row rules, storage isolation and HTTPS in the deployed host using the
[production checklist](../README.md#before-deploying-to-production).

When `status_page` or `staff_role` is configured, the page owns the
`status` path. Mount rejects a resource with that name.

## Your own pages

For a report or a tool that isn't a table, add a page. Your server code loads
the data:

```rust
use serde_json::json;
use activeadmin::Page;

ActiveAdmin::new("My App")
    .page(
        Page::new("sales", "Sales report")
            .icon("chart")
            .load(|request| async move {
                let year = request.params.get("year").cloned();
                sales_in(&request.ctx, year).await.map_err(|e| e.to_string())
            }),
    )
    .script(include_str!("admin.js"))
```

and your JavaScript draws it, under the same key:

```js
// admin.js
activeadmin.page('sales', {
  render(el, data, { reload }) {
    const total = document.createElement('p');
    total.textContent = `Total: ${data.total}`;
    const lastYear = document.createElement('button');
    lastYear.className = 'btn';
    lastYear.textContent = '2025';
    // Loads again, with these as `request.params`.
    lastYear.onclick = () => reload({ year: '2025' });
    el.append(total, lastYear);
  },
});
```

`render` may return a function, called before the page is drawn again or left.
Set text with `textContent`, not `innerHTML`: your data may hold what users
typed.

Everyone let into the panel sees every page. Limit one with
`.authorize(|ctx, user_pid| async move { ... })`: a page runs your own queries,
so resource permissions don't apply to it by themselves. `.group("Shop")` puts
it under a menu heading with resources of that group, and `pages.sales` in a
locale file translates its name.

## Slots

Add the app's own content beside a resource's list, record page or form
without replacing those pages. Avo's slots can also wrap or replace a region;
these only add a block, in the order you declare them.

```rust
use activeadmin::Slot;

Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
    .slot(Slot::ShowAfterFields, "product-chart")
    .slot(Slot::IndexBefore, "product-chart")
```

```js
activeadmin.slot('product-chart', {
  render(el, subject, info) {
    // On a list, subject is { rows, page, total, total_pages, more }.
    // On a record page or a form, subject is the record.
    el.textContent = info.place === 'index_before' ? `${subject.total} products` : subject.name;
  },
});
```

`render` may return a function, called before the slot is drawn again or left.
Set text with `textContent`, not `innerHTML`.

The places are `IndexBefore` and `IndexAfter` (the resource's own list, not a
related list), `ShowBeforeFields` and `ShowAfterFields`, and
`FormBeforeFields` and `FormAfterFields`. A form slot sees the record the form
opened with. Typing in the form does not draw it again. A list or record page
is drawn again when that data changes.

The key is letters, digits, `-` and `_`. The same key may be used on more than
one place or resource, since it names one script. Adding it twice at the same
place, or on a list when the resource is a singleton, is refused at `mount`,
as is a slot with no [`ActiveAdmin::script`](customization.md#your-own-pages).
When the script is missing or throws, the panel shows the `errors.slot_failed`
message.

## Breadcrumbs

The panel starts each trail at Home and shows the current page at the end.
Opening, editing or creating a record from a `has_many` panel includes its
parent record in the trail. The parent links still work after reloading the
page. If a relationship changes or an ancestor becomes unreadable, the panel
shows the part of the trail it can still verify.

Use `ActiveAdmin::breadcrumbs` to replace the starting links and
`Page::breadcrumb` to insert a link before a custom page's title:

```rust
use activeadmin::{ActiveAdmin, Breadcrumb, Page};

ActiveAdmin::new("Shop")
    .breadcrumbs([Breadcrumb::new("shop", "Shop admin", "/admin")])
    .page(
        Page::new("sales", "Sales")
            .breadcrumb(Breadcrumb::new("reports", "Reports", "/reports")),
    )
    .script(include_str!("admin.js"));
```

Translate the custom labels under `breadcrumb_labels.shop` and
`breadcrumb_labels.reports` in the app's locale files. Within each group of
links, keys must be unique and use letters, digits, underscores or hyphens.
Every link needs a label and a same-site path beginning with `/`.

## Your own components

When a field should look or behave differently, draw it with your own
JavaScript. No build step, and nothing to fork:

```rust
// In the resource. The default matches what the slider starts at.
Field::number("rating").component("stars").default(3)

ActiveAdmin::new("My App").script(include_str!("admin.js"))
```

```js
// admin.js
activeadmin.field('stars', {
  // In the list and on the record's page.
  show(el, value) {
    el.textContent = '★'.repeat(value);
  },
  // In the form. Call `onChange` with the new value.
  edit(el, value, onChange, { id }) {
    const input = document.createElement('input');
    input.id = id;
    input.type = 'range';
    input.min = 1;
    input.max = 5;
    input.value = value ?? 3;
    input.oninput = () => onChange(Number(input.value));
    el.append(input);
  },
});
```

Leave out `show` or `edit` to keep the built-in one. The field's kind still
decides what may be saved, so the server checks a `number` as before. A `json`
field's value is its text while being edited. Both also get a last argument with
`field`. In `edit`, use its `id` on the input so the form's label works in a
dialog. The `show` callback also gets the whole `record`. Set text with `textContent`, not
`innerHTML`: values come from your database. The script is public, so keep
secrets out of it.

## Custom styles

Load a stylesheet on every panel page, including sign-in:

```rust
use activeadmin::ActiveAdmin;

let active_admin = ActiveAdmin::new("Shop").style(include_str!("admin.css"));
```

The panel links `/admin/custom.css` after its own stylesheet. Normal CSS
cascade rules apply. The browser resolves relative URLs in the stylesheet
against `/admin/custom.css`. The stylesheet is public.

Pass compiled CSS if you use a preprocessor. An empty stylesheet or a syntax
error reported by the CSS parser stops `mount` and reports the issue in the
panel's default language.

## A strict Content Security Policy

Have the browser run nothing but the panel's own files and yours:

```rust
use activeadmin::{ActiveAdmin, Csp};

let active_admin = ActiveAdmin::new("Shop").csp(Csp::strict());
```

The panel's page then carries a `Content-Security-Policy` with no
`unsafe-inline` and no `unsafe-eval`: scripts and stylesheets only from the
panel's own origin (its files, `ActiveAdmin::script`, `ActiveAdmin::style`),
images also from `data:` and `blob:` (a picture chosen but not yet saved), no
plugins, no `<base>`, no framing. The styles the editors (rich text, code,
Markdown) add to the page carry a nonce, new for every page and sent in
`<meta name="csp-nonce">`.

If your app keeps uploads or fonts on another host, name it:

```rust
Csp::strict()
    .allow("img-src", "https://cdn.example.com")
    .allow("connect-src", "https://uploads.example.com")
```

`allow` takes `img-src`, `connect-src`, `font-src`, `frame-src`, `media-src`,
`script-src`, `style-src` or `worker-src`, and one host or scheme at a time.
`mount` refuses `unsafe-inline`, `unsafe-eval`, a nonce, `*`, a source that is
several (or holds `;`) and any other directive, so a policy can't be loosened
by accident. Your own scripts still have to be files (`.script(..)`), not code
written into a page. A component that adds a `<style>` element has to give it
the nonce (`document.querySelector('meta[name="csp-nonce"]').content`).

## Embedded tables

Put a resource list in a page of the host app:

```rust
ActiveAdmin::new("App")
    .embed_route("/embed")
    .embed_ancestors(&["'self'", "https://shop.example"])
```

`GET /admin/embed/products?f.status=draft` then draws that list without the
sidebar or header. Opening a record stays under `/admin/embed`. Sign-in,
`authorize`, `rows` and history still apply. The API stays at `/admin/api`.

The rest of the panel still sends `X-Frame-Options: DENY` and, with a strict
policy, `frame-ancestors 'none'`. Embed pages omit `X-Frame-Options` and send
the `frame-ancestors` you named. Without `embed_ancestors`, only `'self'` may
frame them. `mount` refuses a path that isn't one segment, a name the panel
uses (`api`, `status` or anything starting with `_`), a resource name,
`embed_ancestors` without `embed_route`, `*`, and a source that isn't `'self'`,
`'none'` or an origin.

```html
<iframe src="/admin/embed/products?f.status=draft" title="Draft products"></iframe>
```

The sign-in is kept in the browser's storage. When the host app is on another
site, browsers give the frame a storage of its own, so people sign in once more
inside it.

## Menu

Leave the menu alone and it lists every resource, page and dashboard. Resources
and pages with the same `.group("Shop")` share a heading, in the order they
were declared. `.hide_from_menu()` drops a resource from that list without
removing its pages.

To choose the order, add outside links, or start a heading folded:

```rust
use activeadmin::{ActiveAdmin, Menu, MenuBar, MenuTarget};

ActiveAdmin::new("Shop")
    .menu(
        Menu::new()
            .section("Shop", |section| {
                section
                    .icon("store")
                    .group("Catalog", |group| {
                        group
                            .resource("products")
                            .icon("box")
                            .color("success")
                            .hotkey("g p")
                            .with(|items| {
                                items.link("Published", "/admin/products", MenuTarget::Here)
                            })
                            .action("products", "export")
                    })
                    .collapsed()
            })
            .link("Docs", "https://example.com/docs", MenuTarget::External)
            .visible(|_ctx, pid| async move { pid == "admin" }),
    )
    .profile_menu(MenuBar::new().link("Account", "/account", MenuTarget::Here))
    .header_menu(
        MenuBar::new().link("Docs", "https://example.com/docs", MenuTarget::External),
    )
```

A heading starts open. `.collapsed()` starts it folded; the browser remembers
what each person opens or closes after that, and the heading of the page they
are on stays open. A `.group` folds on its own and cannot contain another
group. `.with` nests items under the preceding link, resource, page or
dashboard; the parent stays a link to its own page, and those items do not
nest again.

`.icon` before any item is the heading's picture. After an item, it is that
item's, and it replaces the resource's own icon. `.color` tints that icon
with a panel tone: `neutral`, `info`, `success`, `warning` or `danger`.
`.hotkey("g p")` is g, then p, from anywhere that is not a text field. The
same shortcut cannot be used twice.

`.action` runs a resource's standalone action in the same dialog the list
uses. `.slot` is a place the app's script draws, registered like a
[slot](#slots) under `window.activeadmin.slots`.
`.visible` after an item hides that item. After a section or a top-level
link, it hides the whole thing. A heading with nothing left that this person
may see is left out.

Someone who may not read a resource, open a page or dashboard, or run an
action, does not see that item. The page itself is unchanged: a missing menu
entry is not a lock. Translate a heading with `groups.Shop` and a link's
words with `menu.Docs`. `mount` refuses an empty menu, a repeated resource,
page, dashboard or shortcut, a group inside a group, a link that is not an
`http`/`https` address or a path starting with `/`, a color that is not a
tone, and `.visible` with nothing before it.

`.profile_menu` adds links to the account menu, above the language and
sign-out. `.header_menu` adds links along the top of the page. Both hold
links only.

### Resource clusters

Give several resources a shared sidebar entry and a navigation bar:

```rust
ActiveAdmin::new("App")
    .cluster("Settings", [taxes::resource(), currencies::resource()])
```

The cluster opens its first readable resource. Its members have URLs such as
`/admin/_clusters/settings/taxes`, and older addresses such as `/admin/taxes`
open the same page under the cluster prefix. The sidebar shows one link for
the cluster, including with a custom menu. Each page shows links to the
readable members and marks the current member.

The prefix is derived from the cluster label. Translate the label under
`menu.Settings` in your locale files to keep the address stable. Mount
requires a non-empty cluster, a unique prefix and unique resource names.
Declare each member in its cluster once, as the cluster registers the resource.
Per-resource authorization, row scopes and history work the same way inside
the cluster.


## Panel layout

```rust
use activeadmin::{ActiveAdmin, ContainerWidth};

ActiveAdmin::new("Shop")
    .sidebar_width(280)
    .container_width(ContainerWidth::Full)
    .back_to_top(Some(600))
```

On desktop, collapse the sidebar to icons or drag its right edge to resize it.
With the resize handle focused, use the left and right arrow keys, or Home and
End to reach a limit. The panel remembers the expanded width in the browser.
A smaller window may render it narrower until there is enough space again.
Set `.sidebar_resizable(false)` to use the declared width and hide the handle.
The initial width defaults to 224px and must be between 160px and 480px.

On mobile, the Menu button opens the navigation. Choosing another page folds
it again. The main content defaults to `ContainerWidth::Lg` (96rem). Choose
`Sm` (56rem), `Md` (72rem), or `Full` to change it.

The back-to-top button appears after 400px of scrolling by default. Set a
positive threshold in pixels with `.back_to_top(Some(pixels))`, or pass
`None` to hide it. Printing uses the available page width and hides the
sidebar, account bar, and floating controls.

## What the panel remembers

The browser keeps how the panel looks for next time, nothing about the data:

- the desktop sidebar width and whether it is down to its icons;
- which menu groups are folded (click a group's heading; the group of the page
  being looked at stays open, so it can be found). A heading declared
  [collapsed](#menu) starts that way until the person opens it;
- the tab last opened on each resource's forms and pages.

A notice that an action leaves ("Repriced 1") stays until the user leaves the
page. To have it go by itself:

```rust
ActiveAdmin::new("Shop")
    .notice_timeout(Duration::from_secs(5))
```

`mount` refuses a timeout of zero.

## Formats and the home page

By default the panel writes dates and times the way the user's browser does,
in the browser's time zone, and the CSV keeps what is stored. Name a time zone
and formats and the screen, the forms and the CSV all agree:

```rust
ActiveAdmin::new("Shop")
    .timezone("Asia/Ho_Chi_Minh")
    .date_format("%d/%m/%Y")
    .date_time_format("%d/%m/%Y %H:%M")
    .home("orders")
```

- `timezone` is an IANA name. Times stay UTC in the database; they are shown,
  typed (the zone is named beside the box) and exported in this zone, summer
  time included. The day a user picks as a filter starts and ends in it too.
- `date_format` and `date_time_format` use `%Y %y %m %d %e %H %M %S` and `%%`.
  Only these, so that the screen and the CSV can't differ. Without
  `date_time_format` a time is worded by the browser (in the named zone), and
  the CSV writes `2026-02-01 00:00:00`.
- `home` is a resource opened at `/admin` instead of the dashboard (the
  dashboard stays in the menu). A user who may not read it gets the usual front
  page.

`mount` refuses an unknown time zone, a format with other letters, and a `home`
that is not a resource.

## Messages above a page

A `Callout` boxes some words above a page: an `info`, `success`, `warning` or
`error` one. Put it on the whole panel, or on a resource, where it shows above
the list and, if bound to records, above the pages of those records:

```rust
ActiveAdmin::new("Shop")
    .callout(Callout::info("Maintenance on Sunday 02:00").dismissible())
    .resource(
        orders::resource()
            .callout(
                Callout::warning("Payments are slow today")
                    .link("Status page", "https://status.example.com")
                    .dismissible(),
            )
            .callout(
                Callout::error("This order is blocked")
                    .only_when(|order| order["status"] == "blocked"),
            ),
    )
```

- The words are yours, so write them in your users' language. They are plain
  text, not HTML.
- `link(label, url)`: an address of this site (`/admin/...`) or one starting
  `https://`. Nothing else is accepted, so a link can't run script.
- `dismissible()` adds a close button. The browser remembers what was closed,
  per resource, until the words (or tone, or link) change, which shows it again.
- `authorize(|ctx, pid| async { .. })` shows it only to users it says yes to.
  Others are never sent it. A resource's callouts are also only sent to those
  who may read the resource.
- `only_when(|record| ..)` (a resource's only) binds it to records, judged on
  the record as the API sends it. It's on that record's page and edit form,
  not above the list or when creating. The records are the ones the user may
  see, so `rows` is respected.

`mount` refuses a callout without words, a link that isn't safe or has no
label, and `only_when` on the whole panel, which has no records.
