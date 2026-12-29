# Resources

A resource is one admin page over a table: a list, a record page and forms. You
give it a SeaORM entity, a key that becomes the address, and a label:

```rust,ignore
Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
    .field(Field::text("name"))
```

This page covers the resource itself: its title, layout, order and place in the
menu. What goes in it is in [Fields](fields.md) and [Relations](relations.md).

## Record types on a shared table

One table can hold several kinds of record, told apart by a text column. Give
each kind its own resource. Here a `vehicles` table backs a general resource and
one for cars:

```rust,ignore
let vehicles = Resource::new::<vehicles::Entity, vehicles::ActiveModel>("vehicles", "Vehicles")
    .field(Field::text("name"));
let cars = Resource::new::<vehicles::Entity, vehicles::ActiveModel>("cars", "Cars")
    .discriminator("kind", "car")
    .field(Field::text("name"));
let active_admin = ActiveAdmin::new("Fleet").resource(vehicles).resource(cars);
```

The car resource only reaches rows with `kind = "car"`, and its own user and
tenant row rules still apply. Creating a car sets `kind` for you, imports and
nested forms included. Nobody can change the type through the car resource. The
model and the migration are still yours.

An association can point to `vehicles` and offer every type in one dropdown. A
record's link opens `cars` if the viewer can read that car there, and keeps the
general link otherwise. The general list and search results do the same. Edits
and actions follow the rules of the resource offering them.

- Resources on a table share one discriminator column, with different values.
- Use a text column whose collation tells your types apart.
- `mount` rejects invalid columns, duplicate values, and editable fields that
  would write the discriminator.

## Resources without a table

Your records don't have to come from the database. `Resource::array` takes a
schema and JSON records, and gives a read-only list and record page:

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

### From a remote API

Implement `CustomRepo` and pass it to `Resource::custom`. This example reads a
small directory as one array. It needs `reqwest` with JSON and TLS in your app,
which owns the endpoint, the HTTP client and any credentials.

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

Register either kind with `ActiveAdmin::resource`.

- The schema describes the values returned. Each record needs a stable, unique
  integer, UUID or string `id`.
- Only declared fields are shown, with resource and field permissions applied.
- `mount` checks the schema and rejects incompatible declarations. A provider can
  check its own configuration with `CustomRepo::check`.

For a large API, turn `SourceQuery` into the API's parameters and return the
requested slice with the matching total. A limit of zero asks for the total only.
For a small, complete set, `SourceQuery::select` does the sorting, search,
filters and paging in memory.

### Writing to a custom source

Opt in to create, update and delete with `CustomRepo::supports` and the matching
methods. The panel still checks permissions, validates fields and runs save
hooks. Your provider must save each operation atomically.

A custom source can't have database associations, SQL row rules or scopes, or
features that need a transaction across records.

## Open the resource in your editor

Add an **Open in editor** link to lists and record pages while you develop:

```rust
ActiveAdmin::new("Shop").editor(Editor::VsCode)   // or Editor::Cursor
```

It works in a debug build running in Loco's `development` environment. Open the
panel on the machine that has your editor and source code, since the browser
hands the local file path to the editor.

The link looks for `src/admin/<resource>.rs` under the app's working directory.
If your file is elsewhere, set it on the resource:

```rust
.editor_source("src/admin/shop/orders.rs")
```

In development, that file must exist under the app directory, or `mount` fails. A
resource with no such file has no link.

## Record titles

A record is called `Products #12` until you name a column for its title:

```rust
products::resource().title("name")
```

The title also heads the browser tab, followed by the app's name:
`Mouse #3 — Admin`. A list says `Products — Admin`, a form `Edit: Mouse #3`, and
the dashboard, custom pages and errors use their own headings.

## Cover images and avatars

Put a picture at the top of a record's page:

```rust
products::resource()
    .field(Field::external_image("photo"))
    .field(Field::file("banner").accept(&["image/*"]))
    .avatar("photo")               // beside the heading
    .cover("banner")               // a wide banner under it
    .record_images_on_index()      // in tables and cards too
```

A grid view's own cover wins on its cards.

The source can be an external image or text field with an absolute HTTP(S) URL,
or a single file field holding an image.

- A missing value or unavailable image is left out.
- Images follow the source field's user and record visibility. Uploads also need
  permission to download. Lists use thumbnails when there are any.
- You can hide the source field with `hide_on_show` or `hide_on_index` and still
  use it as a cover or avatar.
- `mount` checks the source fields, and requires a list for images on the index.

## Record heading details

Show the ID, timestamps or links beside the title on the record and edit pages:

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

`Timestamps` uses `created_at` and `updated_at`, whichever exist as timestamp
columns. Open it to see their values in the panel's time zone and format. A
timestamp declared as a field still follows its visibility rules.

- A record link receives the fields available to this user. Return `None` to
  leave the link out.
- Links must be site paths starting with `/`, or HTTP(S) URLs.
- `mount` rejects invalid fixed links, duplicate keys and an invalid timestamp
  declaration. An invalid link returned for one record is left out.
- Translate labels at `resources.products.discreet.<key>` in your locale files.

## Order and page size

A list shows the newest records first, 20 to a page. To change that:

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

The column doesn't need to be a field. Users can still sort and change the page
size themselves. Clicking the heading of a `sortable` column sorts by it, and
Shift+click adds more columns: once for smallest first, twice to reverse, three
times to remove.

Search, filters, scope, sorting and page are all kept in the address, so a list
survives a reload and can be shared. The sort looks like `?sort=status,-price`,
and the API and CSV export accept it too.

## Panels and tabs

Break a long record into headed panels or tabs:

```rust
Resource::new::<Entity, ActiveModel>("products", "Products")
    .field(Field::text("name"))
    .panel("Pricing", [Field::number("price"), Field::number("cost")])
    .tab("Description", [Field::textarea("description")])
    .tab("Media", [Field::file("photo")])
```

Ungrouped fields come first, then panels and
[cards](#cards-and-the-place-of-the-heading), then tabs. Translate their names
under `resources.products.sections.Pricing`.

For more options, use `Panel` and `Tab`:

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

**Keys.** The selected tab is in the URL fragment. A stable key such as `media`
keeps links like `#sm-tab-media` working after you reorder or rename tabs. A key
starts with a lowercase letter and holds lowercase letters, digits, hyphens or
underscores. Translate descriptions under
`resources.products.section_descriptions`, by key, or by label without one.

**Loading.** On a record page, `.lazy()` loads a tab's fields when it first
opens, and `.manual()` waits for a **Load tab** click. Both offer a retry. Forms
load everything up front, so you can save and see errors on any tab. Badges count
from the saved record.

**Visibility.** `.visible_if(|ctx, pid| async move { … })` chooses which users
see the group and its fields. `.visible_when(|record| …)` hides the group on the
record page and edit form when the saved row fails the check. It only hides the
layout: restrict access with field and resource permissions.

### Section navigation

On a long page or form, add an **On this page** menu:

```rust
products::resource().section_nav()
```

It lists the visible panels and tabs, and on a record page the related lists the
user can open. Choosing a tab opens it and jumps there. The URL gets a fragment,
so you can reload or share that spot. Labels use the panel's language.

Panels and tabs need nonblank names. A panel with no visible fields, a card
outside a panel and an untitled sidebar have no entry.

## Fields side by side, and a sidebar

A field takes a whole row unless you give it a width:

```rust
.field(Field::text("first_name").width(Width::Half))
.field(Field::text("last_name").width(Width::Half))
.field(Field::text("title").stacked())                 // label above the field
.sidebar([Field::select("status", &[("draft", "Draft")]), Field::datetime("created_at")])
```

**Widths** are `Full`, `TwoThirds`, `Half` and `Third`:

- neighbours that add up to a row share it, and a field that doesn't fit moves to
  the next one;
- on a narrow screen every field takes a whole row;
- they work in panels and tabs too;
- a narrow field has its label above it, since there's no room beside it;
  `stacked()` does that for a full-width field;
- a row that isn't filled stays partly blank, and `mount` logs a warning naming
  the fields.

**The sidebar** is a narrow column beside the other fields, on the record page
and the form, with labels above. A resource has one, and its fields can't have a
`width`: `mount` refuses both.

To title it, or put it first, use `sidebar_with`:

```rust,ignore
use activeadmin::{Field, Sidebar};

posts::resource()
    .sidebar_with(Sidebar::new()
        .title("Publishing")
        .start()
        .fields([Field::datetime("published_at")]))
```

`start()` puts it on the left in a left-to-right language. On a narrow screen its
fields then come first.

### Labels above every field

```rust,ignore
ActiveAdmin::new("Shop").stacked_fields()     // for the whole panel

Field::text("sku").label_beside()             // except this one
```

`mount` refuses `label_beside` on a narrow field or in the sidebar, where there's
no room.

### Cards, and the place of the heading

A `FieldCard` sets a few fields apart, more lightly than a panel. Its title and
description sit inside the card, and both are optional. Put it among the panels,
or inside a panel, tab or sidebar:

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

The page heading and buttons are at the top. `page_header` moves them below the
panels and cards declared before it, on the record page and the form.

- It goes after at least one panel or card, and before the tabs and sidebar.
- Ungrouped fields stay below it.
- `mount` refuses any other position, and a card with no fields.

Translate the titles of cards and the sidebar under `resources.products.sections`,
and card descriptions under `resources.products.section_descriptions`, as for
panels.

## Resource descriptions and public pages

Say what a list is for, and link each record to its page on your site:

```rust
.description("Products available in the catalog")

products::resource().public_url(|record| {
    let slug = record["slug"].as_str()?;
    Some(format!("/products/{slug}"))
})
```

The description shows on list and record pages. Translate it under
`resources.products.description`.

The record page opens the public page in a new tab. For one fixed destination,
use `.public_path("/catalog")`.

- Use same-site paths starting with `/`, or absolute HTTP(S) URLs.
- Return `None` to leave out the link for a record. An invalid computed link is
  left out too.
- `mount` rejects blank descriptions and invalid fixed links.

## A resource with one record

For things there is only one of, such as your app's settings:

```rust
Resource::singleton::<settings::Entity, settings::ActiveModel>("settings", "Settings")
    .field(Field::text("site_name"))
    .icon("settings")
```

The menu entry opens the form directly, and saving returns to it. The record is
created on the first save. There's no list, delete or export, and a second record
is refused with a 422, for anyone, through the API too.

Fields, hooks, `authorize`, `rows`, `visible_if` and history work as usual.
History is on the record's page, and someone who may read but not change the
record sees it as it is. If `rows` keeps a user from the existing record, they get
a new-record form, which is refused.

`mount` refuses list-only features: `exportable`, scopes, `duplicable`, bulk
editing and the trash.

## Resource colors and shortcuts

```rust,ignore
Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
    .icon("box")
    .color("#16a34a")
    .hotkey("g p")
```

**Color.** A six-digit hex color accents the menu entry and the list, record and
form headings, with or without an icon.

**Shortcut.** Press g, then p to open the list from anywhere in the panel. It is
shown in the menu and the shortcuts dialog to users who can see the menu entry. A
custom menu item can have its own. Shortcuts pause while you type or a dialog is
open, and follow the panel's shortcut and badge settings.

A shortcut is one to three lowercase letters or digits separated by single
spaces. `mount` rejects invalid colors, duplicate shortcuts, ambiguous prefixes,
clashes with built-in shortcuts, and shortcuts on singletons.

## Menu

Group resources under headings and give them icons:

```rust
products::resource().group("Shop").icon("box")
```

`.icon()` works on a resource or a page, and accepts:

| Value | Example |
|---|---|
| A built-in icon | `bell`, `box`, `briefcase`, `building`, `calendar`, `cart`, `chart`, `clock`, `credit-card`, `database`, `file`, `folder`, `gift`, `globe`, `heart`, `home`, `image`, `inbox`, `layers`, `list`, `lock`, `mail`, `message`, `money`, `settings`, `shield`, `star`, `tag`, `truck`, `user`, `users` |
| A [Heroicons 24px Outline](https://github.com/tailwindlabs/heroicons/tree/v2.2.0/optimized/24/outline) SVG | `Icon::heroicon("cube")` |
| Your own picture, starting with `/` | `/static/icons/invoice.svg` |
| Anything else, written as it is | `.icon("📦")` |

Import `activeadmin::Icon` for Heroicons. An unknown one fails at `mount`. Your
own picture is used as a stencil: only its shape shows, in the text color.

The sidebar can collapse to icons. An entry with no icon and no color then shows
its first letter.

### Hide a resource from the menu

For records reached from elsewhere, such as the lines of an order:

```rust
line_items::resource().hide_from_menu()
```

Its pages still open by address, and `belongs_to` choices, `has_many` lists and
search work as before. It keeps nobody out: use
[permissions](permissions.md) for that. It can't also have a `group`.
