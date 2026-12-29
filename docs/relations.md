# Relations

Link resources to each other: a dropdown for a foreign key, a list of child
records on the parent's page, many-to-many links, has-one and polymorphic
references. Start with [`belongs_to` and `has_many`](#belongs_to-and-has_many).

## `belongs_to` and `has_many`

Pick a product's category from a dropdown:

```rust
Field::belongs_to("category_id", "categories", "name")
```

The target must also be a registered resource. Under 50 records, the dropdown
lists them all; past that, you type to search by the shown column or id. The panel
refuses to delete a row that another resource still points to.

To list a category's products on the category's page, add `has_many`:

```rust
// in the `categories` resource
.has_many("products", "category_id")
```

That list has a **New** button, which opens the form with the category already
chosen and locked, if the field is on the form.

### Open records under their parent

To have product 5 open under category 1, keep the `has_many` above and add this to
`products`:

```rust
.nested_in("categories", "category_id")
```

The record is at `/admin/categories/1/products/5`, its Edit page at `/edit` under
that, and Back returns to the category. The child must belong to that category,
and you must be able to see both rows and the association. Edits keep the parent
fixed, with the usual permissions and history.

The address holds one parent. The top-level product list still uses flat
addresses, which can change the parent. `mount` requires both resources to use
database tables with record pages, and the child to use the standard save path and
declare an unconditional `belongs_to` matching the parent's `has_many`.

### Pick many-to-many records from two lists

Show **Available** and **Chosen** lists instead of checkboxes:

```rust
Field::many_to_many::<product_tags::Entity, product_tags::ActiveModel>(
    "tags", "tags", "name", ("product_id", "tag_id"),
)
.dual_list()
```

Available has a search box that asks the server, so it works for large tables.
Select one or several (arrow keys, Shift or Ctrl) and press **Add the selected**
or **Remove the selected**, or double-click one. `mount` refuses `dual_list` on
other fields.

### Attach and detach existing records

Move existing records onto the parent:

```rust
.has_many_attachable("products", "category_id")
```

**Attach** opens a searchable list with a checkbox per product. Tick up to 500 and
attach them together, in one transaction: if one is refused (a rule, lock or
permission), none is attached. The list shows 50 at a time, then **Load more**. A
product from another category moves to this one. **Detach** clears the category
without deleting the product.

The picker searches by name, if products set `.title("name")`, and by ID.

- The child needs an editable `belongs_to` on a nullable column and the standard
  save path.
- Both actions need read access to parent and child, and update permission on the
  child. The child's validation, save hooks and history apply.

In the API:

| Request | Does |
|---|---|
| `POST .../has_many/products/category_id/members` with `{"ids": ["1", "2"]}` | Attaches several. |
| `GET .../options?q=...&limit=100` | Returns `{"choices": [...], "more": true}`. |

### Load related lists on demand

On a page with several lists, start them collapsed:

```rust
.has_many_lazy("products", "category_id")
```

**Load** fetches the records, **Collapse** closes the list, and **Reload
Products** fetches the page again. The browser remembers which are open for the
resource, across records. Access rules are those of `has_many`. `mount` requires a
matching `belongs_to` field and rejects declaring an association twice.

### Edit children in the parent form

Add, edit and remove products while editing their category:

```rust
use activeadmin::Nested;

categories::resource()
    .has_many("products", "category_id")
    .nested(Nested::on_form().limit(20))
```

Removing a row marks it for deletion when the parent is saved. Parent and child
rows are written in one transaction, and errors point at the row and field. The
limit is how many rows the editor shows, 1 to 100. Permissions, row scopes and
[association rules](#association-permissions) apply.

The child needs an editable `belongs_to` to this parent, which the editor fills.
Both must use the standard transactional save path. Independent custom saves,
custom child deletes and editable `through` fields belong on forms outside this
editor.

### Association permissions

Refuse some things on one association, even if the child resource allows them:

```rust
use activeadmin::AssocAction;

categories::resource()
    .has_many_attachable("products", "category_id")
    .authorize_association(|_ctx, pid, action| async move {
        pid == "admin" || matches!(action, AssocAction::View)
    })
```

It follows a `has_many` or `has_one`, and `mount` rejects it anywhere else. It
never grants what the child resource refuses.

| Refused | Effect |
|---|---|
| View | As if the association didn't exist: no panel, and its URLs are not found. |
| Create | No **New** button, and no new nested rows. |
| Attach, detach | Refused on the member routes. |
| Destroy | No delete on the related list, and nested removal is refused. |

Creating or deleting the child from its own resource follows the child's
permissions.

## Limit what can be chosen

Only offer and accept records matching a condition:

```rust
use sea_orm::{ColumnTrait, Condition};

Field::belongs_to("category_id", "categories", "name").choices_where(|_| async {
    Condition::all().add(categories::Column::Active.eq(true))
})
```

It works for many-to-many too. The function gets `ctx`, `user_pid` and `record`,
the stored record, or `None` for a new one or bulk edit. It doesn't see what is
being typed.

The server checks every save, from the form, list, bulk edit or API. A record can
keep what it already points to, so closing a category doesn't force products to
move, but a copy must choose again. Filters still offer every record. The
condition uses the target's columns; a mistake shows only when it runs.

## Counts and sums

Show how many records point at each one, or add up one of their columns:

```rust
categories::resource()
    .field(Field::count("products_count", "products", "category_id").sortable())
    .field(Field::sum("stock_total", "products", "category_id", "stock"))
```

The second and third arguments are the other resource and its `belongs_to` field.

- Each column takes one query per page. Sorting uses a subquery, so index the
  foreign key on large tables. `default_sort` accepts a sortable one.
- Only records you can reach, outside the trash, are counted. Without permission
  to read them or the summed column, you don't get the field.
- A figure links to the list it counts if the foreign key is `filterable`, else to
  the record page if `has_many` lists them there.
- `sum` takes integer and float columns, not decimals. Many-to-many links aren't
  counted, and a resource counting its own table can't sort by the figure.

## Show and edit a column of the linked record

Show the author's bio on the book's page, and edit it there:

```rust
books::resource()
    .field(Field::belongs_to("author_id", "authors", "name"))
    .field(Field::text("author_bio").through("author_id", "bio"))
    .field(Field::text("author_name").through("author_id", "name").readonly())
```

`through` takes the `belongs_to` field to follow and the column to show. The
field's name is only its name here, so it can't be a column of this table. Its
kind decides display and checks, so pick one that suits the column, such as
`Field::number` for an integer. Add `readonly()` to only show it.

**Reading** takes one query per such field per page, not one per row. The other
resource must declare the column and you must be allowed to read it. Its row rules
apply: an unreachable or trashed record shows nothing. Without read access to the
other resource, you don't get the field.

**Sorting, searching and filtering** work on the other record's column:

```rust
Field::text("author_name").through("author_id", "name").sortable().searchable().filterable()
```

The filter matches the column's kind. The list sorts by a subquery on the foreign
key and finds rows by the other table, so index `author_id` on a large table. A
record you can't reach counts as blank. These need a plain column, not a computed
field; `mount` refuses others.

**Writing** changes the other record as its own resource would. You need update
permission there (else the field is read-only), its `rows`, `readonly_when`,
`before_save`, `after_save`, checks and column rules apply, and the change goes in
*its* history. Both records save in one transaction, and errors show on this field.

Things to know:

- Only a changed value is sent on, so sending everything back leaves the other
  record alone.
- Changing the `belongs_to` and the value in one save is refused, since it's
  unclear which record is meant. Save one, then the other.
- A new record can't set it, so the create and copy forms leave it out.
- Several fields through one `belongs_to` save together as one change.
- Editing needs a plain column on the other resource, and neither resource may use
  `save_with`. Both are refused at boot; `readonly()` has no such limits.
- It isn't available for bulk or inline editing.

## Many-to-many

Link a record to many others through a join table, such as one made by
`cargo loco generate migration CreateJoinTableProductsAndTags`:

```rust
use crate::models::_entities::product_tags;

Field::many_to_many::<product_tags::Entity, product_tags::ActiveModel>(
    "tags",                       // a name for the field
    "tags",                       // the other resource
    "name",                       // its column to show
    ("product_id", "tag_id"),     // this record's key, then the other's
)
```

The form shows a checkbox per record, with a search box once there are many. A
linked record can't be deleted. Deleting the one that declares the field removes
its links.

### Many-to-many tables and link attributes

Manage links in a searchable, paginated table on the parent's record page with
`.as_association_table()`, instead of on the form. To keep extra data on each
link, declare fields for the join columns:

```rust
Field::many_to_many::<memberships::Entity, memberships::ActiveModel>(
    "members", "users", "name", ("team_id", "user_id"),
)
.with_pivot_fields([
    Field::select("role", &[("member", "Member"), ("admin", "Administrator")]),
    Field::number("position"),
])
```

- Make the pair of foreign keys unique in the database, for example as the primary
  key.
- Field names must match editable join columns other than the foreign keys. They
  can be text, textarea, email, number, boolean, static select, date and time.
- **Attach** saves the record with its attributes, **Edit** changes them and
  **Detach** removes the link.
- Changing a link needs update permission on the parent and read access to the
  linked record. `.choices_where()` limits what can be attached.

### Run callbacks when links change

Add `.on_link()` or `.on_unlink()` to an editable many-to-many field, or after
`.has_many_attachable(...)`:

```rust
categories::resource()
    .has_many_attachable("products", "category_id")
    .on_link(|transaction, pid, category, product| {
        Box::pin(async move {
            record_attachment(transaction, pid, category, product)
                .await
                .map_err(|error| error.to_string())
        })
    })
```

The callback gets the database transaction, the administrator's PID, the parent ID
and the linked ID. It runs after the link changes and before commit, so write with
that transaction. An error rolls back the whole request, earlier writes in a batch
included. Return a locale key to show a translation.

On many-to-many fields, it runs for changes from the form or association table. On
an attachable has-many, for changes from the association panel: moving a child
calls unlink for the old parent and link for the new one.

## Has one

One child per parent, such as a category's profile:

```rust
categories::resource().has_one("profiles", "category_id")
profiles::resource().field(Field::belongs_to("category_id", "categories", "name").unique())
```

The parent's record and edit pages show the child's fields, with links to view and
edit it if you may. If there is none and you may create one, the panel opens the
child's New form with the parent filled in. On a new parent, save it first.

Declare the foreign key as an unscoped `unique` belongs-to, and add a unique
constraint in the database so two saves at once can't create two children.
Permissions, field visibility and row scopes apply. A child outside your scope
still prevents adding a second.

## Polymorphic belongs-to

Let a comment belong to a post or a project:

```rust
Field::belongs_to_any(
    ("commentable_type", "commentable_id"),
    &[("posts", "title"), ("projects", "name")],
)
```

The type column holds the resource name and the ID column the record's ID. Both
have the same nullability, and the ID type must match every target. The form field
key is the ID column's name. In the API the value is `{"type":"posts","id":42}`,
and `null` clears an optional one.

On the form, pick a type, then pick or search a record. The list and record page
link to it. Resource, display field and row permissions apply when offering,
reading and changing it.

## Quick creation

Create a missing category without leaving the product form:

```rust
Field::belongs_to("category_id", "categories", "name").can_create()
```

People who may read and create categories get an add button. It opens the New form
in a dialog, keeping your form open, and selects the new record if it fits the
field's choices. The usual field permissions, validation, hooks and create rules
apply.

A `has_many` list's **New** uses the same dialog, with the parent filled in and
locked, and reloads the list after saving, keeping its filters. It needs create
permission on the child and the association, and an editable foreign key on the
child's New form.
