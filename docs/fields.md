# Fields

A field shows one column in the list, on the record page and in the forms. Pick
the constructor for the kind of value, then chain what it should do:

```rust
Field::text("name").required().searchable().sortable()
```

To start from the columns of a table instead of writing each one, see
[Discovering fields](#discovering-fields).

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

## Common options

Most fields take these: `label`, `required`, `optional`, `readonly`, `sortable`,
`searchable`, `filterable`, `hide_on_index`, `hide_on_show`, `hide_on_form`,
`help`, `placeholder` and `default`.

```rust
Field::text("sku").placeholder("ABC-123").help("Printed on the box")
Field::boolean("active").default(true)
```

- **Labels** come from column names: `category_id` reads "Category".
- **Required:** fields on `NOT NULL` columns are required unless marked
  `optional`. Checkboxes never are. See [CONVENTIONS.md](../CONVENTIONS.md).
- **Hidden from the form:** the panel never writes the field, apart from its
  default on new records.
- **Translations:** hints go under `resources.products.help.sku` and
  `resources.products.placeholders.sku`.

## Choices

### Radio buttons

Show every choice at once, which suits a handful of them:

```rust
Field::radio("size", &[("s", "Small"), ("m", "Medium")])
```

It is a `select` in every other way: lists, filters, CSV and translated choices.
An optional one also offers "None".

Every `select` and `radio` needs at least one choice, with no value twice or
blank, or `mount` refuses it.

### Choices under headings

Group the choices of a `select`, in a dropdown or as ticks for a
[`multiple`](#several-choices) one:

```rust
Field::select_grouped("city", &[
    ("North", &[("hn", "Hanoi"), ("hp", "Haiphong")]),
    ("South", &[("sg", "Saigon")]),
])
```

A heading isn't a value: searching, filtering, validating and export go by the
choices. A long, searched list shows the headings too. Translate one with
`resources.products.option_groups.city.North`.

### Choices from your code

When the choices are in the database, or depend on who's asking, give a function
that returns `(value, label)` pairs:

```rust
Field::select_from("warehouse", |choosing| async move {
    warehouses_of(&choosing.ctx.db, &choosing.user_pid).await
})
```

- It can be [`multiple`](#several-choices) and `filterable`.
- The server refuses a value it doesn't return. A value a record already holds
  may stay after it's no longer offered.
- It runs on every request that uses the resource, so keep it quick.
- Forms ask again as they open. The list and filters show the choices as of page
  load.
- Colors, `filterable_many`, a `filter_default` and `currency_in` need choices
  declared up front.

For headings, `Field::select_from_grouped` returns `(group, value, label)`.
Choices of a group are kept together, groups in the order they first appear, and
those with a blank group come first.

For records of another resource, use `belongs_to` with `choices_where`.

### Choices that follow another field

Pick a city, then only offer its districts:

```rust
Field::belongs_to("city_id", "cities", "name"),
Field::belongs_to("district_id", "districts", "name")
    .depends_on(&["city_id"])
    .choices_where(|choosing| async move {
        let city = choosing.record.and_then(|r| r["city_id"].as_i64());
        Condition::all().add_option(city.map(|id| districts::Column::CityId.eq(id)))
    }),
```

`select_from`, and `belongs_to` or many-to-many with `choices_where`, can follow
other `select`, `belongs_to` or `boolean` fields.

`Choosing::record` holds those fields as they are on the form. It's `None` where
every choice is wanted: lists, filters and the CSV name values from that answer.
A value left out of it is still saved if it suits its record, but shows as
written and can't be filtered by.

- While a followed field is blank, nothing is offered and the server refuses a
  value.
- Changing it empties the choice on the form, and the server checks the choice
  again even if it wasn't sent.
- The same goes for a locked or hidden choice: what it follows can't change to
  something it doesn't suit. Links the user can't see are kept.
- Such a choice can't be edited in bulk, and what it follows is edited on the
  form only.
- Your function receives values from the user, so don't offer what they may not
  see on the strength of them.

### Several choices

Let a `select` hold several values, stored as an array in a JSON column:

```rust
Field::select("days", &[("mon", "Monday"), ("tue", "Tuesday")]).multiple().filterable()
```

Forms show a checkbox per choice. A filter finds records that have the chosen
one. It can't be sorted by or edited in the list. For values typed freely, use
[`tags`](#tags).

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

Both use JSON columns:

| Field | What is stored |
|---|---|
| `boolean_group` | An object with a boolean for each declared key. |
| `checkbox_list` | An array of the selected keys. |

An optional list can be cleared, and a required one needs at least one choice.
The server rejects unknown choices and wrong value types.

Lists, record pages, exports and history show the labels. Translate them under
`resources.<resource>.options.<field>.<key>`, and descriptions under
`resources.<resource>.option_descriptions.<field>.<key>`.

### Countries

```rust
Field::country("country_code").default("VN")
Field::country("shipping_country").display_code().include_blank(false)
```

The form searches countries and territories by localized name or two-letter code.
The text column stores the uppercase ISO 3166-1 alpha-2 code, so give defaults in
uppercase.

- Lists and record pages show localized names unless you call `.display_code()`.
  CSV and history use names.
- An optional country can be cleared unless you call `.include_blank(false)`. A
  required one has no blank choice.
- Codes come from
  [Debian iso-codes](https://salsa.debian.org/iso-codes-team/iso-codes) and names
  from [Unicode CLDR](https://cldr.unicode.org/).

### States

Show how something is going, such as a job, with a spinner while it runs, a tick
when it's done and a cross when it fails:

```rust
Field::status("job_state")
    .neutral(&["queued"])
    .loading(&["running"])
    .success(&["done"])
    .failed(&["error", "timeout"])
    .filterable()
```

Name the values of each state. The field takes no others: anything else is a 422
naming the field.

- A value shows as its name made readable (`timeout` as "Timeout", `in_progress`
  as "In progress"), or as the translation at
  `resources.{resource}.options.{key}.{value}`.
- The mark and color show in the list and on the record page. The form has a
  dropdown, and history reads the value's name.
- The column is text. It is searched and filtered like a `select`, and the CSV
  has the same words as the page.
- A status can't be `unique`, edited in the list, or a field of a repeater's item.
- `mount` refuses one with no values, a blank value, a value in two states, or
  states on a field that isn't a `status`.

The panel only shows the state. Something else must move it along; add `readonly`
to a status only your code sets.

### Tags

Short labels typed one after another, stored as an array of strings in a JSON
column:

```rust
Field::tags("keywords").suggestions(&["rust", "loco"]).filterable()
```

- Enter or `,` adds what you typed, so a tag can't hold a comma.
- A record holds at most 100 tags.
- Suggestions appear while you type. `only_suggestions()` refuses anything else.
- A filter finds records with that whole tag, and `searchable` looks inside tags.
- Tags can't be sorted by.

If tags are records of their own, to rename or delete in one place, use
[`many_to_many`](relations.md) instead.

## Numbers, money and time

### Money

Store amounts as integers in the currency's smallest unit: 1250 is 12.50 US
dollars, or 1250 Vietnamese dong. No amount is ever a float.

```rust
Field::money("price_cents").currency("USD")

// or a currency per record
Field::money("total").currency_in("currency"),
Field::select("currency", &[("VND", "Dong"), ("USD", "US dollar")])
```

On forms people type `12.50`, with a `.` for decimals. Lists, record pages and
history format it as money in the user's language, and the CSV writes
`12.50 USD`. The API, `min`, `max` and `validate` use the smallest unit.

With `currency_in`, different currencies can't be compared, so the field can't be
`filterable` or bulk edited. Sorting goes by the stored number.

### Progress

A number shown as a bar in the list and on the record page:

```rust
Field::progress("completion").suffix("%")   // 0 to 100
Field::number("raised").full_at(50_000)     // full at 50,000
Field::number("raised").steps(&[(5000, "Start"), (20000, "Seed"), (50000, "Goal")])
Field::progress("health").bar_color(Tone::Success)
```

It is a `number` otherwise: stored, typed, filtered and exported as one. The form
adds a slider beside the number box, moving by the field's `step`, or else by a
hundredth of the bar.

| Option | Effect |
|---|---|
| `progress` | A bar from 0 to 100. |
| `full_at` | Where the bar is full. Also the largest value allowed: more is a 422. |
| `steps` | Ticks along the bar, with the last step reached beside the figure. Without `full_at`, the last step is full. |
| `suffix` | Text after the figure. |
| `bar_color` | The same `Tone`s as a select's colors. |

Translate with `resources.products.suffixes.completion` and
`resources.products.steps.raised.20000` (the step's number).

`mount` refuses a bar on anything but a number, a `full_at` of 0 or less, a step
without a label, two steps at one number, and a step beyond the full mark.

### Slider

Pick a number on a slider, with its figure beside it:

```rust
Field::slider("discount", 0, 100).step(5)
```

It is a `number` otherwise, and the list shows the figure. The server holds the
value to the slider's `min`, `max` and `step`, counting steps from `min`, so a
direct request can't save 52 where the steps are 5. A later `.min()`, `.max()`
or `.step()` moves the slider too. Without `step` it moves freely.

For a range with two handles:

```rust
Field::slider_range("price", 0, 1000).step(10)
```

- A range is saved as `[lowest, highest]` in a JSON column, such as
  `[100, 500]`. Numbers sent as text are saved as numbers.
- The list, record page and export show `100 – 500`.
- Each end is held to `min`, `max` and `step`. A lowest above the highest, a list
  of other than two numbers, or anything else is a 422.
- Leaving it empty saves nothing, unless the field is `required`.
- The form has a slider and a box for each end; moving one past the other pushes
  it along.
- A range can't be sorted, filtered or searched.

`mount` refuses a slider whose `min` isn't below its `max`, a `step` of 0 or
wider than the slider, a range on a column that isn't JSON, and a range that is
`sortable`, `filterable` or `unique`.

### Star ratings

```rust
Field::stars("rating").max(5).optional()
```

Whole stars in a numeric column, five by default, with `.max(...)` from 1 to 50.
On an optional field **Clear rating** sets zero. Use `.required()` to require at
least one star.

Lists and record pages show stars. The form's radio buttons work with arrow keys,
and CSV and history write the rating in words.

### Dates and times

`Field::datetime("created_at")` shows a timestamp. To let people type one, such as
when something starts, make it `editable`:

```rust
Field::datetime("starts_at").editable()
```

Everything is stored in UTC, also in a column without a time zone. It is shown
and typed in the browser's time zone, or the one your app names (see
[Formats and the home page](customization.md#formats-and-the-home-page)), shown
beside the input.

The API takes `2026-01-31T17:00:00Z` or an offset such as `+07:00`; with neither,
it's UTC. The CSV writes UTC unless your app names a zone or format.

To say how long ago, in the panel's language:

```rust
Field::datetime("created_at").relative()   // "3 days ago", "yesterday", "in 2 hours"
```

The list and record page show that, with the exact time in the tooltip (the page
also writes it out). Forms, history, filters and CSV keep the exact time. Only a
`datetime` can be `relative`; `mount` refuses anything else.

### A checkbox kept as a time

For a column like `published_at`, which holds when something was switched on, or
nothing:

```rust
Field::boolean_timestamp("published_at").label("Published")
```

The form shows a checkbox. Ticking it writes the time, unticking writes `NULL`,
and saving a ticked record keeps its time. The list and page say Yes or No, with
the time in a Yes tooltip, and the filter offers Yes and No.

- The column must be a nullable timestamp: unticked needs something to write, so
  `mount` refuses `NOT NULL`.
- Over the API, send `true` or `false`. Sending back the time you read means
  "leave it". Nobody chooses the time.
- It can't be bulk edited, since each record keeps its own, or searched.

### Times

A time of day in a `time` column, such as opening hours:

```rust
Field::time("opens_at")
```

It has no date and no time zone, so everyone sees the same time. The list and
record page write it the way the user's language does. CSV and history keep
`18:30:00`.

## Text and structured values

### Code

Configuration or a script, in an editor with colors, line numbers and
indentation:

```rust
use activeadmin::Language;

Field::code("config").language(Language::Yaml).rows(12)
```

It's stored as text, exactly as typed, and left out of the table. `rows` sets the
height, 8 lines by default.

- `Json` and `Yaml` that doesn't parse is a 422 naming the field.
- `Plain` (the default), `Html`, `Css`, `JavaScript`, `Sql`, `Markdown` and
  `Rust` are only colored.
- It takes `min_len`, `max_len`, `pattern` and `filterable`, which finds text it
  contains.

The editor and each language's colors load only when used. To store JSON as JSON
rather than text, use `json`.

### Markdown

Write Markdown with a preview tab, and show it formatted on the record page:

```rust
Field::markdown("notes").rows(12)
```

It's stored as typed and left out of the table. The list, CSV and history show
the Markdown text. Length rules, `filterable` (contains) and `rows` work as for a
textarea.

The browser turns it into HTML and cleans it:

- scripts, event handlers and `javascript:` links do nothing;
- links open in a new tab;
- pictures show only from the panel's own address, such as
  `/admin/api/files/...`, so reading never calls another site.

Tables, task lists and strikethrough are GitHub-style. You can't attach files;
use [`rich_text`](files-and-rich-text.md) for pictures. The editor and renderer
load only where needed.

### Key-value

Settings as rows of a key and a value, in a JSON column:

```rust
Field::key_value("meta")
Field::key_value("specs").fixed_keys(&["color", "size"])
```

The value is a JSON object with text values, such as `{"color": "red"}`. Users
add, rename and remove rows. Two rows with one key, or a value with no key, is a
422 naming the field.

With `fixed_keys`, the rows are those keys in that order and users only fill in
values. The API refuses any other key.

The field is left out of the table, shown as pairs on the record page, and as
`key: value; key: value` in CSV and history. For any other JSON, use `json`.

To change the wording:

| Call | Changes | Translate with |
|---|---|---|
| `key_label("Property")`, `value_label("Setting")` | The "Key" and "Value" headings. | `resources.products.key_labels.meta`, `value_labels.meta` |
| `row_hint("color", "A name like red")` | The hint in a fixed row's empty value. | `resources.products.row_hints.specs.color` |
| `add_label("Add property")`, `remove_label("Delete %{key}")` | The two buttons. | `add_labels`, `remove_labels` |

### Arrays

Show a list of objects as a table:

```rust
Field::array("line_items", |order| order["items"].clone())
    .array_columns(&[("sku", "SKU"), ("quantity", "Quantity")])
    .array_page_size(10)
```

A computed array, as above, builds objects from the record and is read-only. For
an editable JSON column, use `Field::array_column("line_items")`: the form takes a
JSON array of objects and previews it as a table.

The list shows the number of entries, and Show and Edit a paged table with every
key. `array_columns` picks the columns and their order; for a computed array it
also limits which keys are sent. Translate column labels with
`resources.<resource>.array_columns.<field>.<column>`.

CSV and history use the column labels. History records changes to stored arrays.

### Repeater

A list of items, each a small group of fields, stored as an array of objects in
one JSON column:

```rust
Field::repeater("links", [
    Field::text("label").required(),
    Field::text("url").max_len(200),
    Field::select("kind", &[("page", "Page"), ("file", "File")]),
])
.min(1)
.max(10)
```

On the form, add, remove and reorder items by dragging or with arrows. The record
page shows a table, a column per item field. The CSV reads
`label: Docs, url: /docs; label: Blog`. It is hidden from the list.

**Rules**

- `validate(|items| ...)` on the repeater gets the whole list, after each item
  passes its own rules.
- `min` and `max` count items. An empty list is refused if the field is
  `required`, inferred from the column as usual. Use `.optional()` to allow none
  on a `NOT NULL` column, which stores `[]`.
- A message shows under its item's field. In the API it is keyed `links.2.url`:
  field, item position from 0, item field, and so on inward, as
  `links.2.tags.0.url`.

**Item fields**

- They can be `text`, `textarea`, `email`, `number`, `money`, `boolean`,
  `select` (also `.multiple()`), `select_from`, `belongs_to`, `date`, `time`,
  `datetime`, `tags`, `code`, `markdown`, `rich_text`, `file`, `files`,
  `repeater` and `blocks`, with their usual rules (`required`, `max_len`,
  `pattern`, `accept`, `choices_where`, `validate`...).
- Anything sent that no field names is dropped.
- A field can be [`readonly`](#read-only-fields-of-an-item). A `datetime` is,
  until you add `.editable()`.
- Items fold with their arrow. `item_title("label")` heads each with that field's
  value instead of its number. An item with a message is never folded.
- Translate labels, help, placeholders and choices under the list's name:
  `resources.products.fields.links.label`,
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
same position if there is one, else any other. So items can be edited, reordered
and removed, each keeping its values. Each stored item counts once.

- A **new item** gets the field's `default`, or nothing. So do a copy of an item
  and every item of a new record, record copies included.
- In the API, a read-only value **left out** comes from the stored item in the
  same position, unless another sent item has that one's values. Send values back
  when you also move or remove items.
- A value **no stored item had** is ignored at the position of a stored item,
  which keeps its own. On an item added to a stored record it is a 422 under
  `notes.2.by`.
- In nested lists, items are looked for in the stored item their parent stands
  for, then in the others.
- Undoing an edit or restoring a version doesn't bring back read-only values of
  an item removed since: it is refused, or the item gets the value of the stored
  item now in its position.

Your own code, such as a hook, can write these values.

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

An item field is addressed by the keys leading to it, joined by dots:
`shots.photo`, `shots.tags.word`. That gives:

| What | Address |
|---|---|
| Upload | `/uploads/shots.photo`, and `/uploads/shots.photo/direct` with [direct uploads](files-and-rich-text.md) |
| Choices | `/options/shots.owner_id` |
| Download | `/{id}/files/shots.photo?path=...` |
| Translations | The key under `fields` in your locale files. |

- **Nesting:** `repeater` and `blocks` go three deep, the outermost included.
- **Files** follow the usual file rules: `accept`, `max_size`, `authorize_files`
  (put it on the item's field), `direct_upload`, thumbnails and the sweep of
  unused uploads. A file goes once no record holds it, so reordering keeps all and
  removing an item removes its files. A save refused for a file says so under the
  list.
- **Records and choices** are checked on the server: `rows`, the trash,
  `choices_where` and `select_from` apply. What an item already held may stay,
  wherever it moves. A record pointed at only from inside a list isn't counted
  when deleted; the item then shows its id.
- **Formatted text** is cleaned as usual, pictures included.
- A list holding files can't be bulk edited, prefilled, kept in
  [versions](records.md#versions) or restored from history. One holding formatted
  text can't be bulk edited or restored either.
- "Duplicate" leaves direct uploads behind.

`mount` refuses:

- a repeater on a column that isn't JSON, without fields, or more than three deep;
- item keys that repeat, are blank or hold `.` or `/`;
- an item field of another kind, or an `item_title` that names no item field;
- on an item field: `unique`, computed, `visible_if`, `editable_if`,
  `hide_on_show` and `hide_on_form` (put these on the repeater), `depends_on`,
  `can_create`, `readonly_on_edit`, `readonly_when`, and `readonly` on money,
  records, choices from the app, files, formatted text or a list.

For a list of plain values use `tags`; for any other JSON, `json`.

### Blocks

A list of blocks of several types, each with its own fields, such as the parts of
a page. It is stored in one JSON column as an array of
`{"type": "heading", "data": {"text": "Hello"}}`:

```rust
Field::blocks("content")
    .block("heading", [Field::text("text").required()])
    .block("image", [Field::file("src").accept(&["image/*"])])
```

On the form, **Add block** opens a menu of types, and the **+** between two blocks
adds one there. Blocks can be copied, folded, removed and reordered by dragging or
with arrows. The record page shows them in turn under their type names. The CSV
reads `Heading (text: Hello); Image (src: ...)`. It is hidden from the list.

A list of fields is already a block. `Block::new` adds a label (else the name in
words), an icon, as resources take, and a field to title it:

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

A block takes the same fields as a [repeater](#repeater) item, further
`repeater`s and `blocks` included, and the same rules for files, records, choices
and formatted text. `min`, `max` and `validate` are about the whole list. A copy
of a block leaves behind files uploaded straight to storage (`direct_upload`).

- A field is addressed by block and key: `content.image.src` is its upload
  address, download address and key under `fields` in your locales. Block type
  labels are under `blocks`: `resources.pages.blocks.content.image`.
- A message is keyed by list, block position and field, as `content.2.src`. In
  the API, an unknown block type is a 422 under `content`.

**If you stop declaring a block type**, what is stored isn't lost. Its blocks are
sent as `{"type": "video", "unavailable": true, "ref": "..."}` without their data,
since nothing now says who may read it. The form shows them as unavailable, where
they can be moved or removed. Sending that object back keeps the stored block. A
copy of the record leaves it out, and it can't be added again. Declare the type to
get it back. Its files aren't deleted when it is removed.

A field you stop declaring inside a block is no longer sent, and the next save
drops it.

`mount` refuses `blocks` without a block, a block without fields, names that
repeat, are blank or hold `.` or `/`, a column that isn't JSON, and in a block
anything it refuses in a repeater item.

## Images, places and links

### Avatars

```rust
Field::gravatar("email").avatar_size(48)
Field::avatar("avatar_url").avatar_rounded(false)
    .avatar_fallback("https://images.example.com/default.png")
```

Use `gravatar` on a text column of email addresses, or `avatar` on one of HTTP or
HTTPS image URLs. Avatars are 32 pixels and rounded by default. A missing or
failed image shows the fallback, then a user icon.

A list shows the picture alone, with a Gravatar's email as its tooltip. A record
page shows the address beside it. CSV and history keep the email or URL, and so
does `.copyable()`.

On HTTPS and localhost, the browser sends the SHA-256 hash of the normalized
email to Gravatar. With a strict content security policy, allow
`https://gravatar.com` as an image source, along with your avatar and fallback
hosts.

### External images

```rust
Field::external_image("avatar_url").image_size(64, 64, 8)
```

The text column holds an absolute HTTP or HTTPS URL. Images show on lists and
record pages, and forms refresh the preview shortly after you type. The default
is 40 by 40 pixels with square corners; change it with
`.image_size(width, height, radius)`. To show it in card lists, include it in
`.mobile_card(&["avatar_url", ...])`.

The browser loads images directly. With a strict content security policy, add the
image host to its [image sources](customization.md#a-strict-content-security-policy).
CSV and history keep the URL.

### Areas

Draw a boundary on a map:

```rust
Field::area("boundary")
```

A JSON column holds a GeoJSON Polygon or MultiPolygon. Positions are longitude
then latitude, rings must be closed, and there can be up to 2,000 positions,
closing points included. The form can draw one polygon on the map, or accept
GeoJSON for several polygons and interior rings. Clear the field to remove an
optional boundary.

The list shows counts, the record page can show the boundary on an interactive
map, and CSV and history give coordinates by polygon and ring.

Maps use
[OpenStreetMap raster tiles](https://operations.osmfoundation.org/policies/tiles/)
when opened. For another provider, use
`area_tiles("https://maps.example.test/{z}/{x}/{y}.png", "Attribution")`. A
[strict CSP](customization.md#a-strict-content-security-policy) needs the tile
origin in `img-src`.

### Locations

```rust
Field::location(("latitude", "longitude"))
Field::location("coordinates")
```

Use two floating-point columns of the same nullability, or one text column holding
`latitude,longitude`. A two-column location has the field key `location`; choose
another with
`Field::location_columns("pickup", ("pickup_lat", "pickup_lng"))`.

Coordinates are edited as a pair, within ±90° latitude and ±180° longitude. A
blank pair clears nullable columns. API clients can send text or a two-element
array.

The list, CSV and history show both together. The record page loads the map when
you open it, using the
[OpenStreetMap embed view](https://wiki.openstreetmap.org/wiki/Export#Embeddable_HTML).
For a static map, set `static_map` to an HTTPS image URL template with `{lat}` and
`{lng}`. With a [strict CSP](customization.md#a-strict-content-security-policy),
allow `https://www.openstreetmap.org` in `frame-src`, or your static map provider
in `img-src`.

### Computed record links

Link to a record you work out from this one:

```rust
Field::record_link("owner", "users", |row| row["owner_id"].clone())
    .open_in_new_tab()
```

The function gets the stored row and returns the target id, or JSON null. The
target resource supplies the title, and an unavailable record leaves the field
blank. Links appear on the list, record page and edit form, opening in the same
tab unless you say otherwise. The field is read-only. CSV uses the title, and
history tracks the underlying stored fields.

## How a field looks and behaves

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

**Booleans.** Map true and false to two distinct text or integer values of the
column. The form is still a checkbox or toggle.
`nil_as_indeterminate` tells a missing value from an unchecked one.

**HTML text.** Cleaned before saving and when read. CSV and history show the text.
For ordinary clickable labels, use `protocol` or `link_to_record`.

**Dates.** The field's format is used on lists, record pages, CSV and history,
else the panel's. Calendar limits apply to server writes too. The first weekday
counts from 0 for Sunday. `today` is in UTC.

**Selects.** `include_blank(false)` disallows clearing. `blank_label` names the
empty choice, translatable at `resources.<resource>.blank_choices.<field>`.
`display_value` shows stored keys for a select or enum, while the form keeps
labels. `select_enum` takes a SeaORM `ActiveEnum` whose variants implement
`serde::Serialize`.

### Switches, links and other looks

```rust
Field::boolean("active").toggle()             // a switch
Field::text("phone").protocol(Protocol::Tel)  // a link to call; or Mailto
Field::textarea("notes").rows(10)             // taller; 5 lines unless set
Field::password("password").revealable()      // a button to show what's typed
```

A number can go in steps, counted from `min`, or from 0 without one. The server
refuses values in between:

```rust
Field::number("quantity").min(0).max(100).step(5)
```

### Colors

Choices of a `select` or `radio` show as colored labels in the list and on the
record page. By default the colors only tell choices apart. To give them meaning:

```rust
use activeadmin::Tone;

Field::select("status", &[("queued", "Queued"), ("done", "Done"), ("failed", "Failed")])
    .color("done", Tone::Success)
    .color("failed", Tone::Danger)
```

The tones are `Neutral`, `Info`, `Success`, `Warning` and `Danger`. Once one
choice has a color, the others are gray. Add `readonly` to a status only your
code sets. Coloring a value that isn't a choice stops the app at boot.

### A color to pick

```rust
Field::color_picker("brand_color")
```

The form has a color picker and a hex input, and the list and record page show a
swatch beside the hex, in a text column.

- `#3B82F6`, `3b82f6` and `#38f` are all stored as `#3b82f6`. Anything else is a
  422 naming the field.
- Blank is `NULL` if the column allows it, and refused if not.
- It can't be `filterable` or `unique`.

It is called `color_picker` because [`.color(value, tone)`](#colors) already
colors a `select` choice.

### One column, seen two ways

Edit a column as a `select` on forms and show it as a [`status`](#states) in the
list, using two fields:

```rust
Field::select("status", OPTIONS).hide_on_index(),
Field::status("status_badge").for_column("status").hide_on_form()
```

The `for_column` field only shows a column under its own key:

- it is never on a form or written to, and only the column's own field saves;
- it can't have a default, `unique` or be edited in the list;
- its label, kind and options decide how it looks;
- `sortable`, `searchable` and `filterable` go on it as usual, using the column;
- anyone who may not see the column (`visible_if`) doesn't see it here either.

History uses the column's own field, so it is listed only if that field is on the
record page.

`mount` refuses a column the table doesn't have, one itself read by another
`for_column`, and kinds with no column to read (`computed`, `belongs_to`,
`many_to_many`, files, passwords and the like).

### Field headings

Add headings between fields to organize forms, the record page and the list:

```rust
let resource = resource
    .field(Field::heading("Contact information")
        .heading_html("<strong>Contact information</strong>"))
    .field(Field::email("email"));
```

In a table, a heading labels the columns up to the next heading; on a phone, the
same fields inside each card. Use the usual visibility settings to hide it on a
screen.

A heading shows its label, or formatted `heading_html`, which is cleaned before
display. The translation keys here are
`resources.<resource>.fields.heading_contact_information` and
`resources.<resource>.heading_html.heading_contact_information`.

Headings have no database value: CSV and history omit them, and a create or
update that sends one is a 422.

### Field hints and autofill

```rust
Field::email("billing_email")
    .tooltip("Receipts are sent here.")
    .label_help("Use an address monitored by your billing team.")
    .help_html("<strong>Required</strong> for electronic receipts.")
    .autocomplete("email")
    .autofocus()
```

| Call | Where it shows |
|---|---|
| `.tooltip()` or `.label_tooltip()` | An information button by the label on lists, record pages and forms. Opens by mouse, keyboard or touch. |
| `.label_help()` | Text below the label. In a table header, behind the information button. |
| `.help()` | Plain text below the input. |
| `.help_html()` | Formatted text below the input, cleaned, translations included. |

Translate with `resources.<resource>.tooltips.<field>`, `.label_help.<field>`,
`.help_html.<field>` and `.help.<field>`.

`.autofocus()` focuses the first marked, visible and enabled input when a form or
action dialog opens; a closed tab or locked field is skipped. `.autocomplete()`
passes an HTML autocomplete value to built-in text-like inputs: text, email,
password, date, textarea and plain number.

### Reacting to another field

`.react_on("country")` gives a `select_from` field one parent. It uses the same
lookup and validation as `.depends_on(&["country"])`, clears the selection as
soon as the parent changes, and offers the new choices when they arrive.

To generate a value from another, such as a slug:

```rust
Field::text("slug").derive_from("name", |name| {
    name.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase()
})
```

The form previews it as you type. The server computes and validates it on create,
and on edit when the source changes; other edits keep the saved value. The field
is read-only, and the server always uses its own value.

Both fields must be text columns of the same resource, with a `text` or
`textarea` source. A generated field can have text rules, uniqueness included,
but can't be edited inline or in bulk, or depend on another generated field.

### Hidden inputs

```rust
Field::hidden("user_id").default(42)
```

It adds a hidden input to the New and Edit forms, for text, integer, boolean or
UUID columns. The default applies on create, and editing keeps the stored value
unless a new one is sent.

It isn't in the list, record page or exports, though history shows changes. The
browser can read and submit it, so set values the server must control, such as
the signed-in owner, in a [`before_save`](records.md#hooks) hook.

### Copying a field value

```rust
Field::text("reference").copyable()
```

On lists and record pages a copy button appears on hover or focus, and is always
visible on touch screens. It copies the text as displayed, formatting and
translation included, even when the table cuts it off.

Use it on built-in fields that show one text value, such as text, email, number,
date, select, status or a related record's label. The field must be visible on the
list or record page. Empty and hidden values have no button.

### Saving empty values as NULL

```rust
Field::text("note").nullable()
Field::textarea("description").null_values(&["", "—", "none"])
```

`.nullable()` makes an optional field clear its stored value: blank text and JSON
`null` save as SQL `NULL`. Blank input on a compatible nullable column already
does this; the call also documents it in the form and checks at `mount` that the
column accepts `NULL`.

`.null_values(...)` adds exact, case-sensitive strings that also clear the value.
They are recognized before any parsing or type check. A field left out of a
`PATCH` keeps its value.

Use both on optional, editable fields backed by a nullable column of the resource
itself, such as text, textarea, email, number, select or status. They apply on
create, full edits and partial edits.

## Columns, sorting and discovery

### Discovering fields

Let the panel read the columns from your entity:

```rust
products::resource()
    .field(Field::text("name").label("Product name"))
    .discover(Discover::all().except(&["internal_notes"]))
```

Discovery runs at `mount`. Fields you declare come first and keep their settings.
To limit what is inferred, use `Discover::all().only(&["name", "price"])`. Unknown
or repeated names stop `mount`.

- It covers common scalar, date, timestamp and JSON columns.
- It skips id and internal timestamp columns, names that look like credentials,
  and unsupported types.
- A discovered `created_at` is read-only.
- A foreign key is shown as its raw value. Declare `belongs_to` to choose the
  target resource and label.
- The usual translation keys apply.

### Sorting by computed and related values

```rust
use sea_orm::sea_query::{Alias, Expr, ExprTrait};

Field::computed("double_price", |row| (row["price"].as_i64().unwrap_or(0) * 2).into())
    .sort_by(Expr::col(Alias::new("price")).mul(2));
Field::belongs_to("category_id", "categories", "name").sort_by_display();
```

Give a SeaQuery expression that matches the computed value. The database sorts
before paginating, so it works as a default order, with other columns, and in
exports. Equal values are ordered by record ID.

A related sort uses the target's display column, for records the reader may
reach. Readers who can see the target resource and that field get the sort
control. A missing or unreachable target sorts as empty.

## Defaults for every field of a kind

Set something once for every field of a kind:

```rust
ActiveAdmin::new("App").field_defaults(|kind, field| match kind {
    Kind::Datetime => field.sortable(),
    Kind::BelongsTo => field.searchable(),
    _ => field,
})
```

The function runs once per field at `mount`, after the field is declared, and
returns the field to use. A field marked `.no_defaults()` keeps only what you wrote
on it.

Defaults are checked like any declaration. `mount` refuses one that doesn't suit
a field it reaches, such as `searchable` on a password, so match on the kind.
Authorization, `rows` and history work as before.

## Rules across fields

Check one field against another with `validate` on the resource:

```rust
bookings::resource().validate(|booking, errors| {
    if booking["ends_on"].as_str() < booking["starts_on"].as_str() {
        errors.add("ends_on", "Must be after the start");
    }
})
```

It sees the record as it would be after saving: what's stored, with what's being
written over it. It runs after every field passes its own rules, however you save:
form, list, bulk edit or API. Messages show under their field and may be locale
keys.

A rule that needs a lookup goes in [`before_save`](records.md#hooks), which can
refuse a field too:

```rust
.before_save(|mut booking| async move {
    if overlaps(&booking.ctx, &booking.values).await? {
        booking.refuse("starts_on", "Already booked");
    }
    Ok(booking)
})
```

`validate` doesn't see changes `before_save` makes afterwards. Neither stops two
people saving at once, so keep a database constraint for what must never happen.

## Depending on the record

Lock or hide a field based on the record's values:

```rust
Field::text("sku").readonly_on_edit()   // set once, when created
Field::number("price").readonly_when(|order| order["status"] == "paid")
Field::datetime("published_at").visible_when(|post| post["status"] == "published")
Field::text("stripe_id").hide_if_blank()
```

The functions get the stored record with every column, declared or not. They run
for every row of a list, so keep them quick. They aren't asked about a new
record, whose form has every field. The form doesn't react while you fill it in;
save to see the difference.

**Locking** is enforced by the server. The form greys the value out, the list cell
can't be edited, and a different value is refused with the field's name, so a bulk
edit lists what it couldn't change. It is judged before the save, so one save may
change the price and mark the order paid. Hooks and custom actions can still write
the column. To lock by who is signed in, use
[`editable_if`](permissions.md#fields-per-user).

**Hiding is not a permission.** `visible_when` leaves the field off the record
page, edit form and list cell; `hide_if_blank` off the record page. The value is
still sent, searched, sorted and exported, but a record it points to isn't named
and its export cell is empty. To keep it from people, use
[`visible_if`](permissions.md#fields-per-user).

## Your own wording and clean-up

`parse` tidies what's sent. `format` words what's shown.

```rust
use activeadmin::View;

Field::email("email").parse(|v| v.as_str().map(|s| s.trim().to_lowercase().into()))
Field::number("price").format(|price, _record| format!("{price} ₫"))
Field::date("due").format_on(View::Export, |due, _| due.as_str().unwrap_or_default().replace('-', "/"))
```

**`parse`** runs before validations and `unique`, however you save. Return `None`
to keep the value as sent. A form sends back the stored value, so `parse` sees its
own results again and must leave them alone: trimming and changing case are fine,
converting units isn't.

**`format`** applies to lists, record pages and CSV, or to one of them with
`format_on`. It gets the value and the stored record, and isn't called for blanks.
Forms keep the raw value. Record titles, search results and history show the value
too, and the function isn't told the user's language. Passwords, files, rich text,
relations and fields with their own component can't be formatted.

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

Errors show under the input in the user's language. Blank values are left to
`required`. A rule that makes no sense, such as a broken pattern, stops the app at
boot.

`unique` counts every record, including ones the user can't see. It checks just
before saving, so also keep a unique index in the database: that is what stops two
people saving the same value at once. The index's refusal shows under the field
too.

For anything else, write the rule:

```rust
Field::number("price").validate(|price| {
    if price.as_i64() > Some(0) {
        Ok(())
    } else {
        Err("Price must be above zero".into())
    }
})
```

To translate a message, return a locale key, such as `errors.price_too_low`.

## Computed fields

Show a value worked out from the record:

```rust
Field::computed("total", |record| {
    let price = record["price"].as_i64().unwrap_or(0);
    (price * record["stock"].as_i64().unwrap_or(0)).into()
})
```

It's read-only and can't be searched or filtered. It can't be sorted unless you
give it [`sort_by`](#sorting-by-computed-and-related-values).
