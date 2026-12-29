# Rules and validation

Check what is saved, react to other fields, depend on the record and compute values.
Field types start at [Fields](fields.md).

## Reacting to another field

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

## Saving empty values as NULL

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
give it [`sort_by`](fields.md#sorting-by-computed-and-related-values).
