# Fields

| Field | See |
|---|---|
| `text`, `textarea`, `number`, `boolean`, `select`, `date`, `datetime` (read-only), `email`, `json`, `password` | this page |
| `computed` | [Computed fields](#computed-fields) |
| `belongs_to`, `many_to_many` | [Relations](relations.md) |
| `file`, `rich_text` | [Files and rich text](files-and-rich-text.md) |

A password needs the function that hashes it. The stored value is never sent to
the browser, and leaving the input blank keeps it:

```rust
Field::password("password", |plain| {
    loco_rs::hash::hash_password(plain).map_err(|e| e.to_string())
})
```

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
