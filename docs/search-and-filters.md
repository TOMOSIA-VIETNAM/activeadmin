# Search and filters

Help people find records. Mark fields `.searchable()` for the search box, add
filters for conditions they pick themselves, and add scopes for the ones they use
every day.

![The products list with its filter panel open: category, status, featured and tags](./images/filters.webp)

## Search everything

Press **⌘K** (**Ctrl K**) to search every resource that has a `searchable` field.
Results are grouped by resource, a few of each, and typing a number also finds the
record with that id.

People only find what they could see anyway: their resources, rows and fields.
Records are named by the resource's `title`, else by its first searchable field.

### Search by a related record's name

Find orders by typing the customer's name:

```rust
orders::resource().field(
    Field::belongs_to("customer_id", "customers", "name").searchable(),
)
```

The search uses the name shown, not the stored id. The other resource's read
rules, `rows`, `list_where` and trash still apply, so a record the user can't open
can't be found by its name.

The display column must be text. `mount` refuses a hidden or password column, a
column that isn't text, and `searchable_individually` on the foreign key.

### Add your own match

`search_with` matches something the columns can't express:

```rust
orders::resource().search_with(|q| {
    Condition::all().add(orders::Column::Number.eq(q))
})
```

A row is kept when this or any searchable column matches.

To leave a resource out of the search:

```rust
logs::resource().hide_from_global_search()
```

## Search individual columns

Put a search box under a column heading:

```rust
Field::text("sku").searchable_individually()
```

It finds values containing what you type. Every filled column box, the shared
search and the filters must all match. To include the column in the shared search
too, add `.searchable()`.

- On a card list, or when the column is hidden at this width, the box appears
  above the records.
- The main list keeps these searches in its address, such as `?s.sku=ABC&q=mouse`,
  and CSV export uses them too.
- Related lists search within their parent record.
- `mount` rejects it on fields that aren't searchable database columns or aren't
  in the list.

## Filters

Mark a field and the list gets a filter for it:

```rust
Field::select("status", &[("draft", "Draft")]).filterable() // a dropdown
Field::number("price").filterable()                         // from … to …
Field::datetime("created_at").filterable()                  // from … to …
Field::text("sku").filterable()                             // contains …
```

| Field | Filter |
|---|---|
| `select`, `boolean`, `belongs_to` | A dropdown. |
| `tags` | One tag. |
| `number`, `date`, `time`, `datetime` | A range; either end may be empty. |
| `text`, `textarea`, `email` | A box matching anywhere in the value, ignoring case (on SQLite, only for unaccented letters). |

Press **Filters** above the list to show them. The button counts the active ones,
and closing the panel keeps them applied. The search box stays visible.

Filters combine with each other and with search. In the API they are `f.`
parameters: `?f.status=draft&f.price.from=10&f.created_at.to=2026-01-31`.

### Conditions a person adds

Let people build their own conditions:

```rust
products::resource().dynamic_filters()
```

The filter panel then adds conditions on any filterable field, up to eight, on top
of the declared filters. All of them must match. Each is a field, an operator and,
if needed, a value.

| Field | Operators |
|---|---|
| Text | `contains` |
| Dropdown, tag, relation | `is` |
| Number, date | `from`, `to` (the same bounds as a range) |
| All of them | `null`, `not_null` |

Typed values are bound parameters, never part of the query text. In the API,
condition `0` is `?df.0.field=name&df.0.op=contains&df.0.value=cable`.

`mount` rejects `dynamic_filters()` on a resource with no filterable field, or a
singleton, which has no list.

### Several options, and defaults

Tick several choices, and start with one ticked:

```rust
Field::select("status", &[("draft", "Draft"), ("published", "Published")])
    .filterable_many()       // rows with any of the ticked ones
    .filter_default("draft") // ticked when the list opens
```

Several options are comma-separated, `?f.status=draft,published`, so a value can't
contain a comma.

`filterable_many` also works on a `belongs_to`, where people tick records:
`?f.category_id=1,2`. It offers only records the user may read, within the
target's `rows`, with a search box when there are many. An id of the wrong type is
refused.

A default is what the filter is set to when the list opens: `"draft"`, `"true"`, a
related record's id, or `"draft,published"`.

- Ranges can't have one.
- The panel applies it, in `has_many` lists too. The API returns every row unless
  asked, and the trash opens unfiltered.
- A link from a [count of related records](relations.md) skips defaults.

### How many each choice matches

Show a count beside every choice:

```rust
Field::select("status", &[("draft", "Draft"), ("live", "Live")])
    .filterable()
    .facets()
```

Each count is how many rows would match if you picked that choice. It follows the
search, scope, other filters and the rows you may see. The field's own filter is
left out, so choices stay comparable, and so is any filter that
[depends on it](#show-a-filter-only-when-it-applies). A choice with no rows shows
0, and a related list counts only its record's rows.

Each such field runs one grouped count when the list loads, so leave it off on a
large table.

`mount` refuses `facets` unless the field is a filterable `select` or `status`
with its own column, always shown. A singleton has no list to count, and action
fields can't ask for it. Someone who can't read the resource gets nothing, and a
hidden field is left out.

In the API, `GET /admin/api/resources/products/facets` takes the list's `q`, `f.`,
`s.`, `scope`, `date` and `trashed`, and returns
`{ "status": { "draft": 2, "live": 4 } }`. A choice with no match is absent; the
panel shows 0.

### Your own filters

When one column isn't enough, write the condition yourself:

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

| Filter | What your function gets |
|---|---|
| `CustomFilter::select` | The picked choice. |
| `CustomFilter::multi_select` | All ticked choices. |
| `CustomFilter::text` | What was typed. |

`.default("low")` sets any custom filter from the start. A dropdown only passes its
own choices. Typed text is whatever the user wrote: give it to the database as a
value, as above, never as part of raw SQL. Translate names with
`resources.products.filters.stock` and choices with
`resources.products.options.stock.out`.

### Choices from your code, and filters for some users

Load the choices from your database, or per user:

```rust
CustomFilter::select_from(
    "warehouse",
    "Warehouse",
    |choosing| async move { warehouses_of(&choosing.ctx.db, &choosing.user_pid).await },
    |value| Condition::all().add(products::Column::Warehouse.eq(value)),
)
```

Choices are read when the panel loads, for each user, and a request may only use
those offered to that user. Since they aren't known at boot, `mount` refuses a
`.default(..)`.

`CustomFilter::multi_select_from` allows several ticks. Your function gets all of
them, each checked against what that user was offered. Choices containing a comma
are left out, since commas separate values in the address.

To show any filter only to some users:

```rust
.visible_if(|ctx, pid| async move { .. })
```

For everyone else it doesn't exist: it isn't listed, and a request using it is
refused, in the list and in CSV export.

### Show a filter only when it applies

Ask for a refund reason only when looking at refunds:

```rust
products::resource()
    .field(Field::select("status", &[("draft", "Draft"), ("refunded", "Refunded")]).filterable())
    .filter(
        CustomFilter::text("reason", "Refund reason", reason)
            .shown_when("status", &["refunded"]),
    )
```

`.shown_when(key, &[values])` shows the filter only while filter `key` is one of
`values`. With several values picked, one match is enough. For a column's own
filter, use `Field::filter_shown_when(key, &[values])`. `key` can be a column
filter or your own.

When the condition stops holding, the filter is hidden and its value cleared from
the list and address. The server enforces this: a request setting a hidden filter
is refused, in the list, counts and exports. `dynamic_filters` conditions are
separate and always apply.

`mount` refuses:

- a `key` that isn't a filter of the resource, or is a range, which has no single
  value;
- a blank value, or one the other filter doesn't accept (`select_from` choices
  aren't known at boot, so aren't checked);
- a value with a comma, if the other filter takes several;
- filters depending on each other in a circle.

### What is applied, and waiting to apply

Every active filter shows as a chip under the toolbar, such as "Status: Draft" or
"Price: $10.00 – $50.00". The × removes one, and **Clear all** removes them all,
leaving the search box and scope tab alone.

A filter applies as soon as you change it. On a big table, where each change is a
slow query, wait for the user instead:

```rust
orders::resource().defer_filters()
```

Then nothing changes until **Apply** (or Enter). Removing a chip and clearing all
still act at once. `mount` refuses it on a resource with no filters.

### Narrow by year, month and day

For records that happen over time, add a date bar:

```rust
orders::resource().date_hierarchy("created_at")
```

The field is a [`date`](value-fields.md#dates-and-times) or `datetime` of the resource. The bar above
the list shows **All dates** and the years with records. Click a year for its
months, then a month for its days, each with a count. Empty months and days aren't
offered. The path back is in the bar: `All dates › 2026 › March`.

- It combines with search, filters, scopes and the trash, and counts follow them.
- The choice is in the address (`?date=2026`, `?date=2026-03` or
  `?date=2026-03-15`), so reload and shared links work, and
  [saved views](#saved-views) keep it.
- The API takes it on the list, and
  `GET /admin/api/resources/{name}/date_hierarchy` returns what the bar offers:
  `{"level": "month", "items": [{"value": "2026-03", "count": 12}]}`.
- A `datetime` is cut at midnight UTC, like its range filter. Records with no date
  are in no year, but stay in the list when nothing is picked.
- A `date` that isn't a year, `YYYY-MM` or a real `YYYY-MM-DD` is a 422, and so is
  `date` on a resource with no date bar.
- Years go back at most 200 from the newest.

`mount` refuses a field that doesn't exist, isn't a `date` or `datetime`, or isn't
a column of the table.

## Scopes

Tabs above a list, each showing the rows that match a condition:

```rust
use sea_orm::{ColumnTrait, Condition};

products::resource().scope("published", "Published", || {
    Condition::all().add(products::Column::Status.eq("published"))
})
```

A scope is a shortcut, not a permission: the **All** tab still shows every row.
Translate a tab with `resources.products.scopes.published`.

```rust
orders::resource()
    // …after its scopes
    .default_scope("pending") // open the list on this tab, not "All"
    .without_all()            // no "All" tab
    .count_scopes()           // "Pending 12"
```

A count is what the tab would show with the current search and filters, and costs a
query per tab.

The panel picks the default scope, in `has_many` lists too. The API returns every
row unless asked for a scope, and the trash opens on everything. A link from a
[count of related records](relations.md) opens **All**, to show what was counted.
With `without_all` it opens the default scope, which may show fewer.

### Columns per scope

Give a tab its own columns, in its own order:

```rust
products::resource()
    .scope("published", "Published", || {
        Condition::all().add(products::Column::Status.eq("published"))
    })
    .scope_columns("published", &["id", "price", "name"])
```

`id` is built in and comes first when included. Other names must be declared list
fields. A misspelled scope, unknown field, duplicate or empty list stops `mount`.

The same columns show on desktop, mobile cards and the export picker, where you
can choose some of them. Tabs without a list, and **All**, use the resource's
columns. Read permissions still apply, record and edit pages keep their layout,
and search, sorting and filters work as usual.

## Saved views

Let people save a list as it is (search, filters, sorting, tab and columns) and
open it later:

```sh
cargo activeadmin saved-views   # with your database running
```

This creates an `admin_views` table and adds it to your panel:

```rust
ActiveAdmin::new("My App")
    .saved_views::<admin_views::Entity, admin_views::ActiveModel>()
```

To make the table by hand, it needs `resource`, `name`, `owner_pid` and `query`
(text), `shared` (boolean) and `columns` (JSON, may be null). `mount` refuses a
table without them.

Each list gets a **Views** menu to open a view or save the current one. Views are
private to their author. Someone who may update the resource can **share** one,
and then everyone who may read the resource has it. Only the owner renames, shares
or deletes it. Names are up to 80 characters.

A view saves how you asked for the list, not the rows. Whoever opens it gets what
they may reach, with their own `authorize`, `rows` and `visible_if`. Anything they
can't see, such as a filter on a hidden field, is left out instead of failing. The
columns are those of
[columns each user chooses](lists.md#columns-each-user-chooses), if the resource
has it. `has_many` lists have no menu.

## Leave records out

Keep archived records out of the way, without forbidding them:

```rust
products::resource()
    .list_where(|| Condition::all().add(products::Column::Archived.eq(false)))
```

They are left out of lists, `has_many` lists, exports, search, counts, sums and
what `belongs_to` or many-to-many fields offer. A form can't newly choose one,
including **New** on a left-out record's `has_many` list, though a record already
pointing at one keeps it. The trash shows everything, and dashboard cards query
what they like.

This is not permission: such a record still opens by address and can be changed.
To keep users from records, use [`rows`](permissions.md).

## Use a search engine

Let Meilisearch, Elasticsearch or anything else answer the search box. You give
the panel a function that returns matching ids, best first, and it shows those
records:

```rust
products::resource().search_ids(move |_ctx, request| {
    let engine = engine.clone();
    async move { engine.products(&request).await }
})
```

- `request` has `text` (never empty), `user_pid`, `tenant` and `limit`. `_ctx` is
  the panel's context, with `ctx.db`.
- Return `Vec<activeadmin::Id>` (integer, UUID or string, matching the resource's
  `id`). The error only needs `Display`.

The engine only ever **narrows** the list. The database still applies
[`rows`](permissions.md), `list_where`, scopes, filters, trash and tenant, and
ignores unknown, repeated or wrong-type ids.

### What it affects

- It answers the list and its counts, scope tabs, facets, date drill-down, CSV
  export, **Select all** and **Search everything**. It is asked once per request
  and never for an empty box. **Select all** reads page by page, so once per page.
- Records keep the engine's order across pages until the user sorts by a column.
  Grouped, calendar and timeline views keep their own order.
- At most **1000** ids are used (`request.limit`). Filters apply after that, so a
  narrow filter or `rows` rule can show fewer matches than exist: have the engine
  filter by tenant or owner too.
- The engine decides which fields match, for everyone. Don't let it search a field
  some users may not see, unless you check `request.user_pid` and narrow for them.
- It has 5 seconds, or `.search_timeout(Duration::from_secs(2))`. On failure or
  timeout the reason is logged, the user reads "Search is temporarily
  unavailable", and **Search everything** still shows other resources.

`mount` refuses it with `searchable()` fields or `search_with`, which would do
nothing, and on a custom source or singleton. Give the resource a
[`title`](resources.md) so **Search everything** can name results.

Still searched in the database:
[`searchable_individually`](#search-individual-columns) columns, and the names in
`belongs_to` choices. The [REST API](rest-api.md) and the
[assistant](assistant.md) have no search.

Keeping the index current is your app's job, for instance in the model's
`after_save` and `after_delete`. A stale id is harmless, and a record that isn't
indexed isn't found. Index trashed records too if its search should find them.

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
