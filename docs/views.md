# Views

Show the same records as something other than a table: cards, a board, a
calendar, a tree and more. You declare each view on the resource.
[Lists](lists.md) covers the table itself.

## Grid view

Show records as cards beside the table:

```rust
use activeadmin::GridCard;

products::resource()
    .grid(|row| GridCard {
        title: row["name"].as_str().unwrap_or_default().to_owned(),
        body: row["description"].as_str().map(str::to_owned),
        cover: row["cover_url"].as_str().map(str::to_owned),
        badge: row["status"].as_str().map(str::to_owned),
    })
    .default_grid()     // open the grid first
```

The function gets the record's ID and visible list values, so declare the fields
it uses as list fields. Covers are HTTP or HTTPS image URLs.

People can switch between **Table** and **Grid** and keep their search, filters,
page and selection. A layout other than the default is kept in the address.

## Kanban board

![Orders as a Kanban board, one column per stage](./images/kanban.webp)

Move records between columns, such as stages of an order. You need a select or
status field with at least two fixed choices on the list. The choices give the
columns, their order and labels:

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

Drag a card to another column, or use its **Move to…** menu. The move is saved as
a normal edit, so permissions, row rules, validation, locks, hooks and history all
apply.

- The board uses the list's search, filters, sort and page. Column counts are for
  that page.
- Blank, unknown and conditionally hidden values are under **Unassigned**.
- A user who can't see the grouping field gets the usual list views.
- Cards follow the list's sort order.
- The board is on the main list only, and the table stays available.

## Calendar view

![Orders on a month calendar, colored by stage](./images/calendar.webp)

See records by month and week. The calendar is read-only and needs a resource
backed by the database:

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

Use two datetime columns for timed events, or two date columns for all-day ones.
Both fields must be on the list. If records only have a start, pass `None` as the
end.

The end is exclusive: an all-day event from June 3 through June 5 stores June 6.
An end that is missing, or not after the start, shows a single entry at the start.
Datetimes display in UTC, including ones stored without an offset.

- It keeps the list's search, filters and scopes, and loads the shown dates
  regardless of table pagination.
- It shows up to 500 events in start order and says when there are more.
- An event links to its record, using the resource's title field and `row_tone`
  color. Without a visible title it shows the ID.
- Field rules can hide the view for a user, or leave out single events.

## Tree view

For records that nest, such as categories, give the resource a `belongs_to` field
pointing at itself and name it:

```rust
categories::resource()
    .field(Field::text("name"))
    .field(Field::belongs_to("parent_id", "categories", "name"))
    .field(Field::number("position").default(0))
    .tree("parent_id")
    .tree_order("position")
```

The list gets a **Tree** view beside the table. Add `.default_view_type("tree")`
to open on it. Records are named by the resource's `title`. The top level loads
first, and children load when you open a record, 100 at a time, with **Show
more**.

The tree is stored as the parent column alone (an adjacency list), so it needs no
extra columns and stays correct when your code changes parents. On a large table,
index the parent column.

### Ordering

`tree_order` names a writable number field on an integer column, which orders the
records under one parent. Without it the tree follows the list's default sort, and
only the parent can change. A move writes as few positions as possible: none if
there is a gap, else those up to the next gap. Records with equal or missing
positions are renumbered.

`tree` can't be combined with `reorderable`, `save_with`, a singleton or a custom
source.

### Moving records

Drag a record by its handle onto another to put it under it or, with
`tree_order`, between two. Its `⋯` menu has **Move to…**, **Move up** and **Move
down**, all usable with the keyboard. Arrow keys walk, open and close the tree,
and Enter opens a record.

A move needs `Update` on the record and every record whose position changes, and a
parent field you may write. It runs the usual hooks, goes into history and saves
parent and position together. Nothing, the edit form and API included, can put a
record under itself or its descendants.

### What people see

`rows`, tenants, scopes, the trash and
[left out records](search-and-filters.md#leave-records-out) apply.

- A record whose parent you can't see shows at the top level, without naming the
  parent. Reordering it there keeps that parent.
- Hidden records keep their positions, so visible ones can tie.
- While searched, filtered or sorted by a column, the Tree view shows matches as a
  flat table and says so, since a match can be anywhere.
- A scope narrows the tree itself. A record whose parent is outside it shows at
  the top.

A `belongs_to` pointing at a tree lists records indented in tree order, and a
record's parent field leaves out itself and everything under it. Past 500 records,
the dropdown is an ordinary searchable one.

## Timeline

See what happened when, grouped by day:

```rust
events::resource().timeline("occurred_at")
```

The field must be a stored date or datetime shown on the list. Timed records group
by the panel's time zone, newest first. Date-only values stay on their day, and
records with no date are under **No date**. Scrolling loads the next page under
the same headings, or press **Load more**.

Search, filters, scopes and row permissions work as in the table. Follow a
record's link to edit it or see its history. Only people who may see the date
field get the **Timeline** button.

`mount` rejects non-date fields, fields with per-record visibility or custom
ordering, singletons, custom repositories, and a custom view with the same key.

## Split view

Keep a short list beside the selected record:

```rust
tickets::resource()
    .view_type("split")
    .default_view_type("split") // optional
```

Press **Split view** on the list. Click a record, or focus one and press **Up** or
**Down** to move between loaded rows. Editing uses the usual form, with its
permissions, validation and history. Saving returns to the detail and refreshes the
list without leaving the page. Switching records or layouts with unsaved edits
asks first. On narrow screens the record shows below the list.

`mount` rejects a split view on a singleton, or a default layout you didn't
enable. A custom renderer already registered as `split` keeps its behavior.

## Map view

Put the current page of records on a map above the list:

```rust
places::resource()
    .field(Field::location(("latitude", "longitude")))
    .map(("latitude", "longitude"))
    .default_map()
```

`map` also takes a location field key, such as `.map("location")`. A column pair
must be declared through a location field or two number fields. Use
`.title("name")` with a readable text field to name the markers.

Click a marker to open the record. Search, filters, paging and selection are the
list's, and only complete, valid coordinates you can see get markers. The map uses
OpenStreetMap tiles.

## Custom view types

Draw the records your own way. Register a key and label on the panel, then enable
the key on each resource that offers it:

```rust
ActiveAdmin::new("Admin")
    .script(include_str!("admin.js"))
    .view_type("timeline", "Timeline")
    .resource(products::resource().view_type("timeline"))
```

Your `admin.js` registers the renderer. This one links to each record on the page:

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

`render` gets a copy of the current page's filtered, sorted rows. The panel
provides search, filters and pagination around your view. `info` holds `page`,
`total`, `total_pages`, `more`, `resource`, `locale` and `href(id)`. Return a
cleanup function to release listeners before the page or view changes.

- `.default_view_type("timeline")` opens the list in that view.
- Translate the switcher label with `view_types.timeline` in your locale files.
- If the renderer is missing or fails, the table shows with a message.
- `mount` checks registration keys, the script, and each resource's enabled and
  default layouts.
