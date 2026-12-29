# Lists

The list is the first page of a resource: a table of its records. You get one
for every resource, and this page shows how to change what it displays and what
people can do with its rows.

Looking for something else?

- [Search and filters](search-and-filters.md): find records, scopes and saved views.
- [Views](views.md): grid, Kanban, calendar, tree, timeline, split and map.
- [Import and export](import-export.md): CSV, Excel and JSON export, and CSV import.

## Columns

### Columns each user chooses

Let people hide the columns they don't need and arrange the rest:

```rust
products::resource()
    .field(Field::text("name"))
    .field(Field::text("sku").toggleable())            // can be hidden
    .field(Field::text("notes").hidden_by_default())   // hidden until asked for
    .reorderable_columns()                             // can be moved
```

A **Columns** button appears beside Export. It has:

- a checkbox for each `toggleable` or `hidden_by_default` column;
- arrows and drag and drop to move columns, with `reorderable_columns`;
- **Reset columns**, to return to your layout.

The choice is saved in the browser, per user and per resource. It only changes
what that person sees: the server still sends every column, so search, sorting,
filters, summaries and export include hidden ones. When columns are hidden, the
export box also offers **Only the shown columns**.

There is no **Columns** button on a scope with its
[own columns](search-and-filters.md#columns-per-scope), or on the `has_many`
lists of a record page.

`mount` refuses `toggleable` or `hidden_by_default` on a `hide_on_index` field.
A user who can't read a field never gets its column, whatever they chose.

### Column summaries

Show totals and averages under a number column:

```rust
use activeadmin::{Field, Summary};

Field::number("price")
    .summary(Summary::Sum)
    .summary(Summary::Avg)
    .summary(Summary::Count)
    .summary(Summary::Min)
    .summary(Summary::Max)
```

Each figure is given twice: for the current page and for all matching rows.
"Matching" means the list's search, filters, scope and row rules.

- `Count` counts values that aren't null. The others need a stored number field.
- With no rows, the count is zero and the other figures are blank.
- Field read permissions and the scope's columns apply.
- A column whose visibility depends on the record can't have summaries.
- On a [`countless`](#very-large-tables) list, the all-rows figures still query
  every matching row.

In the list API, add `summaries=1`. Each field and measure has a `page` and an
`all` value.

### Column distributions

See how the rows split by value. `.summarizable()` adds a chart button to the
column header:

```rust
Field::select("status", &[("draft", "Draft"), ("published", "Published")])
    .filterable()
    .summarizable()
```

The chart counts every page, not only the one you see. It follows search,
filters, scopes and row permissions, and in a related list it counts only the
parent's records. It shows the 20 most common values, with choice labels in the
panel's language. Null and empty values are shown as blank.

It works on:

- text fields backed by a text column;
- select and status fields stored as text, enum or integer.

The field must be on the list and be visible the same way on every row.
`.visible_if(...)` can still limit it to some users. A display alias can use
`.summarizable()` if its source meets the same rule.

The API is `GET /admin/api/resources/{name}/summary/{field}`, with the same
query parameters as the list. It returns `values`, pairs of `value` (a string or
null) and `count`, and `more`, which says whether more values matched. For a
related list, add `/summary/{field}` to its list endpoint.

### Row colors

Make the rows that need attention stand out:

```rust
use activeadmin::Tone;

products::resource()
    .row_tone(|record| (record["stock"] == 0).then_some(Tone::Danger))
```

The function gets the record's ID and the list fields the user can see. Return a
`Tone` to color the row or card, or `None` to leave it as it is. The color gets
stronger on hover and keyboard focus. A selected row keeps its checkbox and gets
an outline.

### Column alignment and attributes

Numbers, money and totals are aligned right, except progress bars. To change a
column's alignment, or to hook your own CSS onto it:

```rust
Field::number("price")
    .align(Align::Center)                 // or Align::Left, Align::Right
    .index_class("catalog-price")         // a CSS class
    .index_data("report-key", "price")    // data-column-report-key="price"
```

The class and the data attribute go on the header and on every cell, including
in related lists and inline-editable cells. A data name starts with a letter and
uses lowercase letters, digits and hyphens. Define your classes in the panel's
stylesheet.

### Row density

Fit more rows on screen, or give them more room:

```rust
use activeadmin::{ActiveAdmin, Density};

let active_admin = ActiveAdmin::new("Shop").density(Density::Tight);
```

The choices are `Tight`, `Normal` (the default) and `Relaxed`. The setting
applies to resource tables, `has_many` tables, and dashboard table and list
cards. A card can override it with `Card::density`. Record cards on phones keep
their own spacing.

To read the value from your app's configuration, pass `"tight"`, `"normal"` or
`"relaxed"` as a string. Any other name makes `mount` fail.

## Rows

### Row controls

The buttons for each row sit on the right, and stay in view when the table
scrolls sideways. To change this for the whole panel:

```rust
use activeadmin::{ActiveAdmin, RowControls};

let active_admin = ActiveAdmin::new("Shop")
    .row_controls(RowControls::left().on_hover());
```

| Option | Effect |
|---|---|
| `RowControls::left()`, `RowControls::right()` | Which side the buttons are on. |
| `.floating(false)` | They scroll along with the columns. |
| `.on_hover()` | They hide behind a `⋯` button, shown on hover or keyboard focus. Click it to open them. |

A resource can set its own. A related list uses the settings of the resource it
lists. On touch devices and record cards the buttons are always visible.

To put one of your [actions](actions.md) on each row:

```rust
.row_action("publish")   // "publish" is registered with Resource::action
```

The button runs that action on this record only, in the main list, related lists
and cards. The action's permissions, conditions, inputs and confirmation apply.
Each key must name a record action available on the list, once, or `mount`
fails.

### Open records from a list

By default the ID and the first text column open the record. To choose the
columns yourself:

```rust
products::resource()
    .field(Field::text("name"))
    .field(Field::number("price").link_to_record())
```

Once you use `link_to_record()`, the first text column is no longer linked for
you. The ID still is. The linked value opens its own row's record, including by
middle-click and keyboard, so a linked association shows its label but opens the
row, and a linked file has no link or download of its own.

`mount` rejects `link_to_record()` on a field that isn't in the list, is edited
inline, or uses a custom component.

To open a record by clicking anywhere on its row:

```rust
ActiveAdmin::new("Shop").click_row_to_view(true)
```

This works on table rows, phone cards and related lists. Middle-click and
Ctrl/Cmd-click open a new tab. Links, buttons, inline editors and selecting text
behave as usual.

### Record previews

Give people a quick look at a record without leaving the list:

```rust
products::resource()
    .field(Field::preview())                                    // the button
    .field(Field::text("name").show_on_preview())               // what it shows
    .field(Field::textarea("description").show_on_preview())
```

Hover over the button, press it with the keyboard, or tap it on a phone. Press
Escape or click outside to close. The values are loaded when the preview opens,
following the resource's read rules, row scope and field visibility.

The button appears in tables, related lists, grid cards and phone cards.
`Field::preview()` holds no value: it isn't on the record page, the edit form,
the CSV or the history. It needs a resource with a list and at least one field
marked `show_on_preview`.

To show a field in the preview and nowhere else, add `hide_on_index`,
`hide_on_show` and `hide_on_form` to it. Use `visible_if` to limit who can read
it.

### Expand rows

Show more about a record under its row:

```rust
products::resource().expand_row(&["description"])          // fields

categories::resource()
    .has_many("products", "category_id")
    .expandable_on_index()                                 // a related list
```

Click the arrow to load the details. Field visibility applies, including rules
that depend on the user or the record. A field meant only for this panel should
be hidden from the list, the record page and the form.

The related list is read-only, with its own pages, permissions and row rules.
Follow a record's link to view it, edit it or see its history.

`mount` rejects a field that is unknown or unreadable, the same association
expanded twice, and row expansion on a singleton.

### Group rows

Add a **Group by** menu that puts a header above each value:

```rust
products::resource()
    .group_by(&["status", "category_id"])
    .default_group("status")               // grouped when the list opens
```

The fields must be different and `.sortable()`. The menu offers those the user
can read.

The list is sorted by the group first, then by the columns the user sorted: up to
three sorted columns, the group being one of them. Each header shows the value (a
record's name for `belongs_to`) and the number of its rows that are loaded.
Click it to fold the rows.

- A group spanning two pages has a header, with its own count, on each.
- With infinite scroll, the count covers the rows loaded so far.
- Two values with the same label stay separate groups.
- The choice is kept in the address (`?group=status`). `group=` alone means no
  grouping.
- Search, filters, scopes, permissions and row rules work as before, since only
  the order changes.
- Grouping applies to the main table, not related lists, and can't be used with
  `reorderable`.

### Edit in the list

Change a value without opening the record:

```rust
Field::boolean("active").inline_editable()
Field::select("status", &[("draft", "Draft"), ("published", "Published")]).inline_editable()
```

Click a cell, change the value and press **Enter** to save, or **Esc** to cancel.
A checkbox saves as soon as you click it.

Each save is a `PATCH` of that one field, so permissions, `rows`, validations,
hooks, history and [edit conflicts](forms.md#edit-conflicts) all apply. Errors
appear in the cell.

The field must be in the list and writable. Long text, JSON, rich text,
password, file and many-to-many fields are edited on the form instead: marking
one stops `mount`.

### Select rows

Tick rows to edit them, delete them or run an action on them. Shift+click ticks
everything between your last click and this one. The selection survives paging
and sorting. A new search, filter or scope clears it, and so does leaving the
list.

With a whole page ticked, **Select all 320** selects every matching row on every
page. The rows are fixed at that moment: ones that match later aren't added.

- An action on rows you can't all see asks before it runs, with or without
  `.confirm()`.
- You can act on up to 500 records at once. Narrow a longer list first.

### Go through records

A record opened from a list has buttons for the previous and next one, and shows
its place, such as `3 / 120`. `K` and `J` do the same. They follow the list's
search, filters and order, across pages, even after your change takes the record
out of the filter. A record that wasn't on the last page you saw has no buttons.

### Manual record ordering

Let people arrange rows by dragging them. The order is stored in an integer
column:

```rust
products::resource()
    .field(Field::number("position").default(0))
    .reorderable("position")
```

The list opens in ascending `position`. Clear search, filters and scopes, keep
the default sort, then drag a row's handle onto another row on the same page, or
use the up and down buttons.

A move checks permission on every record it changes, runs the usual save hooks,
is written to history (if you have it) and saves all positions together. If two
positions are equal or missing, the list is first renumbered.

The column must be a writable integer number field, not the ID, with no unique
constraint, so that positions can be swapped. Reordering works with the panel's
built-in save.

## Pages and large tables

### Page size

A list shows 20 rows, and people can switch to 20, 50 or 100. To change that:

```rust
ActiveAdmin::new("Shop")
    .per_page(25)                              // for the whole panel
    .per_page_steps(&[10, 25, 50, 100])        // the choices offered
    .resource(orders::resource().per_page(50)) // for one resource
```

A size is from 1 to 100. A list's own size is offered along with the steps. A
`per_page` in the address that isn't one of the choices is ignored.

### Load more instead of pages

Replace page numbers with a list that grows as you scroll:

```rust
events::resource().infinite_scroll()
```

More rows load at the end of the table, with a **Load more** button as a
fallback. Each batch is `per_page` rows.

The address remembers how far you got, so Back, reload and a shared link show the
same rows. On a standalone list, Back and Forward also restore your scroll
position. Changing the filters, search, sort or page size starts over.

It works with `countless` but not with `reorderable`, since a row's place is only
known within its page. The REST API still returns pages.

### Very large tables

Counting millions of rows is slow. Skip the count:

```rust
events::resource().countless()
```

The list shows **Previous** and **Next**, with no total and no page numbers. It
can't be used with `count_scopes`. Export still counts, to stay within its limit.
Sorting and searching a large table still need the right indexes.

### Cursor pagination

`countless` still has to skip every earlier row, so page 10,000 is slow. With
cursors, each page starts from a row of the previous one instead:

```rust
use activeadmin::Pagination;

events::resource()
    .default_sort_desc("occurred_at")
    .pagination(Pagination::Cursor)
```

The list shows **Previous** and **Next**, and nothing is counted. Rows added or
removed while you page don't make others repeat or go missing. It works with
search, filters, scopes, the trash, related lists, `infinite_scroll`, and sorting
by up to three columns in either direction. `NULL`s sort where your database puts
them.

For fast pages, add an index on the sort column followed by `id`, for example
`(occurred_at, id)`.

The other two modes are `Pagination::Numbered`, the default, and
`Pagination::Countless`, the same as `.countless()`.

#### The address and the cursor

The cursor is in the address, so reload and Back show the same place. It holds
the sort values and ID of the row next to the page, so it still works after that
row is changed or deleted.

It is encrypted with the signing key: whoever holds it can't read it, and it
opens no rows that `rows`, scopes and filters leave out. A cursor that was
altered, or made for another resource, sort or key, is refused with a 422 naming
`cursor`, and the panel shows the first page. A new search, filter or sort also
starts from the first page.

Going back to the start always shows a full first page, even if rows were removed
meanwhile. If nothing is left after a cursor, the panel returns to the first
page.

A Loco app signs with its JWT secret. Any other app must call
[`ActiveAdmin::signing_key`](getting-started.md), or `mount` fails.

#### What can't be paged by cursor

The order must come from columns of the resource's own table. `mount` refuses:

- a `sortable` field that is computed (`sort_by`), ordered by the name it shows
  (`sort_by_display`), a `count` or `sum`, or read `through` another record;
- a sorted column whose type has no dependable order, such as JSON or binary;
- `count_scopes`, `reorderable` and custom sources.

Also:

- A search answered by [`search_ids`](search-and-filters.md#use-a-search-engine)
  is ordered by relevance, which isn't a column. Those results are paged by
  number, without a count, until the user sorts by a column.
- Don't sort by columns holding long text: the cursor travels in the address, and
  one over 16 KB is refused.
- Export and **Select all** still take every matching row.
- A record's previous and next buttons show no position.
- The list for attaching records through a many-to-many keeps numbered pages.

## Loading and screens

### List loading and association queries

You don't need to configure anything to avoid a query per row. Related names are
loaded in batches for the current page:

- `belongs_to` and many-to-many fields pointing to the same resource share the
  fetched rows;
- many-to-many links take one query per join declaration;
- very large sets are split, to stay within the database's parameter limit.

The cache lasts for one page load, so new labels and permissions show on the next
request.

While a list first loads, it shows placeholder rows or cards. During a refresh,
the current results stay on screen.

### Automatic refresh

Keep a list up to date on its own:

```rust
use std::time::Duration;

orders::resource().refresh_every(Duration::from_secs(30))
```

The list and related lists update in place, keeping the page, filters, sort and
selection. Refreshing pauses while the tab is hidden, a dialog is open, or you
are editing in the list. If a request fails, the old rows stay and it tries again
next time. The duration must be from 1 to 2,147,483,647 milliseconds, the range
a browser timer accepts.

To tell people when someone else changes a record, instead of or as well as this,
see [Realtime updates](realtime.md).

### Lists on phones

Below 640px, show a card per record instead of a table:

```rust
use activeadmin::{Breakpoint, Field};

products::resource()
    .field(Field::text("sku").visible_from(Breakpoint::Md))
    .mobile_card(&["name", "price", "status"])
```

`mobile_card` lists the fields on each card, in order. They must be different
fields shown on the list. Tapping a card opens the record. Actions, selecting one
or all, sorting by the card's sortable fields and inline editing all work there.

`visible_from` is separate from cards: it hides a table column on narrower
screens. The breakpoints are `Sm` (640px), `Md` (768px), `Lg` (1024px), `Xl`
(1280px) and `TwoXl` (1536px). A column without one always shows.

Both apply to related lists too, which leave out the field that links back to the
parent. Screen size only changes the layout: permissions, row access, CSV export
and history work the same.

### When a list is empty

An empty list already explains itself. With no records it says "Nothing here
yet." and offers **New** to those who may create. When a search, filter or scope
matches nothing, it says "Nothing matches" and offers to clear them.

To use your own words for the first case:

```rust
products::resource().empty_state("No products yet", "Create the first one to see it here")
```

They aren't shown for filtered results or in the trash. Translate them with
`resources.products.empty_title` and `resources.products.empty_text` in your
locale files (see [Languages](languages.md)); a translation alone is enough to
set them. `mount` refuses a blank title.
