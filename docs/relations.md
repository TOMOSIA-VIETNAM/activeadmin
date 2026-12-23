# Relations

## `belongs_to` and `has_many`

```rust
Field::belongs_to("category_id", "categories", "name")
```

A `belongs_to` or many-to-many field offers a plain list while there are fewer
than 50 records to pick from, then lets the user type to search them by the
column shown, or by id.

The target must also be a registered resource. The panel refuses to delete a
row that another resource still points to.

To list those rows on the target's own page, add `has_many` to it:

```rust
// in the `categories` resource
.has_many("products", "category_id")
```

That list has a **New** button, which opens the form with this record already
chosen and locked, as long as the field is on the form.

### Open records under their parent

Declare the parent's `has_many("products", "category_id")` as above. On the
`products` resource, add:

```rust
.nested_in("categories", "category_id")
```

The related list now opens product 5 under category 1 at
`/admin/categories/1/products/5`. Its Edit page adds `/edit`, and its Back
button returns to category 1. The child must belong to that category, and
both rows and the association must be visible to the current user. Edits
keep the parent fixed and use the normal authorization and history rules.

The address includes one parent. The top-level product list still opens flat
record URLs, and those URLs can still be used to change the parent. At mount,
both resources must use database tables with record pages. The child must use
the standard save path and declare an unconditional `belongs_to` that
matches the parent's `has_many`.

### Pick many-to-many records from two lists

Add `.dual_list()` to a `many_to_many` field to show **Available** and
**Chosen** lists instead of checkboxes. Available has a search box that asks
the server, so it works for a table too large to tick through. Select one or
several (arrow keys, Shift or Ctrl) and use **Add the selected** or **Remove the
selected**; a double click moves one. `mount` refuses `dual_list` on any other
field.

```rust
Field::many_to_many::<product_tags::Entity, product_tags::ActiveModel>(
    "tags", "tags", "name", ("product_id", "tag_id"),
)
.dual_list()
```

### Attach and detach existing records

Use `.has_many_attachable("products", "category_id")` on the parent.
**Attach** opens a searchable list of existing products with a checkbox
each: tick as many as you like (up to 500) and attach them together. The
records are saved in one transaction, so if one is refused (a rule, a lock, a
permission) none is attached. The list shows 50 at a time; **Load more** shows
the next 50. A product linked to another category moves to this one. **Detach** clears the category without
deleting the product. Set `.title("name")` on products to offer names in the
picker. The picker also searches by ID.

The child must declare an editable `belongs_to` on a nullable column and
use the standard save path. `POST .../has_many/products/category_id/members` with `{"ids": ["1", "2"]}`
attaches several at once; `GET .../options?q=...&limit=100` returns
`{"choices": [...], "more": true}`.

Both operations require read access to the
parent and child and permission to update the child. The update follows
the child's validation, save hooks, and history settings.

### Load related lists on demand

Declare an association with `.has_many_lazy("products", "category_id")`
to start with its related list collapsed. Open **Load** to fetch its
records, **Collapse** to close it, or **Reload Products** to fetch the
current page again. This works well on Show pages with several lists.

The browser remembers whether each association is open for a resource,
including when you visit another record of that resource. The list uses the
same access rules as `has_many`. Mount requires a matching `belongs_to`
field and rejects duplicate declarations of the same association.

### Edit children in the parent form

```rust
use activeadmin::Nested;

categories::resource()
    .has_many("products", "category_id")
    .nested(Nested::on_form().limit(20))
```

The New and Edit forms can add, edit, and remove rows of that association.
Removing an existing row marks it for deletion when the parent is saved.
The parent and its submitted child rows are written in one transaction.
Validation messages point to the corresponding row and field. The editor displays up to the configured number
of rows, between 1 and 100. It uses each resource's normal permissions,
row scopes, and any [association rule](#association-permissions).

The child must declare an editable `belongs_to` to this parent resource.
The editor fills that foreign key itself. The parent and child must use
the standard transactional save path. Configure independent custom saves,
custom child deletes, or editable through fields on forms outside this
nested editor.

### Association permissions

`.authorize_association` follows a `has_many` or `has_one` and can refuse
view, create, attach, detach, or destroy for that association. It never
grants a permission the child resource already refuses. Calling it anywhere
else is rejected when the panel mounts.

A refused view is answered like a missing association: the panel is left out
of the metadata and its URLs are not found. Create hides the association's
New button and refuses new nested rows. Attach and detach are checked on
the member routes. Destroy hides delete on that related list and refuses
nested removal. Creating or deleting the child from its own resource still
follows the child's permissions.

```rust
use activeadmin::AssocAction;

categories::resource()
    .has_many_attachable("products", "category_id")
    .authorize_association(|_ctx, pid, action| async move {
        pid == "admin" || matches!(action, AssocAction::View)
    })
```

The same method follows `has_one`.

## Limit what can be chosen

Offer and accept only some records, by a condition on their columns:

```rust
use sea_orm::{ColumnTrait, Condition};

Field::belongs_to("category_id", "categories", "name").choices_where(|_| async {
    Condition::all().add(categories::Column::Active.eq(true))
})
```

It works for many-to-many too. The function gets `ctx`, `user_pid` and `record`:
the record as stored, or `None` for a new one and when editing many at once. It
doesn't see what's being typed into the form.

The server checks every save: a form, an edit in the list, a bulk edit or the
API. What a record already points to may stay and is still named, so closing a
category doesn't force its products to move; a copy of one has to choose again.
Filters above a list still offer every record. The condition must be on the
target's columns: a mistake there only shows when it runs.

## Counts and sums

Show how many records point at each one, or add up a column of theirs:

```rust
categories::resource()
    .field(Field::count("products_count", "products", "category_id").sortable())
    .field(Field::sum("stock_total", "products", "category_id", "stock"))
```

The second and third arguments name the other resource and its `belongs_to`
field. Each column takes one query for the whole page, and sorting by it uses a
subquery, so index the foreign key on large tables. `default_sort` takes a
sortable one too.

Only records the user can reach, outside the trash, are counted. A user who may
not read them, or see the column added up, doesn't get the field.

A figure links to the list it counts when the foreign key is `filterable`,
otherwise to the record's page if `has_many` lists them there.

`sum` takes integer and float columns, not decimals. Many-to-many links aren't
counted, and a resource counting its own table can't sort by the figure.

## Show and edit a column of the linked record

Show a column of the record a `belongs_to` field points at, as if it were one
of this resource's own, and edit it from here:

```rust
books::resource()
    .field(Field::belongs_to("author_id", "authors", "name"))
    .field(Field::text("author_bio").through("author_id", "bio"))
    .field(Field::text("author_name").through("author_id", "name").readonly())
```

`through` takes the `belongs_to` field to follow and the column to show. The
field's own name is only what it's called here, so it can't be a column of this
table. Its kind says how the value is shown and checked, as for any column;
give it one that suits the column, such as `Field::number` for an integer. Add
`readonly()` to only show it.

**Reading.** A page takes one query for each such field, not one per row. The
other resource has to declare the column, and the user needs to be allowed to
read it and see that column. The rows they can reach there apply too: a record
outside them shows nothing, as does one in the trash. A user who may not read
the other resource doesn't get the field.

**Sorting, searching and filtering.** Add `sortable()`, `searchable()` or
`filterable()` as on any field, and they work on the other record's column:

```rust
Field::text("author_name").through("author_id", "name").sortable().searchable().filterable()
```

The filter is the one the column's kind has, such as a range for a number. The
list orders by a subquery on the foreign key, and finds rows by what the other
table holds, so index `author_id` on a large table. They only see the records
the user may reach there: one outside them is blank to the list, and sorts,
searches and filters as such. All of these need a plain column of the other
table, not a field the other resource works out; `mount` refuses the rest.

**Writing.** Saving changes the other record the way its own resource would: the
user needs to be allowed to update it (without that, the field is shown but
read-only for them), its `rows`, `readonly_when`, `before_save`, `after_save`,
checks and the column's own rules apply, and the change goes in *its* history, not
this record's. The two are saved in one transaction, so either both change or
neither does. A problem with the value is reported on this field.

A few things to know:

- Only a value that differs from what's stored is sent on, so a form that sends
  everything back doesn't touch the other record.
- Changing the `belongs_to` field and the value in one save is refused, since
  it isn't clear which record is meant. Save one, then the other.
- A new record can't set it: there is nothing yet to follow. The form leaves
  it out when creating or copying.
- Several fields through the same `belongs_to` are saved together, as one change
  of the other record.
- Editing needs a plain column on the other resource, and neither resource may
  use `save_with`, which couldn't join the transaction. Both are refused when the
  panel starts; `readonly()` has no such limits.
- It isn't available for bulk or inline editing.

## Many-to-many

Tie a record to any number of others through a join table, such as one made by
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
linked record can't be deleted; deleting
the one that declares the field removes its links.

### Many-to-many tables and link attributes

Use `.as_association_table()` to manage links in a searchable, paginated
table on the parent record's Show page. This moves link editing from the
parent form to the table. To store additional attributes on the join row,
declare fields for those columns:

```rust
Field::many_to_many::<memberships::Entity, memberships::ActiveModel>(
    "members", "users", "name", ("team_id", "user_id"),
)
.with_pivot_fields([
    Field::select("role", &[("member", "Member"), ("admin", "Administrator")]),
    Field::number("position"),
])
```

The database should enforce uniqueness of the pair of foreign keys, for
example by making the pair its primary key. Attribute names must match
editable join columns other than the foreign keys. Supported inputs include
text, textarea, email, numbers, booleans, static selects, dates and times.

**Attach** saves the chosen record with its link attributes. **Edit** changes
the attributes of that link. **Detach** removes the join row. Changing a link
requires Update permission on the parent and read access to the linked
record. A field's `.choices_where()` also limits which records can be attached.

### Run callbacks when links change

Add `.on_link()` or `.on_unlink()` to an editable many-to-many field, or
after `.has_many_attachable(...)` on a parent resource:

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

A callback receives the database transaction, the administrator's PID, the
parent ID, and the linked record ID. It runs after its link changes and
before commit. Use that transaction for database writes. Returning an
error rolls back the request, including earlier writes in a batch. Returning
a locale key displays the application's translation.

For many-to-many fields, callbacks run for link changes made in the form or
the association table. For an attachable has-many, they run when using the
association panel. Moving a child calls the unlink callback for its former
parent and the link callback for its new parent.

## Has one

```rust
categories::resource().has_one("profiles", "category_id")
profiles::resource().field(Field::belongs_to("category_id", "categories", "name").unique())
```

A has-one panel displays the child's Show fields on the parent's Show and
Edit pages. It links to the child's Show and Edit pages when authorized.
When the relationship is empty and creation is allowed, the panel opens
the child's normal New form with its parent filled in. On the parent's
New form, save the parent first.

Declare the child's foreign key as an unscoped `unique` belongs-to field,
and add a database unique constraint on the foreign key so concurrent
writes cannot create two children. The panel respects target resource
permissions, field visibility, and row scopes. A linked child that is
outside the reader's scope prevents adding a second one.


## Polymorphic belongs-to

```rust
Field::belongs_to_any(
    ("commentable_type", "commentable_id"),
    &[("posts", "title"), ("projects", "name")],
)
```

The type column holds the registered resource name and the ID column holds
its record ID. Both columns have the same nullability and the ID type must
match each target resource. Use the ID column name as the form field key.
An API value is `{"type":"posts","id":42}`. An optional reference can be
cleared with null.

Choose a type, then pick or search for a record of that type. The list and
record detail link to the selected resource. The panel applies resource,
display field and row permissions when it offers a choice, reads a link,
or accepts a change.


## Quick creation

```rust
Field::belongs_to("category_id", "categories", "name").can_create()
```

The editable belongs-to field shows an add button to users who may read and
create records in the target resource. It opens that resource's New form
in a dialog and keeps the source form open. After a successful save the
dropdown selects the new record if it fits the field's available choices.
The target's usual field permissions, validation, hooks, and create rules
apply.

On a `has_many` list, **New** uses the same dialog. The foreign key to the
parent is filled in and locked. The related list reloads after the child is
saved, keeping its filters and the parent page in place. The button requires
child create permission, association create permission, and an editable
foreign-key field on the child's New form.
