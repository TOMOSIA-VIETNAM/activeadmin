# Values

Numbers, money, dates, text, structured data, images and places. Other field types
start at [Fields](fields.md).

## Numbers, money and time

![A form with a money input, a progress slider and a star rating](./images/form-values.webp)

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
