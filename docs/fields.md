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
| `select`, [`radio`](choice-fields.md#radio-buttons), [`status`](choice-fields.md#states), [`tags`](choice-fields.md#tags), checkbox groups, [countries](choice-fields.md#countries) | [Choices](choice-fields.md) |
| `number`, [`money`](value-fields.md#money), `date`, [`time`](value-fields.md#times), [`datetime`](value-fields.md#dates-and-times), `json`, [`code`](value-fields.md#code), [`markdown`](value-fields.md#markdown), [`key_value`](value-fields.md#key-value), [avatars](value-fields.md#avatars), [locations](value-fields.md#locations) | [Values](value-fields.md) |
| [Repeater](repeaters-and-blocks.md#repeater), [blocks](repeaters-and-blocks.md#blocks) | [Repeaters and blocks](repeaters-and-blocks.md) |
| `computed`, [validations](field-rules.md#validations) | [Rules and validation](field-rules.md) |
| `text`, `textarea`, `boolean`, `email`, `password` | this page |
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
Field::password("password", hash).revealable()  // a button to show what's typed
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

Edit a column as a `select` on forms and show it as a [`status`](choice-fields.md#states) in the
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
