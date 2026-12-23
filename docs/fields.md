# Fields

| Field | See |
|---|---|
| `text`, `textarea`, `number`, [`money`](#money), `boolean`, `select`, [`radio`](#radio-buttons), [`status`](#states), `date`, [`time`](#times), [`tags`](#tags), [`datetime`](#dates-and-times), `email`, `json`, [`code`](#code), [`markdown`](#markdown), [`key_value`](#key-value), `password` | this page |
| `computed` | [Computed fields](#computed-fields) |
| `belongs_to`, `many_to_many` | [Relations](relations.md) |
| `file`, `files`, `rich_text` | [Files and rich text](files-and-rich-text.md) |

A password needs the function that hashes it. The stored value is never sent to
the browser, and leaving the input blank keeps it:

```rust
Field::password("password", |plain| {
    loco_rs::hash::hash_password(plain).map_err(|e| e.to_string())
})
```

### Radio buttons

`Field::radio("size", &[("s", "Small"), ("m", "Medium")])` is a `select` whose
choices are all in sight on forms, which suits a handful of them. Everything
else works as for `select`: lists, filters, the CSV and translated choices. An
optional one also offers "None".

Every `select` and `radio` needs at least one choice, and no value twice or
blank; otherwise `mount` refuses it.

### Choices under headings

To list the choices of a `select` under headings, in a dropdown or as ticks for
a [`multiple`](#several-choices) one:

```rust
Field::select_grouped("city", &[
    ("North", &[("hn", "Hanoi"), ("hp", "Haiphong")]),
    ("South", &[("sg", "Saigon")]),
])
```

A heading is only a heading: it isn't a value, and everything else, searching,
filtering, validating and exporting, goes by the choices. Translate one with
`resources.products.option_groups.city.North`. A long list that's searched
shows the headings too.

### Choices from your code

When the choices are in the database, or depend on who's asking, give a
function returning `(value, label)` pairs instead:

```rust
Field::select_from("warehouse", |choosing| async move {
    warehouses_of(&choosing.ctx.db, &choosing.user_pid).await
})
```

It can be [`multiple`](#several-choices) and `filterable`, and the server
refuses a value it doesn't return. A value a record already holds may stay when
it's no longer offered. It runs on every request that uses the resource, so
keep it quick. Forms ask again as they open; the list and filters show the
choices as of loading the page. Colors, `filterable_many`, a `filter_default`
and `currency_in` need choices declared up front.

With headings, `Field::select_from_grouped` returns `(group, value, label)`.
The choices of a group are put together, groups in the order they first appear,
and those with a blank group come first.

For records of another resource, use `belongs_to` with `choices_where`.

### Choices that follow another field

`select_from`, and `belongs_to` or many-to-many with `choices_where`, can follow
other `select`, `belongs_to` or `boolean` fields of the record:

```rust
Field::belongs_to("city_id", "cities", "name"),
Field::belongs_to("district_id", "districts", "name")
    .depends_on(&["city_id"])
    .choices_where(|choosing| async move {
        let city = choosing.record.and_then(|r| r["city_id"].as_i64());
        Condition::all().add_option(city.map(|id| districts::Column::CityId.eq(id)))
    }),
```

`Choosing::record` then holds those fields as they are on the form. It's `None`
where every choice is wanted: lists, filters and the CSV name values from that
answer. A value left out of it is still saved if it suits its record, but shows
as written and can't be filtered by.

While a field it follows is blank, nothing is offered and the server refuses a
value. Changing one empties the choice on the form, and the server checks it
again even if it wasn't sent. That goes for a choice that's locked on the
record too, or hidden from the user: what it follows can't change to something
it doesn't suit. Links the user can't see are kept as they are. Such a choice can't be edited in bulk, and what
it follows is edited on the form only. What a function is given comes from the
user, so don't offer what they may not see on its say-so.

### Reacting to another field

`.react_on("country")` declares one parent for a `select_from` field. It uses
the same choice lookup and save validation as `.depends_on(&["country"])`.
The form clears the previous selection immediately when the parent changes
and offers the new choices as soon as they arrive.

For a generated text value, supply a Rust function:

```rust
Field::text("slug").derive_from("name", |name| {
    name.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase()
})
```

The form previews the slug while you type. The server computes and validates
it on create and when the source changes on an edit. Unrelated edits keep
the saved slug. The generated field is read-only on the form and the server
uses its own value on save.

Declare the source and generated value as text columns of the same resource,
with a `text` or `textarea` input for the source. A generated field can have
normal text constraints, including uniqueness, but cannot be edited inline
or in bulk. Generated fields cannot depend on one another.

### Several choices

For a JSON column, a `select` can hold several of its choices, as an array of
their values:

```rust
Field::select("days", &[("mon", "Monday"), ("tue", "Tuesday")]).multiple().filterable()
```

It's a checkbox per choice on forms. A filter finds the records that have the
chosen one. It can't be sorted by or edited in the list. For choices typed
freely, use [`tags`](#tags).

### Checkbox groups and lists

```rust
Field::boolean_group("permissions", &[("read", "Read"), ("write", "Write")])
    .optional()
Field::checkbox_list("topics", &[
    CheckboxOption::new("news", "News").description("Weekly updates"),
    CheckboxOption::new("events", "Events").image("https://images.example.com/events.png"),
])
.inline_search()
.optional()
```

Both use JSON columns. A boolean group stores an object with a boolean for
each declared key. A checkbox list stores an array of selected keys. An
optional list can be cleared. A required field needs at least one choice.
The server rejects unknown choices and incorrect value types.

Lists, record pages, exports and history display the selected labels.
Translate labels under `resources.<resource>.options.<field>.<key>`, and
supporting text under `resources.<resource>.option_descriptions.<field>.<key>`.

### Countries

```rust
Field::country("country_code").default("VN")
Field::country("shipping_country").display_code().include_blank(false)
```

The form searches countries and territories by localized name or their two-letter
code. ActiveAdmin stores assigned ISO 3166-1 alpha-2 codes in uppercase in a
text column. Defaults are uppercase codes. Lists and record pages use
localized names unless you call `.display_code()`. CSV and history use names.

Optional countries can be cleared unless you call `.include_blank(false)`.
Required countries have no blank choice. The code list comes from
[Debian iso-codes](https://salsa.debian.org/iso-codes-team/iso-codes) and names
come from [Unicode CLDR](https://cldr.unicode.org/).

### Avatars

```rust
Field::gravatar("email").avatar_size(48)
Field::avatar("avatar_url").avatar_rounded(false)
    .avatar_fallback("https://images.example.com/default.png")
```

Use `.gravatar()` on a text column with email addresses, or `.avatar()` on a
text column with HTTP or HTTPS image URLs. The underlying email or URL stays
readable in CSV and history. Avatars default to 32 pixels and are rounded.
A missing or failed image displays the configured fallback, then a user icon.

A list shows the picture alone, with a Gravatar field's email address as its
tooltip. A record page shows the address beside the picture. With `.copyable()`
the copy button copies the stored email or URL.

On HTTPS and localhost, the browser sends the SHA-256 hash of the normalized
email to Gravatar when rendering a Gravatar field. If the panel uses a strict
content security policy, allow `https://gravatar.com` in its image sources,
along with any custom avatar and fallback hosts.

### External images

```rust
Field::external_image("avatar_url").image_size(64, 64, 8)
```

Store an absolute HTTP or HTTPS URL in a text column. Images appear on lists
and record pages, and forms refresh the preview shortly after typing.
The image defaults to 40 by 40 pixels with square corners. Use
`.image_size(width, height, radius)` to customize it. Include the field in
`.mobile_card(&["avatar_url", ...])` to display it in a card list.

The browser loads images directly. If the panel uses a strict content
security policy, add the image host to its [image sources](customization.md#a-strict-content-security-policy).
CSV and history keep the URL as text.

### Star ratings

```rust
Field::stars("rating").max(5).optional()
```

Use a numeric column for whole-star ratings. The default maximum is five.
Configure `.max(...)` from 1 to 50. On an optional field, **Clear rating**
sets the value to zero. Use `.required()` to require at least one star.

Lists and record pages show the rating as stars. The form's radio buttons
work with arrow keys, and CSV and history show the rating in words.

### Saving empty values as NULL

```rust
Field::text("note").nullable()
Field::textarea("description").null_values(&["", "—", "none"])
```

Use `.nullable()` to explicitly let an optional field clear its stored value.
Blank text and JSON `null` save as SQL `NULL`. ActiveAdmin already handles
blank input on compatible nullable columns. This builder also documents
the behavior in the form and checks at mount that the column accepts `NULL`.

`.null_values(...)` enables the same behavior and reserves additional exact,
case-sensitive strings as ways to clear the value. Reserved strings and
blank values are recognized before any field parser or type validation.
An omitted field in a PATCH keeps its current value.

Use these options on optional, editable fields backed by a nullable column of
the resource itself, such as text, textarea, email, number, select, or status.
The settings apply to new records, full edits, and partial edits.

### Discovering fields

```rust
products::resource()
    .field(Field::text("name").label("Product name"))
    .discover(Discover::all().except(&["internal_notes"]))
```

Discovery runs at mount from the SeaORM entity's column definitions.
Explicit declarations come first and keep their settings. Use
`Discover::all().only(&["name", "price"])` to limit the inferred fields.
Unknown or repeated column names in either list stop mount.

Discovery supports common scalar, date, timestamp, and JSON columns.
It skips identifier and internal timestamp columns, names that resemble
credentials, and unsupported types. A discovered `created_at` is read-only.
Foreign keys use their scalar column type. Declare a `belongs_to` explicitly
to choose the target resource and its label column. The usual resource field
translation keys apply to discovered fields.

### Sorting by computed and related values

```rust
use sea_orm::sea_query::{Alias, Expr, ExprTrait};

Field::computed("double_price", |row| (row["price"].as_i64().unwrap_or(0) * 2).into())
    .sort_by(Expr::col(Alias::new("price")).mul(2));
Field::belongs_to("category_id", "categories", "name").sort_by_display();
```

Use a SeaQuery expression that matches the computed value. The database
applies the requested direction before pagination. You can use either field
as a default order, combine it with other columns, and export the same order.
Equal values are ordered by record ID.

A related sort uses the configured display column for records the reader
may reach. The sort control is available to readers who can see the target
resource and its display field. A missing or unreachable target has an empty
sort value.

### Options for booleans, text, dates, and selects

```rust
Field::boolean("approval")
    .true_value("approved").false_value("pending").nil_as_indeterminate()
Field::text("intro").as_html()
Field::date("arrival")
    .date_format("%d/%m/%Y")
    .first_day_of_week(1)
    .picker_options(DatePickerOptions::default()
        .max_date("today")
        .disabled_dates(&["2026-01-01"]))
Field::select("region", &[("north", "North")]).blank_label("No region")
Field::select_enum::<OrderStage>("stage").display_value()
```

Boolean mappings use two distinct text or integer values in the matching
column. The form still uses a checkbox or toggle. The indicator distinguishes
a missing value from an unchecked one. Dates use the field format on lists,
Show, CSV, and history, with the panel format as their fallback. Calendar
limits apply to server writes as well as to dates chosen from the calendar.
The first weekday starts at zero for Sunday. Relative `today` uses UTC.

HTML text is cleaned before saving and when the panel reads it. CSV and
history show the text. Use the existing `protocol` or `link_to_record` option
for ordinary clickable labels.

Use `include_blank(false)` to disallow clearing a select, or `blank_label`
to name its empty choice. The label can be translated at
`resources.<resource>.blank_choices.<field>`. `display_value` shows stored
keys for an ordinary select or an enum, while its form keeps the labels.
Use `select_enum` with a SeaORM `ActiveEnum` whose variants implement
`serde::Serialize`.

### Arrays

```rust
Field::array("line_items", |order| order["items"].clone())
    .array_columns(&[("sku", "SKU"), ("quantity", "Quantity")])
    .array_page_size(10)
```

A computed array returns JSON objects from a record and is read-only.
Use `Field::array_column("line_items")` for an editable JSON column. The
form accepts a JSON array of objects and previews it as a table.

The list shows the number of entries and Show and Edit display a paged
table. Tables show every object key by default. Use `array_columns` to
choose the displayed columns and their order. For computed arrays, that
also limits which keys the panel returns. Translate a column label with
`resources.<resource>.array_columns.<field>.<column>`.

CSV and history present entries using their column labels. History records
stored array changes alongside other field changes.

### Areas

```rust
Field::area("boundary")
```

Use a JSON column for a GeoJSON Polygon or MultiPolygon. Each position holds
longitude then latitude. Rings must be closed and the geometry may contain up
to 2,000 positions, including closing points. The form can draw a polygon on
the map or accept GeoJSON for multiple polygons and interior rings. Clear the
field to remove an optional boundary.

The list shows counts, the detail page can display the boundary on an
interactive map, and CSV and history show coordinates by polygon and ring.
Maps use [OpenStreetMap raster tiles](https://operations.osmfoundation.org/policies/tiles/)
when opened. For another provider, use
`area_tiles("https://maps.example.test/{z}/{x}/{y}.png", "Attribution")`.
A [strict CSP](customization.md#a-strict-content-security-policy) needs the
tile provider's origin in `img-src`.

### Locations

```rust
Field::location(("latitude", "longitude"))
Field::location("coordinates")
```

Use two floating-point columns with the same nullability, or one text column
holding latitude and longitude separated by a comma. A two-column location
uses the field key `location`. Use `Field::location_columns("pickup",
("pickup_lat", "pickup_lng"))` to choose another key. Coordinates are edited as
a pair, bounded to ±90° latitude and ±180° longitude. A blank pair clears
nullable columns. API clients may submit text or a two-element array.

The list, CSV, and history display latitude and longitude together. On Show,
the map loads when the user opens it. It uses the [OpenStreetMap embed
view](https://wiki.openstreetmap.org/wiki/Export#Embeddable_HTML) by default.
To display a static map, set `static_map` to an HTTPS image URL template
containing `{lat}` and `{lng}`. Apps with a [strict CSP](customization.md#a-strict-content-security-policy)
can allow `https://www.openstreetmap.org` under `frame-src` for interactive
maps, or their static map provider under `img-src`.

### Computed record links

```rust
Field::record_link("owner", "users", |row| row["owner_id"].clone())
    .open_in_new_tab()
```

The function receives the stored row. Return the target id or JSON null.
The target resource supplies the title. An unavailable record leaves the
field blank. Links appear on the list, Show page and edit form.

The field is read-only. CSV uses the title, and history tracks changes to
the underlying stored fields. The link opens in the same tab by default.

### Hidden inputs

`Field::hidden("user_id").default(42)` adds a hidden input to the New and
Edit forms. It accepts text, integers, booleans and UUIDs, according to the
database column. Defaults apply on create. Editing keeps the stored value
unless a new one is submitted.

The value is absent from the list, Show layout and exports. Record history
shows changes to it. The browser can read and submit the value, so use a
[`before_save`](records.md#hooks) hook for values the server must control, such as
the authenticated owner.

### Field headings

Add headings in field order to organize the new and edit forms, the record
detail page, and the list. In a table, a heading labels the following columns
up to the next heading. On mobile, it labels the same fields inside each card.
Use the usual view visibility settings to hide it on a particular screen.

```rust
let resource = resource
    .field(Field::heading("Contact information")
        .heading_html("<strong>Contact information</strong>"))
    .field(Field::email("email"));
```

A heading uses its label as text by default. Use `heading_html` for formatted
content. ActiveAdmin cleans configured and translated HTML before rendering.
For the example, the translation keys are
`resources.<resource>.fields.heading_contact_information` and, with HTML,
`resources.<resource>.heading_html.heading_contact_information`.

Headings have no database value and are omitted from CSV exports and history.
Create and update requests return 422 if they include a heading key.

### Field hints and autofill

```rust
Field::email("billing_email")
    .tooltip("Receipts are sent here.")
    .label_help("Use an address monitored by your billing team.")
    .help_html("<strong>Required</strong> for electronic receipts.")
    .autocomplete("email")
    .autofocus()
```

`.tooltip()` or `.label_tooltip()` adds an information button next to the
label on lists, record pages and forms. It opens by mouse, keyboard or touch.
Use `.label_help()` for text below the label; in a table header it opens from
the information button instead. `.help()` adds plain text below
the input, and `.help_html()` adds formatting cleaned by the rich-text
sanitizer, including for translated help. The locale keys are
`resources.<resource>.tooltips.<field>`, `.label_help.<field>`, and
`.help_html.<field>`, alongside the existing `.help.<field>`.

`.autofocus()` focuses the first marked, visible and enabled input when
a record form or action dialog opens. A closed tab or locked field is skipped.
`.autocomplete()` forwards a standard HTML autocomplete value to a built-in
text-like input such as a text, email, password, date, textarea or plain number
field.

### Copying a field value

```rust
Field::text("reference").copyable()
```

On lists and record pages, the copy button appears when you hover over the
value or focus the control. It stays visible on touch screens. It copies the
displayed text, including any view-specific formatter or translation. Table
truncation leaves the full text available to copy.

Use `.copyable()` on built-in fields that show a single text value, such as
text, email, a number, a date, a select, a status, or a related record's label.
The field needs to be visible on at least one of Index or Show. Empty and
hidden values have no copy button.

### Switches, links and other looks

```rust
Field::boolean("active").toggle()             // a switch
Field::text("phone").protocol(Protocol::Tel)  // a link to call; or Mailto
Field::textarea("notes").rows(10)             // taller; 5 lines unless set
Field::password("password").revealable()      // a button to show what's typed
```

A number can go in steps, counted from `min`, or from 0 without one. The server
refuses anything in between:

```rust
Field::number("quantity").min(0).max(100).step(5)
```

### Colors

The list and the record's page show a choice of a `select` or `radio` as a
colored label. By default the colors only tell the choices apart. To have them
mean something:

```rust
use activeadmin::Tone;

Field::select("status", &[("queued", "Queued"), ("done", "Done"), ("failed", "Failed")])
    .color("done", Tone::Success)
    .color("failed", Tone::Danger)
```

The tones are `Neutral`, `Info`, `Success`, `Warning` and `Danger`. Once one
choice has a color, those without are gray. Add `readonly` to a status only
your code sets. Coloring a value that isn't a choice stops the app at boot.

### States

A column that holds how something is going, such as a job's, shown with a mark
for it: a spinner while it runs, a tick when it's done, a cross when it
failed.

```rust
Field::status("job_state")
    .neutral(&["queued"])
    .loading(&["running"])
    .success(&["done"])
    .failed(&["error", "timeout"])
    .filterable()
```

Name the values of each state. They are all the field takes: anything else is
a 422 naming the field. Each is shown as its name made readable (`timeout` as
"Timeout", `in_progress` as "In progress"), or as the label in
`resources.{resource}.options.{key}.{value}` of the translations. The mark and
its color show in the list and on the record's page; the form has a list to
pick from, and the history reads the value as its name.

The column is text. It's searched and filtered like a `select`, with
`filterable`, and the CSV has the same words as the page. A status can't be
`unique`, edited in a cell of the list, or a field of a repeater's item. `mount`
refuses one with no values, a blank value, a value in two states, or states on
a field that isn't a `status`.

The panel only shows the state; something else has to move it along. Add
`readonly` to a status only your code sets.

### One column, seen two ways

A column can be a `select` on the forms and a [`status`](#states) in the list,
by giving each its own field. The second shows a column of the table under a
key of its own:

```rust
Field::select("status", OPTIONS).hide_on_index(),
Field::status("status_badge").for_column("status").hide_on_form()
```

The field with `for_column` only shows: it is never on a form or written to,
it can't have a default, `unique` or be edited in the list, and what is sent
for it is dropped, so the field of the column is the only one that saves. Its
own label, kind and options decide how it looks. Sorting, searching, filtering
and the CSV use the column it reads, and `sortable`, `searchable` and
`filterable` go on it as on any field.

Whoever may not see the column (`visible_if`) doesn't see it through this
field either. `mount` refuses a column the table doesn't have, one that is
itself read by another `for_column`, and the kinds with no column to read
(`computed`, `belongs_to`, `many_to_many`, files, passwords and the like). The
history names the column's own field, so it is listed only if that one is on
the record's page.

### A color to pick

```rust
Field::color_picker("brand_color")
```

The form has a box to pick a color from and its hex to read or type, and the
list and the page show a swatch beside the hex. The column is text. Whatever is
typed (`#3B82F6`, `3b82f6`, `#38f`) is kept as `#3b82f6`; anything that isn't a
hex color is a 422 naming the field. Blank is `NULL` where the column allows it
and refused where it doesn't. It can't be `filterable` or `unique`.

It is `color_picker`, not `color`, because [`.color(value, tone)`](#colors)
already colors a choice of a `select`.

### Code

Configuration or a script, typed into an editor with colors, line numbers and
indentation:

```rust
use activeadmin::Language;

Field::code("config").language(Language::Yaml).rows(12)
```

It's stored as text, exactly as typed, and is left out of the table; `rows`
sets its height, 8 lines unless set. `Json` and `Yaml` text that doesn't parse
is refused with a 422 naming the field. `Plain` (the default), `Html`, `Css`,
`JavaScript`, `Sql`, `Markdown` and `Rust` are only colored. It can have
`min_len`, `max_len`, `pattern` and `filterable`, which finds text it contains.

The editor loads only on a form that has one, and the colors for a language
only when it's used. To store JSON as JSON rather than text, use `json`.

### Markdown

Text written in Markdown, typed with a preview tab beside it and shown as
formatted text on the record's page:

```rust
Field::markdown("notes").rows(12)
```

It's stored as the Markdown typed, and is left out of the table. The list,
CSV and history show that text. The browser turns it into HTML and cleans the
HTML, so a script, an event handler or a `javascript:` link in it does nothing;
links open in a tab of their own. A picture is shown only if it's from the
panel's own address, such as `/admin/api/files/...`; any other is left out, so
that reading a text never makes the reader's browser call another site. Length rules, `filterable` (contains) and
`rows` work as for a textarea. Tables, task lists and strikethrough are
GitHub-style; attaching files isn't offered, use [`rich_text`](files-and-rich-text.md)
for pictures.

The editor and the Markdown renderer load only where a form or a record's page
has such a field.

### Key-value

Settings as rows of a key and a value, in a JSON column:

```rust
Field::key_value("meta")
Field::key_value("specs").fixed_keys(&["color", "size"])
```

The value is a JSON object whose values are all text, such as
`{"color": "red"}`. The user adds, renames and removes rows; two rows with one
key, or a value with no key, is refused with a 422 naming the field. With
`fixed_keys` the rows are those keys, in that order, and the user only fills in
values: any other key sent to the API is refused. It's left out of the table,
shown as a list of pairs on a record's page, and as `key: value; key: value` in
the CSV and history. To store any other JSON, use `json`.

The columns are headed "Key" and "Value"; `key_label("Property")` and
`value_label("Setting")` change them for one field, and
`resources.products.key_labels.meta` and `value_labels.meta` translate them.
With `fixed_keys`, `row_hint("color", "A name like red")` shows a hint in that
row's empty value; translate it with `resources.products.row_hints.specs.color`.
`add_label("Add property")` and `remove_label("Delete %{key}")` word the two
buttons, with `add_labels` and `remove_labels` to translate them.

### Progress

A number shown as a bar, in the list and on the record's page:

```rust
Field::progress("completion").suffix("%")   // 0 to 100
Field::number("raised").full_at(50_000)     // full at 50,000
Field::number("raised").steps(&[(5000, "Start"), (20000, "Seed"), (50000, "Goal")])
Field::progress("health").bar_color(Tone::Success)
```

It is a `number` in every other way: stored, typed, filtered and exported as
one. The form adds a slider beside the number box; it moves by the field's
`step` if it has one, else by a hundredth of the bar.

- `progress` is 0 to 100. `full_at` sets where the bar is full, and is also
  the most the value can be (a larger one is refused with a 422).
- `steps` marks places along the bar. The bar shows a tick for each and, beside
  the figure, the last mark the value has reached. Unless `full_at` says
  otherwise, the bar is full at the last step.
- `suffix` goes after the figure; `bar_color` takes the same `Tone`s as a
  select's colors.
- Translate with `resources.products.suffixes.completion` and
  `resources.products.steps.raised.20000` (the step's number).

`mount` refuses a bar on anything but a number, a `full_at` of 0 or less, a
step without a label, two steps at one number, and a step beyond the full mark.

### Slider

A number picked on a slider, with its figure beside it:

```rust
Field::slider("discount", 0, 100).step(5)
```

It is a `number` in every other way: stored, typed, filtered and exported as
one, and the list shows the figure. The server holds the value to the same
`min`, `max` and `step` as the slider, counting steps from `min`, so a request
that skips the form can't save 52 where the steps are 5. A later `.min()`,
`.max()` or `.step()` moves the slider too. Without `step` the slider moves
freely.

For a range, with two handles:

```rust
Field::slider_range("price", 0, 1000).step(10)
```

A range is saved as `[lowest, highest]` in a JSON column, for example `[100, 500]`
(the form may send the numbers as text, and they are saved as numbers). The
list and the record's page show `100 – 500`, and an export writes the same.
Each end is held to `min`, `max` and `step`, and the lowest can't be above the
highest; one that is, a list of other than two numbers, or anything else is
refused with a 422. Leaving it empty saves nothing unless the field is
`required`. The form has a slider and a box for each end, and moving one past
the other pushes it along.

A range can't be sorted, filtered or searched. `mount` refuses a slider whose
`min` isn't below its `max`, a `step` of 0 or wider than the slider, a range
on a column that isn't JSON, and a range that is `sortable`, `filterable` or
`unique`.

### Repeater

A list of items, each a small group of fields, kept as a JSON array of objects
in one JSON column:

```rust
Field::repeater("links", [
    Field::text("label").required(),
    Field::text("url").max_len(200),
    Field::select("kind", &[("page", "Page"), ("file", "File")]),
])
.min(1)
.max(10)
```

In the form, items are added, removed and put in order by dragging or with the
arrows. On the record's page they are a table, a column for each item field; in
a CSV, `label: Docs, url: /docs; label: Blog`. It is hidden from the list.

- `validate(|items| ...)` on the repeater itself gets the whole list, once each
  item has passed its own fields' rules.
- `min` and `max` count items. A list with none is refused if the field is
  `required`, which is inferred from the column as for any field; use
  `.optional()` to allow none on a `NOT NULL` column (it stores `[]`).
- An item's fields can be `text`, `textarea`, `email`, `number`, `money`,
  `boolean`, `select` (also `.multiple()`), `select_from`, `belongs_to`,
  `date`, `time`, `datetime`, `tags`, `code`, `markdown`, `rich_text`, `file`,
  `files`, `repeater` and `blocks`, with the rules they have anywhere else (`required`,
  `max_len`, `pattern`, `accept`, `choices_where`, `validate`...). What an item
  sends that none of its fields names is dropped.
- An item's field can be [`readonly`](#read-only-fields-of-an-item). A
  `datetime` is, until you add `.editable()`.
- Items fold away with their arrow. `item_title("label")` heads each with the
  value of that field, instead of its number; an item with a message is never
  folded.
- A message is shown under the field of its item. Over the API it is keyed
  `links.2.url`: the field, the item's position (from 0) and its field, and so
  on inward, as `links.2.tags.0.url`.
- An item field's label, help, placeholder and choices are translated under the
  list's name: `resources.products.fields.links.label`,
  `resources.products.help.links.label`, and so on.

#### Read-only fields of an item

```rust
Field::repeater("notes", [
    Field::text("by").readonly(),
    Field::datetime("at"),       // read-only without `.editable()`
    Field::text("text"),
])
```

What a user sends for such a field is never stored. Items have no id, so it only
says which stored item this is: the one with the same read-only values, in the
same position if there is one, else in any other. Items can so be edited, put in
another order and removed, each keeping its values. Each stored item counts
once.

- A **new item** has the field's `default`, or nothing. So does a copy of an
  item, and every item of a new record, a copy of a record included.
- Over the API, a read-only value that is **left out** comes from the stored item
  in the same position, unless another item sent has that one's values. Send the
  values back when you also move or remove items.
- A value that **no stored item had** is ignored in the position of a stored item,
  which keeps its own. In an item added to a stored record it is refused, with a
  422 under `notes.2.by`.
- In lists inside lists, items are looked for in the stored item their own item
  stands for, and then in the others.
- Taking back an edit, or going back to a version, doesn't bring back the
  read-only values of an item that has been removed since: that is refused too, or
  the item gets the value of the stored item now in its position.

Your own code can write these values, in a hook for example.

#### Files, records and lists inside items

```rust
Field::repeater("shots", [
    Field::file("photo").accept(&["image/*"]),
    Field::money("price").currency_in("currency"),
    Field::select("currency", &[("VND", "VND"), ("USD", "USD")]),
    Field::belongs_to("owner_id", "users", "name"),
    Field::repeater("tags", [Field::text("word")]),
])
```

A field of an item is reached by the keys that lead to it, joined by dots:
`shots.photo`, `shots.tags.word`. That is its upload address
(`/uploads/shots.photo`, and `/uploads/shots.photo/direct` with
[direct uploads](files-and-rich-text.md)), where its choices come from
(`/options/shots.owner_id`), where its files are downloaded from
(`/{id}/files/shots.photo?path=...`), and its key under `fields` in your
locales.

- **Lists inside lists**, `repeater` or `blocks`, go three deep, the outermost
  included.
- **Files** follow the rules of a file field of the record: `accept`,
  `max_size`, `authorize_files` (put it on the item's field), `direct_upload`,
  thumbnails, and the sweep of unused uploads. A file goes once no record holds
  it, so putting items in another order keeps them all, and removing an item
  removes its files. A save refused for a file says so under the list.
- **Records and choices** are checked on the server: `rows`, the trash,
  `choices_where` and `select_from` apply as on the record. What an item
  already held may stay, whichever position it moves to. A record pointed at
  only from inside a list isn't counted when it is deleted; the item then shows
  its id.
- **Formatted text** is cleaned as on the record, pictures included.
- A list holding files can't be bulk edited, prefilled, kept in
  [versions](records.md#versions) or taken back from the history. One holding
  formatted text can't be bulk edited or taken back either.
- A copy made with "duplicate" leaves direct uploads behind.

`mount` refuses a repeater on a column that isn't JSON, one without fields or
more than three deep, item keys that are repeated, blank or hold `.` or `/`,
an item field of another kind, an `item_title` that names no item field, and on
an item field: `unique`, computed, `visible_if`, `editable_if`, `hide_on_show`
and `hide_on_form` (put them on the repeater), `depends_on`, `can_create`,
`readonly_on_edit`, `readonly_when`, and `readonly` on money, records, choices
from the app, files, formatted text or a list.

For a list of plain values use `tags`; for any other JSON, `json`.

### Blocks

A list of blocks of several types, each with fields of its own, such as the
parts of a page. It is kept in one JSON column as an array of
`{"type": "heading", "data": {"text": "Hello"}}`:

```rust
Field::blocks("content")
    .block("heading", [Field::text("text").required()])
    .block("image", [Field::file("src").accept(&["image/*"])])
```

In the form, **Add block** opens a menu of the types; the **+** between two
blocks adds one there. Blocks are copied, folded, removed, and put in order by
dragging or with the arrows. The record's page shows them one after another,
each under the name of its type; a CSV reads
`Heading (text: Hello); Image (src: ...)`. It is hidden from the list.

A list of fields is a block as it is. `Block::new` also gives it a label (else
its name in words), an icon, as resources take, and a field to head it with:

```rust
use activeadmin::Block;

Field::blocks("content")
    .block(
        "quote",
        Block::new([Field::textarea("text"), Field::text("by")])
            .label("Pull quote")
            .icon("message")
            .item_title("by"),
    )
    .min(1)
    .max(20)
```

A copy of a block, like a copy of a record, leaves behind files uploaded
straight to storage (`direct_upload`).

A block's fields are those an item of a [repeater](#repeater) takes, a
`repeater` or further `blocks` included, and everything said there about files,
records, choices and formatted text holds. `min`, `max` and `validate` are
about the whole list.

- A field is reached by the block and its key: `content.image.src` is its
  upload address, where it is downloaded from, and its key under `fields` in
  your locales. The label of a type of block is under `blocks`:
  `resources.pages.blocks.content.image`.
- A message is keyed by the list, the block's position and the field, as
  `content.2.src`. Over the API, a block of an unknown type is refused with a
  422 under `content`.
- **A type you stop declaring** does not lose what is stored. Its blocks are
  sent as `{"type": "video", "unavailable": true, "ref": "..."}`, without their
  data: nothing says any longer who may read it. The form shows them as
  unavailable, where they can be moved or removed. Sending that object back
  keeps the stored block as it was; a copy of the record leaves it out, and it
  can't be added again. Declare the type again to get it back. Its files are
  not deleted when it is removed.
- A field you stop declaring inside a block is no longer sent either, and the
  next save drops it.

`mount` refuses `blocks` without a block, a block without fields, names that are
repeated, blank or hold `.` or `/`, a column that isn't JSON, and in a block
whatever it refuses in an item of a repeater.

### Tags

Short labels typed one after another, for a JSON column that holds an array of
strings:

```rust
Field::tags("keywords").suggestions(&["rust", "loco"]).filterable()
```

Enter or `,` adds what's typed, so a tag can't hold a comma. A record holds at
most 100. Suggestions are offered while typing; `only_suggestions()` refuses
anything else. A filter finds records with that whole tag, and `searchable`
looks inside the tags. Tags can't be sorted by.

Use [`many_to_many`](relations.md) instead when tags are records of their own,
to rename or delete in one place.

### Money

An amount for an integer column that holds the currency's smallest unit: 1250
is 12.50 US dollars, or 1250 Vietnamese dong. No amount is ever a float.

```rust
Field::money("price_cents").currency("USD")

// or a currency per record
Field::money("total").currency_in("currency"),
Field::select("currency", &[("VND", "Dong"), ("USD", "US dollar")])
```

On forms people type `12.50`, with a `.` for decimals; lists, a record's page
and the history write it as the user's language writes money, and the CSV as
`12.50 USD`. The API, `min`, `max` and `validate` work in the smallest unit.

With `currency_in`, amounts in different currencies can't be compared, so the
field can't be `filterable` or edited in bulk. Sorting goes by the number
stored.

### Dates and times

`Field::datetime("created_at")` shows a timestamp. To have it typed, such as
when something starts, make it `editable`:

```rust
Field::datetime("starts_at").editable()
```

Everything is stored in UTC, also in a column without a time zone, and shown
and typed in the browser's time zone (or the one the app names, see
[Formats and the home page](customization.md#formats-and-the-home-page)), named beside the input. The API takes
`2026-01-31T17:00:00Z` or an offset such as `+07:00`; without one it's UTC. The
CSV writes UTC unless the app names a zone or format.

To say how long ago instead of when, in the language of the panel:

```rust
Field::datetime("created_at").relative()   // "3 days ago", "yesterday", "in 2 hours"
```

The list and the page show it that way, with the exact time in the tooltip (the
page also writes it out). Forms, the history, filters and the CSV keep the exact
time. Only a `datetime` can be `relative`; `mount` refuses it elsewhere.

### A checkbox kept as a time

For a column such as `published_at` that holds the time something was switched
on, or nothing:

```rust
Field::boolean_timestamp("published_at").label("Published")
```

The form shows a checkbox. Ticking it writes the time, unticking it writes
`NULL`, and saving a record that is still ticked keeps the time it had. The
list and the page say Yes or No, with the time in the tooltip of a Yes, and the
filter offers Yes and No. The column must be a nullable timestamp; `mount`
refuses a `NOT NULL` one, as unticked would have nothing to write.

Over the API, send `true` or `false`; sending back the time as it was read
means "leave it". Nobody chooses the time. It can't be edited in bulk, since
each record keeps its own, and it can't be searched.

### Times

`Field::time("opens_at")` is a time of day, for a `time` column: opening hours
or when a shift starts. It has no date and no time zone, so everyone sees the
same time. The list and the record's page write it the way the user's language
does; the CSV and the history keep `18:30:00`.

Modifiers: `label`, `required`, `optional`, `readonly`, `sortable`,
`searchable`, `filterable`, `hide_on_index`, `hide_on_show`, `hide_on_form`,
`help`, `placeholder`, `default`:

```rust
Field::text("sku").placeholder("ABC-123").help("Printed on the box")
Field::boolean("active").default(true)
```

A field hidden from the form is never written by the panel, apart from its
default on new records. Translate hints under `resources.products.help.sku` and
`resources.products.placeholders.sku`.

Labels come from column names (`category_id` reads "Category"). Fields on
`NOT NULL` columns are required unless marked `optional`; checkboxes never are.
See [CONVENTIONS.md](../CONVENTIONS.md).

## Defaults for every field of a kind

Say it once on the panel instead of on each field:

```rust
ActiveAdmin::new("App").field_defaults(|kind, field| match kind {
    Kind::Datetime => field.sortable(),
    Kind::BelongsTo => field.searchable(),
    _ => field,
})
```

The closure runs once per field, at `mount`, after the field was declared, and
returns the field to use. A field that should keep only what is written on it
says `.no_defaults()`. Defaults are checked like any declaration, so `mount`
refuses one that doesn't suit a field it reaches (for example `searchable` on a
password): match on the kind. Authorization, `rows` and history apply as
before.

## Rules across fields

`validate`, on the resource, sees the whole record as it would be after saving:
what's stored, with what's being written over it.

```rust
bookings::resource().validate(|booking, errors| {
    if booking["ends_on"].as_str() < booking["starts_on"].as_str() {
        errors.add("ends_on", "Must be after the start");
    }
})
```

Each message shows under its field, and the message may be a key from your
locale files. It runs once every field has passed its own rules, however the
record is saved: form, list, bulk edit or API.

A rule that has to look something up goes in [`before_save`](records.md#hooks),
which can refuse a field too:

```rust
.before_save(|mut booking| async move {
    if overlaps(&booking.ctx, &booking.values).await? {
        booking.refuse("starts_on", "Already booked");
    }
    Ok(booking)
})
```

`validate` doesn't see what `before_save` changes afterwards. Neither stops two
people saving at the same moment, so keep a constraint in the database for what
must never happen.

## Depending on the record

Lock or leave out a field by what the record holds:

```rust
Field::text("sku").readonly_on_edit()   // set once, when created
Field::number("price").readonly_when(|order| order["status"] == "paid")
Field::datetime("published_at").visible_when(|post| post["status"] == "published")
Field::text("stripe_id").hide_if_blank()
```

The closures get the record as it's stored, with every column, declared or not.
They run for every row of a list, so keep them quick. A new record isn't asked:
its form has every field. The form doesn't react while being filled in; save to
see the difference.

**Locking** is enforced by the server. The form shows the value greyed out, its
cell in the list can't be edited, and a different value is refused with the
field's name, so a bulk edit lists the records it couldn't change. It's judged
before the save, so one save may change the price and mark the order paid. Your
hooks and custom actions can still write the column. To lock by who is signed
in, use [`editable_if`](permissions.md#fields-per-user).

**Hiding is not a permission.** `visible_when` leaves the field off the record's
page, its edit form and its cell in the list; `hide_if_blank` off the record's
page. The value is still sent, searched, sorted and exported, but a record it points
to isn't named, and its export cell is left empty. To keep it from
people, use [`visible_if`](permissions.md#fields-per-user).

## Your own wording and clean-up

`parse` tidies what's sent for a field. `format` words what's shown.

```rust
use activeadmin::View;

Field::email("email").parse(|v| v.as_str().map(|s| s.trim().to_lowercase().into()))
Field::number("price").format(|price, _record| format!("{price} ₫"))
Field::date("due").format_on(View::Export, |due, _| due.as_str().unwrap_or_default().replace('-', "/"))
```

**`parse`** runs before validations and `unique`, however the record is saved:
form, list, bulk edit or API. Return `None` to take the value as it came. A form
sends back what's stored, so `parse` sees its own results again and must leave
them as they are: trimming and changing case do, converting units doesn't.

**`format`** applies to lists, a record's page and the CSV, or with `format_on`
to one of them. It gets the value and the whole record as stored, and isn't
called for a blank value. Forms keep the value itself. Record titles, search
results and history show the value too, and the function isn't told the user's
language. Passwords, files, rich text, relations and fields with their own
component can't be formatted.

## Validations

The common rules are ready-made:

```rust
Field::text("sku").unique().min_len(3).max_len(20).pattern(r"^[A-Z0-9-]+$")
Field::text("slug").unique_within("shop_id")
Field::number("quantity").min(0).max(999)
```

| Rule | For | Refuses |
|---|---|---|
| `min_len`, `max_len` | text, email, password | too few or too many characters |
| `pattern` | text, email, password | text the regular expression doesn't match; anchor it with `^` and `$` to match the whole value |
| `min`, `max` | numbers | numbers outside the range (the ends are allowed) |
| `unique` | text, numbers, select, date, `belongs_to` | a value another record already has |
| `unique_within(column)` | the same | the same, counting only records that share `column` |

Errors show under the input, in the user's language. Blank values are left to
`required`. A rule that makes no sense, such as a broken pattern, stops the app
at boot.

`unique` counts every record, including ones the user can't see. It checks just
before saving, so keep a unique index in the database too: that's what stops two
people saving the same value at once. The index's refusal shows under the field
as well.

For anything else, write the rule yourself:

```rust
Field::number("price").validate(|price| {
    if price.as_i64() > Some(0) {
        Ok(())
    } else {
        Err("Price must be above zero".into())
    }
})
```

To translate a message, return a key from your locale files, such as
`errors.price_too_low`.

## Computed fields

A value made from the record rather than stored in it:

```rust
Field::computed("total", |record| {
    let price = record["price"].as_i64().unwrap_or(0);
    (price * record["stock"].as_i64().unwrap_or(0)).into()
})
```

It's read-only, and can't be sorted, searched or filtered.
