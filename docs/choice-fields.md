# Choices

Let people pick from a list: selects, radio buttons, checkboxes, countries, states
and tags. Other field types start at [Fields](fields.md).

![A form with a status dropdown, a checkbox, radio buttons, a checkbox group and tags](./images/form-choices.webp)

## Radio buttons

Show every choice at once, which suits a handful of them:

```rust
Field::radio("size", &[("s", "Small"), ("m", "Medium")])
```

It is a `select` in every other way: lists, filters, CSV and translated choices.
An optional one also offers "None".

Every `select` and `radio` needs at least one choice, with no value twice or
blank, or `mount` refuses it.

## Choices under headings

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

## Choices from your code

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

## Choices that follow another field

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

## Several choices

Let a `select` hold several values, stored as an array in a JSON column:

```rust
Field::select("days", &[("mon", "Monday"), ("tue", "Tuesday")]).multiple().filterable()
```

Forms show a checkbox per choice. A filter finds records that have the chosen
one. It can't be sorted by or edited in the list. For values typed freely, use
[`tags`](#tags).

## Checkbox groups and lists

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

## Countries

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

## States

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

## Tags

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
