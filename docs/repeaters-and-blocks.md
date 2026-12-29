# Repeaters and blocks

Edit a list of items inside one record: a repeater for items of one shape, blocks for
several. Other field types start at [Fields](fields.md).

## Repeater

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

### Read-only fields of an item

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

### Files, records and lists inside items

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

## Blocks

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
