# Lists and search

## List loading and association queries

ActiveAdmin loads relation names in batches for the current page. Ordinary
belongs-to and many-to-many fields that point to the same resource share
the fetched target rows. Many-to-many links themselves are fetched in one
query per join declaration. Very large target sets are split into batches
to stay within database parameter limits. The cache lives only for that
page load, so label changes and permission updates are picked up on the
next request.

The first load shows placeholder rows or cards with a localized loading
announcement. When a list already has results, those stay visible while
it refreshes.

## Row controls

Tables put record controls on the right and keep them visible while scrolling
horizontally by default. Set the layout for every resource on the panel,
or override it on one resource. Related tables use the child resource's
settings.

```rust
use activeadmin::{ActiveAdmin, RowControls};

let active_admin = ActiveAdmin::new("Shop")
    .row_controls(RowControls::left().on_hover());
```

Use `RowControls::right()` for the right edge and `.floating(false)` to
scroll the controls with the other columns. With `.on_hover()`, the controls
sit behind a `⋯` button that appears on mouse hover or keyboard focus and
opens them on a click. Touch devices and mobile record cards keep the
controls visible.

Use `.row_action("publish")` on a resource that registers the `publish`
action with `Resource::action`. The button runs the action on that record
alone in the main list, related lists and mobile cards. It uses the action's
permissions, conditions, input and confirmation. At mount, each key must
appear once and name a registered record action available on the index.

## Manual record ordering

Use an integer column to keep the list's order:

```rust
products::resource()
    .field(Field::number("position").default(0))
    .reorderable("position")
```

The list opens in ascending position order. In the main list's default order
with search, filters and scopes cleared, drag a handle onto another record on
the same page or use the up and down buttons. The update checks permission on
each affected record, runs the usual save hooks and records changes in history
when history is configured. All positions changed by a move save together.
If the move encounters equal or missing positions, the current list is assigned
consecutive positions before applying the move.

Use a writable number field backed by an integer column other than the ID.
Keep the column free of unique constraints so positions can be exchanged.
Reordering works with the panel's built-in save path.

## Tree view

For records that nest, such as categories, give the resource a `belongs_to`
field that points at itself and name it:

```rust
categories::resource()
    .field(Field::text("name"))
    .field(Field::belongs_to("parent_id", "categories", "name"))
    .field(Field::number("position").default(0))
    .tree("parent_id")
    .tree_order("position")
```

The list gets a **Tree** view beside the table; add
`.default_view_type("tree")` to open on it. Records are named by the
resource's `title`. The top level loads first and a record's children when it
is opened, 100 at a time, with **Show more** for the rest.

**Order.** `tree_order` names a writable number field on an integer column; it
orders the records under one parent. Without it the tree follows the list's
default sort and only the parent can be changed. A move writes as few
positions as it can: none when there is a gap, else those up to the next gap.
Records with equal or missing positions are numbered afresh. `tree` can't be
combined with `reorderable`, `save_with`, a singleton or a custom source.

**Moving.** Drag a record by its handle onto another to put it under that one,
or, with `tree_order`, between two. From its `⋯` menu, **Move to…** picks the
new parent and **Move up** and **Move down** change the order, all with the
keyboard too. Arrow keys walk the tree, open and close it; Enter opens a
record.

A move needs `Update` on the record and on every record whose position changes,
and a parent field they may write. It runs the usual hooks, goes in the history
and saves parent and position together. No way of saving, the edit form and the
API included, puts a record under itself or one of its descendants.

**What people see.** `rows`, tenants, scopes, the trash and
[left out records](#leave-records-out) apply. A record whose parent they can't
see is shown at the top level, without saying which parent it has; reordering
it there leaves that parent as it is. Records hidden from them keep their
positions, so their order among the ones shown can tie.

While the list is searched, filtered or sorted by a column, the Tree view lists
the matches as a flat table and says so: a match can lie anywhere in the tree.
A scope narrows the tree itself, and a record whose parent is outside the scope
shows at the top.

**Dropdowns.** A `belongs_to` pointing at a tree lists its records indented,
in tree order, and the parent field of a record leaves out
that record and everything under it. With more than 500 records to offer, the
dropdown is an ordinary one to search.

The tree is stored as the parent column alone (an adjacency list), so it needs
no extra columns and stays right when your own code changes parents. Add an
index on the parent column of a large table.

## Record previews

Add a preview button to a resource list and mark the fields it shows:

```rust
products::resource()
    .field(Field::preview())
    .field(Field::text("name").show_on_preview())
    .field(Field::textarea("description").show_on_preview())
```

Hover over the button, activate it with the keyboard, or tap it on a phone.
The panel fetches the selected values when the preview opens. It uses the
resource's read rules, row scope and field visibility. Press Escape or click
outside to close it.

`Field::preview()` adds a control to tables, related lists, grid cards and
mobile cards. It takes no input and contributes no value to the detail page,
edit form, CSV or history. At mount, a preview needs a resource with a list
and at least one marked field.
Use `hide_on_index`, `hide_on_show` and `hide_on_form` together on a marked
field to display it only in the preview. Use `visible_if` to limit which
users may read it.

## Row density

`ActiveAdmin::density` sets the vertical spacing of rows in resource tables,
including `has_many` tables.

```rust
use activeadmin::{ActiveAdmin, Density};

let active_admin = ActiveAdmin::new("Shop").density(Density::Tight);
```

Use `Density::Tight` for less space, `Density::Normal` for the default
spacing, or `Density::Relaxed` for more space. Dashboard table and list
cards inherit this setting and can override it with `Card::density`.
Mobile record cards use their own spacing.

For a value from app configuration, pass a string slice with the name
`"tight"`, `"normal"` or `"relaxed"`. An unknown name makes `mount` fail
with a configuration error.

## Lists on phones

Use `mobile_card` to show a card per record below 640px. Give the list fields
you want in each card, in display order. Each card opens the record and offers
its usual actions. You can select individual cards or the whole page, sort by
the card's sortable fields, and edit inline fields in place.

```rust
use activeadmin::{Breakpoint, Field};

products::resource()
    .field(Field::text("sku").visible_from(Breakpoint::Md))
    .mobile_card(&["name", "price", "status"])
```

`visible_from` controls the table column independently of the card. Use
`Sm` (640px), `Md` (768px), `Lg` (1024px), `Xl` (1280px) or `TwoXl`
(1536px), at standard browser settings. Columns without a breakpoint appear
at any table width. These settings apply to related lists as well. Related
lists omit the field linking back to the parent.

At mount, card keys must be distinct and name fields shown on the list.
The panel only renders fields the user may see. Screen size changes the
layout, while permissions, access to rows, CSV export and history follow
their existing rules.

## Automatic refresh

Set an interval on a resource to keep its list and related lists current:

```rust
use std::time::Duration;

orders::resource().refresh_every(Duration::from_secs(30))
```

The list keeps its page, filters, sorting, and selected records while
refreshing. It updates in place so the user can continue scrolling or
working. Background refresh waits while the browser tab is hidden, a dialog is
open, or the user is editing a control in the list. A temporary read failure
keeps the displayed rows and retries on the following interval.

To have the list say when someone changes a record, instead of or besides this,
see [Realtime updates](realtime.md).

Mount rejects durations outside the browser timer range of 1 through
2,147,483,647 milliseconds.

## Search everything

Press **⌘K** (**Ctrl K**) to search every resource that has a `searchable`
field. Results are grouped by resource, a few of each, and typing a number also
finds the record with that id.

People only find what they could see anyway: their resources, their `rows`,
their fields. Records are named by the resource's `title`, else by its first
searchable field.

A `belongs_to` joins that search by the name it shows, not by the id it
stores. The other resource's read rules, `rows`, `list_where` and trash still
apply, so a record the user cannot open cannot be found through its name.

```rust
orders::resource().field(
    Field::belongs_to("customer_id", "customers", "name").searchable(),
)
```

`search_with` adds a match the columns do not express. It is combined with
the searchable columns: a row is kept when any of them matches.

```rust
orders::resource().search_with(|q| {
    Condition::all().add(orders::Column::Number.eq(q))
})
```

Searching a `belongs_to` needs a text display column. A hidden or password
column, a column that is not text, and `searchable_individually` on the
foreign key are refused at mount.

To leave a resource out:

```rust
logs::resource().hide_from_global_search()
```

## Use a search engine

Let Meilisearch, Elasticsearch or anything else answer the search box. The
panel doesn't talk to any engine itself: you give it a function that returns
the ids that match, best first, and it shows those records.

```rust
products::resource().search_ids(move |_ctx, request| {
    let engine = engine.clone();
    async move { engine.products(&request).await }
})
```

`request` has the `text` typed (never empty), `user_pid`, `tenant` and `limit`;
`_ctx` is the panel's context, with `ctx.db`. Return `Vec<activeadmin::Id>`:
integer, UUID or string, to match the resource's `id`. The error only has to implement
`Display`.

What the engine says only ever **narrows** the list. [`rows`](permissions.md),
`list_where`, scopes, filters, the trash and the tenant are applied by the
database as usual, and ids that are unknown, repeated or of the wrong type are
ignored.

- It answers the list and its counts, scope tabs, facets, date drill-down, CSV
  export, "Select all" and "Search everything". It is asked once for each
  request, however many of those the page needs, and never for an empty box.
  "Select all" reads the list page by page, so it asks once for each page.
- Records come in the engine's order, across pages, until the user sorts by a
  column. A list that is grouped, or on a calendar or timeline, keeps the order
  of that view.
- At most **1000** ids are used (`request.limit`). Filters apply after that, so
  a narrow filter or `rows` rule can show fewer matches than exist: have the
  engine filter by tenant or owner as well.
- The engine decides which fields are matched, and does so for everyone who may
  search. Don't let it search a field that some users may not see, unless you
  look at `request.user_pid` and narrow the search for them.
- It has 5 seconds, or what `.search_timeout(Duration::from_secs(2))` says. If
  it fails or is late, the reason is logged and the user reads "Search is
  temporarily unavailable"; "Search everything" still shows the other
  resources.

`mount` refuses it with `searchable()` fields or `search_with`, which would do
nothing, and on a custom source or a singleton. Give the resource a
[`title`](resources.md) so that "Search everything" can name what it finds.
[`searchable_individually`](#search-individual-columns) columns are still
searched in the database. Choosing a `belongs_to` record searches the name it
shows in the database too, and the [REST API](rest-api.md) and the
[assistant](assistant.md) have no search.

Keeping the index up to date is the app's job, for instance in the model's
`after_save` and `after_delete`. A stale id is harmless; a record that isn't
indexed isn't found. Index records in the trash too if its search should find
them.

### Meilisearch

With `reqwest` (its `json` feature) and `serde_json` in your app:

```rust
use activeadmin::{Id, SearchRequest};
use serde_json::{json, Value};

#[derive(Clone)]
pub struct Meili {
    pub http: reqwest::Client,
    pub url: String, // http://localhost:7700
    pub key: String,
}

impl Meili {
    pub async fn products(&self, request: &SearchRequest) -> Result<Vec<Id>, reqwest::Error> {
        let found: Value = self
            .http
            .post(format!("{}/indexes/products/search", self.url))
            .bearer_auth(&self.key)
            .json(&json!({
                "q": request.text,
                "limit": request.limit,
                "attributesToRetrieve": ["id"],
                // With tenancy, filter here too (make `tenant` filterable):
                // "filter": format!("tenant = {}", json!(request.tenant)),
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(found["hits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|hit| match &hit["id"] {
                Value::Number(id) => id.as_i64().map(Id::from),
                Value::String(id) => id.parse().ok(),
                _ => None,
            })
            .collect())
    }
}
```

An index returns at most `pagination.maxTotalHits` results, 1000 by default.

### Elasticsearch

The record's id is the document's `_id`:

```rust
pub async fn products(&self, request: &SearchRequest) -> Result<Vec<Id>, reqwest::Error> {
    let found: Value = self
        .http
        .post(format!("{}/products/_search", self.url))
        .header("Authorization", format!("ApiKey {}", self.key))
        .json(&json!({
            "size": request.limit,
            "_source": false,
            "query": { "bool": {
                "must": { "multi_match": {
                    "query": request.text,
                    "fields": ["name^2", "description"],
                }},
                // With tenancy, filter here too:
                // "filter": { "term": { "tenant": request.tenant } },
            }},
        }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(found["hits"]["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|hit| hit["_id"].as_str()?.parse().ok())
        .collect())
}
```

## Open records from a list

Use `link_to_record()` on any number of supported list fields:

```rust
products::resource()
    .field(Field::text("name"))
    .field(Field::number("price").link_to_record())
```

The linked value opens its own row's Show page and works with middle-click
and keyboard navigation. With explicit links, the panel leaves the first
text column as configured. Otherwise the first text column keeps its usual
link on the table. The ID remains a link. A field linked to its record shows
its value without its own link or download control on the list. For example,
a linked association shows its display label and opens the current row.
Mount rejects `link_to_record()` on fields without a list column, fields
with inline editing, or fields with a custom component.

```rust
ActiveAdmin::new("Shop").click_row_to_view(true)
```

Enable row clicks to open records by clicking a noninteractive part of a
table row or mobile card. Middle-click and Ctrl/Cmd-click open a new tab.
Links, controls, inline editors and text selection keep their usual behavior.
These settings also apply in related lists.

## Filters

Open **Filters** above the list to show the filter controls. The button shows
how many filters are active, and collapsing the panel keeps them applied.
Search remains available above the list whenever the resource enables it.

Mark a field and the list gets a filter for it:

```rust
Field::select("status", &[("draft", "Draft")]).filterable() // a dropdown
Field::number("price").filterable()                         // from … to …
Field::datetime("created_at").filterable()                  // from … to …
Field::text("sku").filterable()                             // contains …
```

`select`, `boolean` and `belongs_to` fields get a dropdown; `tags` fields filter
by one tag; `number`, `date`, `time` and `datetime` fields get a range, either
end of which may be left empty. `text`,
`textarea` and `email` fields get a box and match what's typed anywhere in them,
whatever the case (on SQLite, only for unaccented letters). Filters
combine with each other and with search. In the API they're `f.` parameters:
`?f.status=draft&f.price.from=10&f.created_at.to=2026-01-31`.

### Conditions a person adds

```rust
products::resource().dynamic_filters()
```

The filter panel can add a condition on any filterable field, on top of the
filters declared above. Each one is a field, an operator and, when the
operator needs it, a value. Conditions combine with each other and with the
declared filters: every one of them has to match. Up to eight.

What an operator can be follows the field. Text matches `contains`. A
dropdown, tag or relation matches `is`. A number or a date matches `from` or
`to`, the same bounds as a range. Every one of them also matches `null` and
`not_null`. A value is a bound parameter, so what was typed is never part of
the query text. In the API, condition `0` is
`?df.0.field=name&df.0.op=contains&df.0.value=cable`.

Mount rejects `dynamic_filters()` when the resource has no filterable field,
or when it is a singleton and has no list.

### Several options, and defaults

```rust
Field::select("status", &[("draft", "Draft"), ("published", "Published")])
    .filterable_many()      // rows with any of the ticked ones
    .filter_default("draft") // ticked when the list opens
```

Several options are separated by commas, `?f.status=draft,published`, so an
option's value can't contain a comma.

`filterable_many` also works on a `belongs_to`, where the user ticks records:
`?f.category_id=1,2`. It offers only the records the user may read, within the
target's `rows`, and adds a search box when there are too many to list. A
request with an id of the wrong type is refused.

A default is what the filter is set to when the list opens: `"draft"`,
`"true"`, a related record's id, or `"draft,published"`. Ranges can't have one.
The panel sets it, also in `has_many` lists; the API gives
every row unless asked, and the trash opens unfiltered. A link from a
[count of related records](relations.md) skips the defaults.

### How many each choice matches

```rust
Field::select("status", &[("draft", "Draft"), ("live", "Live")])
    .filterable()
    .facets()
```

The filter shows each choice with how many rows would still match if it were
the one picked. The count follows the search, the scope, the other filters
and the rows this person may see. To keep the choices comparable, the field's own
filter is left out, along with any filter that
[depends on it](#show-a-filter-only-when-it-applies). A choice with no rows
shows 0. A related list counts only the rows that point at that record.

Each field marked this way runs one grouped count when the list loads. On a
large table, leave it off.

`mount` refuses `facets` unless the field is a filterable `select` or
`status` with its own column, and one that is always shown. A singleton has
no list to count, and an action's fields can't ask for it. Someone who may
not read the resource gets nothing back. A field they may not see is left
out, as it is on the record and in its history.

`GET /admin/api/resources/products/facets` takes the list's `q`, `f.`, `s.`,
`scope`, `date` and `trashed`. The response looks like
`{ "status": { "draft": 2, "live": 4 } }`. A choice that matched nothing is
absent there; the panel shows it as 0.

### Your own filters

When one column isn't enough, write the condition yourself. The user picks from
a dropdown, or types:

```rust
use sea_orm::{ColumnTrait, Condition};
use activeadmin::CustomFilter;

products::resource()
    .filter(CustomFilter::select(
        "stock",
        "Stock",
        &[("out", "Sold out"), ("low", "Running low")],
        |value| match value {
            "out" => Condition::all().add(products::Column::Stock.eq(0)),
            _ => Condition::all().add(products::Column::Stock.between(1, 5)),
        },
    ))
    .filter(CustomFilter::text("sku", "SKU starts with", |text| {
        Condition::all().add(products::Column::Sku.starts_with(text))
    }))
```

`CustomFilter::multi_select` takes the same choices and hands your condition all
that are ticked. `.default("low")` sets any custom filter from the start.

### Choices from your code, and filters for some users

`CustomFilter::select_from` takes its choices from your code, such as the
database or whoever is asking, instead of a fixed list:

```rust
CustomFilter::select_from(
    "warehouse",
    "Warehouse",
    |choosing| async move { warehouses_of(&choosing.ctx.db, &choosing.user_pid).await },
    |value| Condition::all().add(products::Column::Warehouse.eq(value)),
)
```

The choices are read when the panel loads, for each user, and a request may only
use what was offered to that user. Since they aren't known at boot, such a
filter can't have a `.default(..)`, and `mount` refuses one.
`CustomFilter::multi_select_from` lets the user tick several choices. Your
condition receives all of them, each checked against what that user was offered.
Choices whose value contains a comma are left out, because commas separate the
values in the address.

`.visible_if(|ctx, pid| async move { .. })` shows a filter, any kind, only to
users your check says yes to. For the others it doesn't exist: it isn't listed,
and a request that uses it is refused, in the list as in a CSV export.

### Show a filter only when it applies

```rust
products::resource()
    .field(Field::select("status", &[("draft", "Draft"), ("refunded", "Refunded")]).filterable())
    .filter(
        CustomFilter::text("reason", "Refund reason", reason)
            .shown_when("status", &["refunded"]),
    )
```

`.shown_when(key, &[values])` shows the filter only while the filter `key` is set
to one of `values`. If `key` takes several values, one match is enough. For a
column's own filter, use `Field::filter_shown_when(key, &[values])`. `key` can be
a column's filter or one of your own.

When the condition no longer holds, the filter is hidden and its value is cleared
from the list and the address. The server enforces the same rule: a request that
sets a hidden filter is refused, in the list, the counts and exports. Conditions
added with `dynamic_filters` are separate and always apply.

`mount` refuses:

- a `key` that isn't a filter of the resource, or is a range, which has no single
  value;
- a blank value, or one the other filter doesn't accept (choices from
  `select_from` aren't known at boot, so they aren't checked);
- a value containing a comma, if the other filter takes several;
- filters that depend on each other in a circle.

A dropdown only ever passes one of its choices. Typed text is whatever the user
wrote: give it to the database as a value, as above, never as part of raw SQL.
Translate the name with `resources.products.filters.stock`, and the choices with
`resources.products.options.stock.out`.

### What is applied, and waiting to apply

Every filter that is set, the app's own too, appears as a chip under the
toolbar ("Status: Draft", "Price: $10.00 – $50.00"). The × on a chip takes that
filter away, and "Clear all" takes all of them away (the search box and the
scope tab are left alone).

A filter applies as soon as it's changed. For a big table, where each step is a
slow query, make the list wait for the user instead:

```rust
orders::resource().defer_filters()
```

The filter boxes then change nothing until **Apply** (or Enter) is pressed. The
chips show what is applied, and removing one or clearing all acts at once.
`mount` refuses `defer_filters` on a resource that has no filters.

### Narrow by year, month and day

For a list of things that happened over time, add a date bar:

```rust
orders::resource().date_hierarchy("created_at")
```

`created_at` is a [`date`](fields.md) or `datetime` field of the resource. The bar
sits above the list: **All dates**, then the years that have records. Click a
year and it offers that year's months, then the days of a month, each with how
many records it has. Months and days without any aren't offered, and the way back
is in the bar (`All dates › 2026 › March`).

- It goes with everything else that narrows the list: search, filters, scopes
  and the trash. The counts are of what those leave, so a year you can't reach
  isn't offered.
- The choice is in the address as `?date=2026`, `?date=2026-03` or
  `?date=2026-03-15`, so a reload or a shared link shows the same list, and
  [saved views](#saved-views) keep it. It works over the API too, on the list
  and on `GET /admin/api/resources/{name}/date_hierarchy`, which answers what the
  bar offers: `{"level": "month", "items": [{"value": "2026-03", "count": 12}]}`.
- A `datetime` is cut at midnight UTC, as its range filter is. Records with no
  date are in no year, but still in the list when nothing is picked.
- A `date` that isn't a year, `YYYY-MM` or `YYYY-MM-DD`, or that isn't a real
  day, is refused with a 422, as a bad filter is, and so is `date` on a
  resource that has no date bar.
- The years go back at most 200 from the newest.

`mount` refuses a field that doesn't exist, isn't a `date` or `datetime`, or isn't
a column of the table itself.

## Search individual columns

Add a search input below a column heading with
`Field::text("sku").searchable_individually()`. On a card list or when the
column is hidden at the current width, the input appears above the records.

The lookup matches a substring of the stored column value. All filled column
searches, the shared search, and applied filters must match. To include the
same column in the shared search, also add `.searchable()`.

The main list stores these searches in its URL, such as `?s.sku=ABC&q=mouse`.
CSV export uses the same search. Related lists apply column search within
their parent record. Mount rejects individual search for fields that cannot
be searched as database columns or are omitted from the list.

## Column alignment and attributes

Use `.align(Align::Left)`, `.align(Align::Center)`, or `.align(Align::Right)`
to align a table column's heading and cells. Numbers, money and aggregate
values align right by default, with progress bars keeping their usual layout.

```rust
Field::number("price")
    .align(Align::Center)
    .index_class("catalog-price")
    .index_data("report-key", "price")
```

The header and each data cell receive the class and
`data-column-report-key="price"`. Use lowercase letters, digits and hyphens
for the data name, beginning with a letter. Define custom CSS classes in the
panel's stylesheet. These options apply to Index table columns, including
related lists and inline-editable cells.

## Column distributions

Add `.summarizable()` to a text, select or status column to show a chart
button in its list header.

```rust
Field::select("status", &[("draft", "Draft"), ("published", "Published")])
    .filterable()
    .summarizable()
```

The chart groups matching rows by stored value across every page. It follows
search, filters, scopes and row permissions. A related list also limits the
counts to its parent record. Choice labels follow the panel language. The chart
shows up to 20 values with the highest counts and labels null or empty values
as blank.

Text fields need a text column. Select and status fields can use text, enums,
or integers. The field must be on the Index and have consistent visibility
across rows. You can still restrict it by user with `.visible_if(...)`.
A display alias can use `.summarizable()` if its source meets the same
visibility requirements.

The API is `GET /admin/api/resources/{name}/summary/{field}`. Pass the same
query parameters as the list. The response includes `values` (pairs of
`value` and `count`, with values as strings or null) and `more` (whether more
values matched). For a related list, append `/summary/{field}` to its list
endpoint.

## Column summaries

Use `.summary(...)` to show figures for the current page and all matching rows.

```rust
use activeadmin::{Field, Summary};

Field::number("price")
    .summary(Summary::Sum)
    .summary(Summary::Avg)
    .summary(Summary::Count)
    .summary(Summary::Min)
    .summary(Summary::Max)
```

Calculations run in SQL using the list's search, filters, scope and row rules.
Count counts non-null stored values, and the other measures require a stored
number field. An empty result has count zero and no numeric figure. Field
read permissions and the current scope's columns apply. Columns with
record-dependent visibility cannot declare summaries. The all-records
figures still query every matching row on a countless list.

The list API includes figures when requested with `summaries=1`. Each field
and measure has a `page` and an `all` value.

## Scopes

Tabs above a list, each showing the rows that match a condition:

```rust
use sea_orm::{ColumnTrait, Condition};

products::resource().scope("published", "Published", || {
    Condition::all().add(products::Column::Status.eq("published"))
})
```

Translate the tab with `resources.products.scopes.published`. A scope is a
shortcut, not a permission: the "All" tab still shows every row.

```rust
orders::resource()
    // …after its scopes
    .default_scope("pending") // open the list on this tab, not "All"
    .without_all()            // no "All" tab
    .count_scopes()           // "Pending 12"
```

A count is what the tab would show, given the search and filters, and costs a
query per tab. The default is picked by the panel, also in `has_many` lists; the
API gives every row unless asked for a scope, and the trash opens on all of it.
A link from a [count of related records](relations.md) opens "All", so that it
shows what was counted. With `without_all` it opens the default scope, which may
show fewer.

### Columns per scope

Give a tab its own ordered columns with `.scope_columns(scope, columns)`. The
built-in `id` appears first when included. Other names must be declared Index
fields. A misspelled scope, unknown field, duplicate column or empty declaration
stops the panel at mount.

```rust
products::resource()
    .scope("published", "Published", || {
        Condition::all().add(products::Column::Status.eq("published"))
    })
    .scope_columns("published", &["id", "price", "name"])
```

The same columns appear on desktop, in mobile cards, and in the export picker.
An export for the scope can choose a subset of those columns. With no column
list, or on the All tab, the usual resource columns apply. Field read permissions
still apply, and the Show and Edit pages keep the resource's own layout.
The underlying row query keeps the existing search, sorting and filters.

## Columns each user chooses

Let users hide columns they don't need, and put the rest in their own order:

```rust
products::resource()
    .field(Field::text("name"))
    .field(Field::text("sku").toggleable())
    .field(Field::text("notes").hidden_by_default())   // also toggleable
    .reorderable_columns()
```

The list gets a **Columns** button, beside Export, with a checkbox for each
column that is `toggleable`, arrows (and dragging) to move columns if the
resource is `reorderable_columns`, and **Reset columns** to go back to the
resource's own. The choice is kept in the browser, for each user and resource:
the server sends the same rows and columns to everyone, so search, sorting,
filters, summaries and the export still cover a hidden column.

The export box has **Only the shown columns** whenever some are hidden. A tab
with its own [columns](#columns-per-scope) keeps them, and has no menu. The
`has_many` lists on a record's page have none either.

A field that isn't in the list (`hide_on_index`) can't be `toggleable` or
`hidden_by_default`; `mount` refuses it. Whoever can't read a field never gets
its column, whatever they chose.

## Saved views

Let users save a list as it is (search, filters, sorting, tab and columns)
under a name, and open it again later:

```sh
cargo activeadmin saved-views   # with your database running
```

That creates an `admin_views` table and adds it to your panel:

```rust
ActiveAdmin::new("My App")
    .saved_views::<admin_views::Entity, admin_views::ActiveModel>()
```

By hand, the table needs `resource`, `name`, `owner_pid` and `query` (text),
`shared` (boolean) and `columns` (JSON, may be null).

Each list gets a **Views** menu: open a view, or save the list as it is now. A
view is private to whoever made it. Those who may update the resource can
**share** it, and then everyone who may read the resource has it. Only the owner
renames, shares or deletes a view, and names are up to 80 characters.

A view is not a copy of the rows, only the list asked for in the same way, so
whoever opens it gets what they may reach: their own `authorize`, `rows` and
`visible_if` apply. What they can't see is left out of the view for them (a
filter or sort by a field they don't have, a tab they aren't on) instead of
failing. The columns are the choice of
[columns each user chooses](#columns-each-user-chooses), if the resource has it.
There's no menu on `has_many` lists, and `mount` refuses a table without those
columns.

## Leave records out

To keep archived records out of the way without forbidding them:

```rust
products::resource()
    .list_where(|| Condition::all().add(products::Column::Archived.eq(false)))
```

They're left out of the list, `has_many` lists, exports, the search, counts and
sums, and what a `belongs_to` or many-to-many field offers. A form can't newly
choose one, though a record already pointing at one may keep it; that includes
"New" on the `has_many` list of a record that's left out. The trash shows
everything, and your dashboard cards query what they like.

This is not permission: a record left out still opens by its address and can be
changed. To keep users from records, use [`rows`](permissions.md).

## Page size

A list shows 20 rows, and the user can switch to 20, 50 or 100. Change either
for the whole panel, or the size for one resource:

```rust
ActiveAdmin::new("Shop")
    .per_page(25)
    .per_page_steps(&[10, 25, 50, 100])
    .resource(orders::resource().per_page(50))
```

A size is from 1 to 100. A list's own size is offered along with the steps, and
a `per_page` in the address that isn't one of them is ignored.

## Very large tables

Counting millions of rows takes long. `countless` pages without it:

```rust
events::resource().countless()
```

The list shows no total and no number of pages, just **Previous** and **Next**,
and doesn't go with `count_scopes`. Exporting still counts, to keep to its
limit. Sorting and searching a large table still need the right indexes.

## Cursor pagination

A countless page is still found by skipping every row before it, so page 10,000
is slow. With cursors, each page starts next to a row of the one before:

```rust
use activeadmin::Pagination;

events::resource()
    .default_sort_desc("occurred_at")
    .pagination(Pagination::Cursor)
```

The list has **Previous** and **Next**, with no page number or total, and
nothing is counted. Rows added or removed meanwhile don't repeat or skip the
others. It works with search, filters, scopes, the trash, related lists,
`infinite_scroll` and sorting by up to three columns, either way. `NULL`s stay
where your database sorts them.

`Pagination` also names the other two ways: `Numbered`, the default, and
`Countless`, the same as `.countless()`.

For pages to stay quick, index what the list is sorted by, followed by `id`,
for example `(occurred_at, id)`.

### The address and the cursor

The address keeps a cursor, so reload and Back show the same place. A cursor
holds the sort values and id of the row next to the page. It is therefore still
good when that row has been changed or deleted, and the page is found from
where the row was. It is encrypted with the signing key, so it shows nothing
to the person holding it, and it opens no rows that `rows`, scopes and filters
leave out. A cursor that was altered, or made for another resource, sort or
signing key, is refused with a 422 naming `cursor`; the panel then shows the
first page. A new search, filter or sort starts from the first page too.

Going back to the start of the list shows a full first page, even when rows
were removed in between. When nothing is left after a cursor, the panel returns
to the first page.

A Loco app signs with its JWT secret. Any other app must call
[`ActiveAdmin::signing_key`](getting-started.md), or `mount` fails.

### What can't be paged by cursor

The order must come from columns of the resource's own table. `mount` refuses:

- a `sortable` field that is computed (`sort_by`), ordered by the name it shows
  (`sort_by_display`), a `count` or `sum`, or read `through` another record;
- a sorted column whose type has no dependable order, such as JSON or binary;
- `count_scopes`, `reorderable` and custom sources.

A search answered by [`search_ids`](#use-a-search-engine) is shown in order of
relevance, which is no column: those results are paged by number without a
count, until the user sorts by a column.

A cursor travels in the address, so don't sort by columns that hold long text:
one over 16 KB is refused.
Exporting and **Select all** take every matching row as before; a record's
previous and next buttons show no position. Attaching records through a
many-to-many keeps its numbered pages.

## Timeline

Offer a chronological view grouped by calendar day:

```rust
events::resource().timeline("occurred_at")
```

The field must be a stored date or datetime shown on the index. Timed
records are grouped using the panel's display timezone and shown newest
first. Date-only values stay on their stored day. Records with no date
appear under **No date**. Scrolling continues to load the next page under
the same day headings, with **Load more** as an alternative.

Search, filters, scopes and row permissions are the same as in the table.
Follow the record link to edit or view its history. The **Timeline** button
is available only to readers who may see the date field. Mount rejects
non-date fields, fields with per-record visibility or custom ordering,
singletons, custom repositories, and a custom view with the same key on
the resource.

## Split view

Offer a compact list beside the selected record's detail and edit views:

```rust
tickets::resource()
    .view_type("split")
    .default_view_type("split") // optional
```

Use the list's **Split view** button to switch layouts. Click a record or
focus a record button and press **Up** or **Down** to move between loaded
rows. Edit uses the resource's regular form, permissions, validations and
history. Saving returns to the detail and refreshes the list without leaving
the page. Changing records or layouts with unsaved edits asks first. On
narrow screens the record appears below the list.

Mount rejects a split view on a singleton or a default layout that was not
enabled. A custom renderer already registered as `split` keeps its existing
behavior.

## Expand rows

Use `expand_row` to show declared fields below a record. Use
`expandable_on_index` after a `has_many` declaration to include that related
list in the same panel.

```rust
products::resource().expand_row(&["description"])

categories::resource()
    .has_many("products", "category_id")
    .expandable_on_index()
```

The arrow loads details when opened. Field visibility applies, including
rules that depend on the viewer or record. To reserve a field for expansion,
hide it on the index, Show and form views. The read-only child table uses the
normal association endpoint and its pagination, permissions and row rules.
Follow a record link to view, edit or see its history.

Mount rejects unknown or unreadable fields, duplicate expansion declarations
for an association, and row expansion on a singleton.

## Group rows

`group_by` adds a **Group by** menu that puts the table's rows under a header
for each value of a column. `default_group` opens the list already grouped:

```rust
products::resource()
    .group_by(&["status", "category_id"])
    .default_group("status")
```

Declare distinct, sortable fields using `.sortable()`. The menu includes the
configured fields the viewer can read. The list is sorted by the group first, so
a group's rows are together, then by whatever the user sorted by (three sorted
columns at most, the group counting as one). A header shows the value (a
record's name for `belongs_to`), how many of its rows are loaded, and
folds its rows away when clicked. A group that runs over two pages has a
header, with its own count, on each page. Infinite scroll counts the rows
loaded so far. Distinct values with the same display label remain separate
groups. The choice is kept in the address
(`?group=status`), and `group=` alone means no grouping. It applies to the
table, not to related lists, and doesn't go with `reorderable`. Search,
filters, scopes, permissions and row rules work as before, since only the order
changes.

## Load more instead of pages

`infinite_scroll` swaps the numbered pages for a list that grows as the user
reaches the end of the table, with a **Load more** button as the fallback:

```rust
events::resource().infinite_scroll()
```

Pages are as large as before (`per_page`) and the address keeps the last one
loaded, so going back, reloading or sharing the link brings the same rows
back. Browser Back and Forward restore the scroll position of a standalone
list after its rows have loaded. Filters, search, sorting and a new page size
start again from the first page. It works with `countless`, and doesn't go with `reorderable`, since a
row's place is only known within its page. The REST API is unchanged: it still
pages.

## Select rows

Tick rows to edit, delete or run an action on them. Shift+click ticks every row
between the last one clicked and this one. The selection stays while you change
pages or sort, and is cleared by a new search, filter or scope. It isn't kept
when you leave the list.

With a whole page ticked, "Select all 320" ticks every row that matches the
search, filters and scope, on every page. The rows are picked then and there:
what matches later isn't added. An action on picks you can't all see asks before
it runs, with or without `.confirm()`. Up to 500 records can be acted on at
once, so a longer list has to be narrowed first.

## Go through records

A record opened from a list has buttons to the one before and after it, in the
list's search, filters and order, with its place such as `3 / 120`. `K` and `J`
do the same. It carries on across pages, also when a change takes the record out
of the filter. A record that isn't on the page of the list last seen has no
buttons.

## Edit in the list

Mark the fields that can be changed without opening the record:

```rust
Field::boolean("active").inline_editable()
Field::select("status", &[("draft", "Draft"), ("published", "Published")]).inline_editable()
```

Click a cell, change the value and press **Enter**, or **Esc** to leave it as it
was. A checkbox saves as soon as it's clicked. Each save is a `PATCH` of that one
field, so permissions, `rows`, validations, hooks, history and
[edit conflicts](forms.md#edit-conflicts) all apply, and what's wrong is said in the cell.

The field has to be shown in the list and be writable. Long text, JSON, rich
text, passwords, files and many-to-many fields are edited on the form; marking
one stops `mount`.

## Export

```rust
use activeadmin::ExportFormat::{Csv, Json, Xlsx};

products::resource().exportable()                         // CSV
products::resource().export_formats(&[Csv, Xlsx, Json])   // the first is the usual one
```

The list gets an **Export** button for anyone who may read it. It opens a box
to pick the format (if there is a choice), the columns, and, when rows are
ticked, whether to export only those. It downloads every row matching the
current search, filters and scope, in the current order, up to 10,000.

- **CSV** and **XLSX** have what the list shows, in words: foreign keys and
  choices by name, dates as the panel writes them. Numbers in an XLSX are
  numbers, and text that looks like a formula is text.
- **JSON** is a list of objects keyed by field, with the stored values (a
  `belongs_to` is its id), for other programs.
- Passwords and previews are left out of all of them.

The same is available from the API, on
`.../resources/{name}/export`, with the list's own parameters and `format` (one
the resource offers), `columns` (keys separated by commas, and `id`) and `ids`
(up to 500, within what the rest of the request lets through). A request that
names a format the resource doesn't offer, a column that isn't there, or ids
that aren't ids is refused. `mount` refuses `export_formats` with none, or one
twice.

### More than 10,000 rows

A longer list is refused, so that nobody gets part of it unnoticed. To allow it:

```rust
products::resource().export_in_background()   // implies `exportable`
```

Past 10,000 rows the panel answers "Queued: Export Products." and the export
is made in the background, up to 200,000 rows, as a job in the box where those
of [actions run in the background](actions.md#in-the-background) are. When it
is made, **Download** in that box fetches the file, for an hour; the file is
then deleted. It can be cancelled while it runs. The API answers `202` with
the job, and the file is at `.../jobs/{id}/file`, for the user who asked.

The format, columns, `ids`, search, filters and [`rows`](permissions.md) are
as for a download, and are those of the user who asked. The file is kept in the
server's temporary folder, and jobs are in its memory, so they end with a
restart and are not for a setup with several servers. The 200,000 is a limit
on what one server holds in memory while it builds the file.

## When a list is empty

A list with no records says "Nothing here yet." and offers "New" to those who
may create. A list that is empty because of a search, filter or scope says
"Nothing matches" and offers to clear them; that is told apart for you.

To say more than the first, give the resource its own words:

```rust
products::resource().empty_state("No products yet", "Create the first one to see it here")
```

They show only when there are no records, not when filters hide them, and not
in the trash. Translate them with `resources.products.empty_title` and
`resources.products.empty_text` in your locale files (see
[Languages](languages.md)); a translation alone gives a resource an empty state.
`mount` refuses a title that is blank.

## Grid view

Offer a grid alongside the table with `.grid()`. Use `.default_grid()`
to open the grid first:

```rust
use activeadmin::GridCard;

products::resource()
    .grid(|row| GridCard {
        title: row["name"].as_str().unwrap_or_default().to_owned(),
        body: row["description"].as_str().map(str::to_owned),
        cover: row["cover_url"].as_str().map(str::to_owned),
        badge: row["status"].as_str().map(str::to_owned),
    })
    .default_grid()
```

Declare fields used by the callback as list fields. It receives the record
ID and visible list values. Covers accept HTTP or HTTPS image URLs.
Users can move between Table and Grid while keeping the current search,
filters, page, and selection. The chosen layout is included in the list URL
when it differs from the resource default.

## Map view

Show the current page of records on a map above the list:

```rust
places::resource()
    .field(Field::location(("latitude", "longitude")))
    .map(("latitude", "longitude"))
    .default_map()
```

You can also pass a location field key such as `.map("location")`. A
column pair must be declared through a location field or two numeric fields.
Use `.title("name")` with a readable text field to name the markers.
Clicking a marker opens that record. Search, filters, pagination, and
selection use the same list, and only complete, valid coordinates visible
to the reader produce markers. The map uses OpenStreetMap tiles.

## Custom view types

Register a key and a label with the panel. Enable that key on each resource
that offers it in the list layout switcher:

```rust
ActiveAdmin::new("Admin")
    .script(include_str!("admin.js"))
    .view_type("timeline", "Timeline")
    .resource(products::resource().view_type("timeline"))
```

The application's `admin.js` registers the renderer. This example links to
each visible record on the current page:

```js
activeadmin.view("timeline", {
  render(el, rows, info) {
    const list = document.createElement("ol");
    for (const row of rows) {
      const item = document.createElement("li");
      const link = document.createElement("a");
      link.href = info.href(row.id);
      link.textContent = String(row.name ?? row.id);
      item.append(link);
      list.append(item);
    }
    el.append(list);
  },
});
```

The renderer receives a copy of the current page's filtered, sorted rows.
The panel supplies search, filters, and pagination around the view. The
third argument includes `page`, `total`, `total_pages`, `more`, `resource`,
`locale`, and `href(id)`. A renderer can return a cleanup function to release
listeners or other resources before the page changes or the user switches views.

Use `.default_view_type("timeline")` on a resource to open its list in that
view. Translate the switcher label with `view_types.timeline` in the app's
locale files. The table appears with a message if the renderer is missing
or fails. Mount validates registration keys, the script declaration, and each
resource's enabled and default layouts.

## Row colors

Use `.row_tone()` to color rows and cards by a value in the current list:

```rust
use activeadmin::Tone;

products::resource()
    .row_tone(|record| (record["stock"] == 0).then_some(Tone::Danger))
```

The callback receives the record ID and list fields visible to the user.
Return a `Tone` to color the row or `None` for the standard appearance. Hover
and keyboard focus intensify the tone. A selected row keeps its checkbox and
gets a separate outline.

## Kanban board

Add a board for a resource with a static select or status field on its list.
Declare at least two choices. The choices supply the column order and labels.

```rust
use activeadmin::{Field, GridCard};

let orders = orders_resource()
    .field(Field::select("stage", &[
        ("new", "New"),
        ("review", "In review"),
        ("done", "Done"),
    ]))
    .kanban("stage", |row| GridCard {
        title: row["name"].as_str().unwrap_or_default().into(),
        body: row["reference"].as_str().map(str::to_owned),
        ..GridCard::default()
    });
```

The card callback receives the record ID and visible list fields. The board
uses the current list search, filters, sort, and page. Column counts describe
that page. Blank, unknown, and conditionally hidden values appear under
**Unassigned**. A user who cannot see the grouping field uses the usual list
views.

Drag a card to another column or choose a destination from its **Move to…**
control. ActiveAdmin saves the new field value as a normal edit, applying
resource and record permissions, row rules, field validation, locks, hooks, and
history. Card order follows the current list sort. The board is available on the
main resource list and leaves its table view available.

## Calendar view

Add a read-only month and week calendar to a database-backed resource list.

```rust
use activeadmin::{Field, Tone};

let events = events_resource()
    .field(Field::text("name").searchable())
    .field(Field::datetime("starts_at"))
    .field(Field::datetime("ends_at"))
    .title("name")
    .row_tone(|_| Some(Tone::Info))
    .calendar("starts_at", Some("ends_at"));
```

Use two datetime columns for timed events or two date columns for all-day
events. Both fields must be declared on the list. Pass `None` as the end field
if each record only has a start. An end is exclusive. For example, an
all-day event from June 3 through June 5 stores June 6 as its end. A missing
end or an end at or before the start displays at the start as a single entry.
Datetimes display in UTC, including those stored without an offset.

The calendar keeps the list's search, filters, and scopes and fetches the
displayed date range independently of table pagination. It shows up to 500
matching events in start order and indicates when more are available. An
event links to its record and uses the visible resource title field and
`row_tone` color. When the title is unavailable the calendar shows the
record ID. Field rules can hide the view for a user or omit individual events.

## Import records from CSV

Enable CSV import on a resource list and declare the fields users may map.

```rust
products::resource().importable(&["name", "price", "status"])
```

The import button uses the panel's read and create permissions. Its mapping
offers declared writable text, textarea, email, number, boolean, select, date,
time and datetime fields the user can edit. Select inputs use their stored
option keys. Boolean inputs accept `true`, `false`, `1` and `0`. Use the same
date and time formats as the record API. Omitted fields go through the
ordinary create defaults. The CSV itself supplies values for mapped columns,
including blank cells.

Choose a UTF-8 comma-separated file with a header row, up to 50 columns,
250 data rows and 256 KiB. The panel suggests matches from header names to
field keys. Review or change the mapping, then preview it to see sample rows
and validation errors by line number. The preview runs form validation and
leaves records untouched.

Confirm the preview to create one new record per row. Confirmation expires
after 15 minutes and can be used once. Each save reapplies field and row
permissions and runs the normal hooks and history. A save can still fail
after preview, for example because of a uniqueness conflict or a rule checked
at save time. The result reports how many rows were created and which rows
failed. To retry failures, make a new CSV containing the failed rows.
