# Resources

## Record types on a shared table

Declare one resource per type on a table that has a text discriminator
column. For example, a table called `vehicles` can back a general resource
and a separate car resource:

```rust,ignore
let vehicles = Resource::new::<vehicles::Entity, vehicles::ActiveModel>("vehicles", "Vehicles")
    .field(Field::text("name"));
let cars = Resource::new::<vehicles::Entity, vehicles::ActiveModel>("cars", "Cars")
    .discriminator("kind", "car")
    .field(Field::text("name"));
let active_admin = ActiveAdmin::new("Fleet").resource(vehicles).resource(cars);
```

The car resource only reaches rows with `kind = "car"`. Its own user and
tenant row rules still apply. Creating a car sets `kind` automatically,
including from imports and nested forms. A caller cannot change the type
through the car resource. The model and database migration still belong to
the host app.

An association can point to `vehicles` and use the same dropdown for every
type. Its record link opens `cars` when the viewer can read the matching car
there. The general list and search results resolve detail links the same
way. A record with no matching accessible type keeps the general link.
Edits and actions continue to use the rules of the resource offering them.

Resources on a table use one discriminator column with distinct values.
Use a text column whose collation distinguishes the types you configure.
Mount rejects invalid columns, duplicate values, and editable fields on a
typed resource that would write its discriminator.

## Resources without a table

`Resource::array` takes a schema and JSON records for a read-only list and
Show page:

```rust
use sea_orm::ColumnType;
use serde_json::json;
use activeadmin::{Field, Resource, SourceColumn};

let statuses = Resource::array(
    "statuses",
    "Statuses",
    vec![
        SourceColumn { name: "id".into(), kind: ColumnType::BigInteger, nullable: false },
        SourceColumn { name: "label".into(), kind: ColumnType::Text, nullable: false },
    ],
    vec![json!({ "id": 1, "label": "Ready" })],
)
.field(Field::text("label").searchable().sortable())
.title("label");
```

For a remote API, implement `CustomRepo` and pass it to `Resource::custom`.
This example uses an app dependency on `reqwest` with JSON and TLS enabled.
It reads a small directory as an array. The app owns the endpoint, HTTP
client and any credentials.

```rust,ignore
use sea_orm::ColumnType;
use serde_json::Value;
use activeadmin::{CustomRepo, Field, Id, Resource, SourceColumn, SourcePage, SourceQuery};

struct Directory {
    client: reqwest::Client,
    endpoint: reqwest::Url,
}

impl Directory {
    async fn all(&self) -> Result<Vec<Value>, String> {
        self.client.get(self.endpoint.clone()).send().await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| error.without_url().to_string())?
            .json().await.map_err(|error| error.to_string())
    }
}

impl CustomRepo for Directory {
    fn columns(&self) -> Vec<SourceColumn> {
        vec![
            SourceColumn { name: "id".into(), kind: ColumnType::BigInteger, nullable: false },
            SourceColumn { name: "name".into(), kind: ColumnType::Text, nullable: false },
        ]
    }

    async fn page(&self, query: SourceQuery) -> Result<SourcePage, String> {
        Ok(query.select(&self.all().await?))
    }

    async fn find(&self, id: Id) -> Result<Option<Value>, String> {
        Ok(self.all().await?.into_iter().find(|row| row["id"].as_i64() == id.as_i64()))
    }
}

let directory = Resource::custom(
    "directory",
    "Directory",
    Directory {
        client: reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).build()?,
        endpoint: "https://jsonplaceholder.typicode.com/users".parse()?,
    },
)
.field(Field::text("name").searchable().sortable())
.title("name");
```

Register either resource with `ActiveAdmin::resource`. Its schema describes the
returned values. Each record needs a stable, unique integer, UUID or string `id`.
The panel exposes only the declared fields and applies resource and field
permissions. Mount checks the schema and incompatible declarations. A
provider can also check its configuration using `CustomRepo::check`.

For larger APIs, translate `SourceQuery` into upstream parameters and return
the matching total with the requested slice. A zero limit requests the total
alone. For small, complete snapshots, `SourceQuery::select` handles sorting,
search, filters and paging in memory.

A provider can separately opt in to Create, Update and Delete with
`CustomRepo::supports` and the corresponding methods. The panel still checks
resource and record permissions and runs normal field validation and save
hooks. The provider is responsible for persisting each operation atomically.
Database associations, SQL row rules and scopes, and features that require a
database transaction across records are unavailable for a custom source.

## Open the resource in your editor

Use `ActiveAdmin::editor(Editor::VsCode)` or
`ActiveAdmin::editor(Editor::Cursor)` to add an **Open in editor** link to
resource lists and record pages. The app must use a debug build and run in
Loco's `development` environment.

The link looks for `src/admin/<resource>.rs` relative to the app's working
directory. For a different layout, use `.editor_source("src/admin/shop/orders.rs")`
on the resource. In development, an explicit file must exist under the
app directory at mount. A resource without a conventional or explicit file
has no link.

Open the panel in a browser on the machine with the editor and source
checkout. The browser hands the local file path to the registered editor.

## Record titles

Pages call a record `Products #12` unless you name a column for it:

```rust
products::resource().title("name")
```

The same title heads the browser tab, followed by the name of the app:
`Mouse #3 — Admin`. A list says `Products — Admin`, a form `Edit: Mouse #3`,
and the dashboard, a custom page and an error say their own heading.

## Cover images and avatars

Declare which fields supply the images on a record's Show page:

```rust
products::resource()
    .field(Field::external_image("photo"))
    .field(Field::file("banner").accept(&["image/*"]))
    .avatar("photo")
    .cover("banner")
    .record_images_on_index()
```

The avatar appears beside the heading, and the cover is a wide banner under
it. `record_images_on_index` also shows them in tables and cards. A grid's
own cover takes precedence on its cards.

Use an external image or text field holding an absolute HTTP(S) URL, or a
single file field holding an image. Mount checks the declared source fields
and requires a list when images are enabled on the index. A missing value or
unavailable image is omitted. Images follow the source field's user and
record visibility. Uploaded images also require permission to download,
and the panel uses thumbnails in lists when available. You can hide a
source from the ordinary detail fields with `hide_on_show` or from its
list column with `hide_on_index` and still display it as a cover or avatar.

## Record heading details

Show a record ID, timestamps or links next to the title on Show and Edit:

```rust
use activeadmin::{Discreet, DiscreetLink};

products::resource().discreet(&[
    Discreet::Id,
    Discreet::Timestamps,
    Discreet::Link(DiscreetLink::new("guide", "Product guide", "/help/products").icon("file")),
    Discreet::Link(DiscreetLink::for_record("catalog", "Catalog entry", |record| {
        let slug = record["slug"].as_str()?;
        Some(format!("/catalog/{slug}"))
    })),
])
```

`Timestamps` uses whichever of `created_at` and `updated_at` exist as timestamp
columns. Open **Timestamps** to see their values in the panel's time zone and
format. A timestamp configured as a field still follows its user and record
visibility rules.

Record links receive the fields available for this user and record. Return
`None` to omit the link. Destinations must be site paths starting with `/`
or HTTP(S) URLs. Mount rejects invalid fixed links, duplicate keys and an
invalid timestamp declaration. An invalid destination returned for an
individual record is omitted. Translate link labels at
`resources.products.discreet.<key>` in your locale files.

## Order and page size

A list shows the newest records first, 20 to a page. Change either:

```rust
products::resource()
    .default_sort("name")       // or .default_sort_desc("published_at")
    .per_page(50)
```

Break ties with up to two more columns:

```rust
products::resource()
    .default_sort("status")
    .then_sort_desc("price")    // or .then_sort("name")
```

A user sorts by a column marked `sortable` by clicking its heading, and adds
more with Shift+click: once for smallest first, again to turn it round, a third
time to drop it. The address keeps it as `?sort=status,-price`, which the API
and the CSV export take too.

The column needn't be a field. Users can still sort by any `sortable` column and
switch between page sizes.

What a list is showing (search, filters, scope, sorting, page) is kept in its
address, so it survives a reload and can be sent to someone else.

## Panels and tabs

Group a long record into headed panels, or tabs:

```rust
Resource::new::<Entity, ActiveModel>("products", "Products")
    .field(Field::text("name"))
    .panel("Pricing", [Field::number("price"), Field::number("cost")])
    .tab("Description", [Field::textarea("description")])
    .tab("Media", [Field::file("photo")])
```

Fields outside any group come first, then panels and
[cards](#cards-and-the-place-of-the-heading), then the tabs. Translate their
names under `resources.products.sections.Pricing`.

Use `Panel` and `Tab` to add display options:

```rust,ignore
use activeadmin::{Field, Panel, Tab};

products::resource()
    .panel_with(Panel::new("Pricing")
        .description("Amounts before tax")
        .fields([Field::number("price")]))
    .tab_with(Tab::new("Media")
        .key("media")
        .description("Files attached to this product")
        .badge(|record| record["attachment_count"].as_u64().unwrap_or(0))
        .lazy()
        .fields([Field::files("attachments")]))
```

The selected tab appears in the URL fragment. Give a tab a stable `key`
such as `media` to keep links like `#sm-tab-media` working after reordering
tabs or changing their labels. Keys start with a lowercase letter and may
contain lowercase letters, digits, hyphens or underscores. Translate
descriptions under `resources.products.section_descriptions`, using the key
when set and the declared label otherwise.

On a record page, `.lazy()` fetches the tab's fields when it first opens.
`.manual()` waits for a **Load tab** click. Both offer a retry if loading
fails. Forms load all their values up front so users can save and see
validation errors across tabs. Badges count from the saved record.

`.visible_if(|ctx, pid| async move { … })` controls which users may see
the group and its fields. `.visible_when(|record| …)` hides the layout group
on the record page and edit form when the stored row fails the check. Use
field and resource permissions to restrict access through other views and
operations. The record predicate is evaluated on saved rows.

### Section navigation

Add `.section_nav()` to a resource with long record pages or forms. The
**On this page** menu lists visible panels and tabs. On a record page it
also lists the related lists the user may access. Selecting a tab opens it
and jumps to it. Section links add a fragment to the URL so you can reload,
share, or revisit that part of the same page. Labels use the current panel
language.

Use nonblank names for panels and tabs when enabling section navigation.
Panels with no visible fields, cards outside a panel and a sidebar without a
title have no menu entry.

## Fields side by side, and a sidebar

A field takes a whole row unless it says how much:

```rust
.field(Field::text("first_name").width(Width::Half))
.field(Field::text("last_name").width(Width::Half))
.field(Field::text("title").stacked())
.sidebar([Field::select("status", &[("draft", "Draft")]), Field::datetime("created_at")])
```

- `Width` is `Full`, `TwoThirds`, `Half` or `Third`. Neighbours that add up to a
  row share it; a field that doesn't fit goes on to the next row. On a narrow
  screen every field takes a whole row. It works in panels and tabs too.
- A field narrower than a row has its label above it, since there's no room
  beside it. `stacked()` does the same for a whole-row field.
- Widths that don't add up to a row leave the rest of it blank. `mount` logs a
  warning naming those fields, in case it isn't meant.
- `sidebar` puts fields in a narrow column beside the others, on a record's
  page and in its form, with their labels above. A resource has one, and its
  fields can't have a `width`; `mount` refuses both.

Give the sidebar a title, or put it before the other fields, with
`sidebar_with`. `start()` is the left in a left-to-right language; on a narrow
screen the sidebar's fields then come first.

```rust,ignore
use activeadmin::{Field, Sidebar};

posts::resource()
    .sidebar_with(Sidebar::new()
        .title("Publishing")
        .start()
        .fields([Field::datetime("published_at")]))
```

To put every label above its field across the panel, use `stacked_fields` on
the panel. `label_beside` leaves a field out:

```rust,ignore
ActiveAdmin::new("Shop").stacked_fields()

Field::text("sku").label_beside()
```

`mount` refuses `label_beside` on a field narrower than a row or in the
sidebar, where there's no room for it.

### Cards, and the place of the heading

A `FieldCard` sets a few fields apart, more lightly than a panel: its title and
description are inside the card, and both can be left out. Use it among the
panels, or inside a panel, a tab or the sidebar:

```rust,ignore
use activeadmin::{Field, FieldCard, Panel};

orders::resource()
    .field_card(FieldCard::new("").fields([Field::select("status", STATUSES)]))
    .page_header()
    .panel_with(Panel::new("Delivery")
        .fields([Field::text("carrier")])
        .card(FieldCard::new("Address")
            .description("Where it's sent")
            .fields([Field::text("city"), Field::text("street")])))
```

`page_header` puts the page's heading and buttons below the panels and cards
declared before it, on a record's page and in its form. Without it they're at the
top. It goes after at least one panel or card, and before the tabs and the
sidebar; fields outside any group stay below it. `mount` refuses anything else,
and a card with no fields.

Translate a card's title and the sidebar's under
`resources.products.sections`, and a card's description under
`resources.products.section_descriptions`, as for a panel.

## Resource descriptions and public pages

Use `.description("Products available in the catalog")` to add a short
description to list and record pages. Translate it in your app's locale files
under `resources.products.description`.

Use `.public_path("/catalog")` for a fixed destination, or build the link
from visible record fields:

```rust
products::resource().public_url(|record| {
    let slug = record["slug"].as_str()?;
    Some(format!("/products/{slug}"))
})
```

Show opens the public page in a new tab. Use same-site paths starting with
`/` or absolute HTTP(S) URLs. Mount rejects blank descriptions and invalid
fixed destinations. Return `None` to omit a link for an individual record.
An invalid computed destination is omitted too.

## A resource with one record

For what there is one of, such as the settings of the app:

```rust
Resource::singleton::<settings::Entity, settings::ActiveModel>("settings", "Settings")
    .field(Field::text("site_name"))
    .icon("settings")
```

Its entry in the menu opens the form of its record, and saving goes back to
that form. The record is made the first time the form is saved. There's no
list, no deleting and no export, and a second record is refused with a 422
(through the API too), whoever asks.

Fields, hooks, `authorize`, `rows`, `visible_if` and the history work as on any
resource: the history is on the record's page, and a user who may read it but
not change it sees the record as it is. If `rows` keeps a user from the record
there is, they're shown the form for a new one, which is refused.

`mount` refuses what only a list has: `exportable`, scopes, `duplicable`, bulk
editing and the trash.

## Resource colors and shortcuts

```rust,ignore
Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
    .icon("box")
    .color("#16a34a")
    .hotkey("g p")
```

The six-digit hex color adds an accent to the menu entry and to list, record,
and form headings. It works with or without an icon.

Press g, then p to open the list from anywhere in the panel. The shortcut is
shown in the menu and the keyboard shortcuts dialog when the resource's menu
entry is visible to the signed-in user. A custom menu item can supply its
own shortcut. Shortcuts pause while typing or when a dialog is open, and
respect the panel's shortcut and badge settings.

Use one to three lowercase letters or digits separated by single spaces.
Mount rejects invalid colors, duplicate shortcuts, ambiguous prefixes,
conflicts with built-in shortcuts, and resource shortcuts on singletons.

## Menu

Group resources under headings and give them an icon:

```rust
products::resource().group("Shop").icon("box")
```

`.icon()` accepts these values on a resource or a page:

- `Icon::heroicon("cube")`, a bundled
  [Heroicons 24px Outline](https://github.com/tailwindlabs/heroicons/tree/v2.2.0/optimized/24/outline)
  SVG. Import `activeadmin::Icon`. Unknown Heroicons fail at mount.

- A name the panel draws itself: `bell`, `box`, `briefcase`, `building`,
  `calendar`, `cart`, `chart`, `clock`, `credit-card`, `database`, `file`,
  `folder`, `gift`, `globe`, `heart`, `home`, `image`, `inbox`, `layers`,
  `list`, `lock`, `mail`, `message`, `money`, `settings`, `shield`, `star`,
  `tag`, `truck`, `user` or `users`.
- The address of a picture your app serves, starting with `/`, such as
  `/static/icons/invoice.svg`. It is used as a stencil: only its shape shows,
  in the colour of the text.
- Anything else is written as it is, so an emoji works: `.icon("📦")`.

The sidebar can be collapsed to its icons. An entry with neither an icon nor
a resource color then shows its first letter.

A resource reached from somewhere else, such as the lines of an order, can stay
out of the menu:

```rust
line_items::resource().hide_from_menu()
```

Its pages still open by their address, and `belongs_to` choices, `has_many`
lists and the search work as before. It keeps nobody out: that's what
[permissions](permissions.md) are for. It can't have a `group` as well.
