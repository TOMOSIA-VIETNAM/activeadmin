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

### Load related lists on demand

Declare an association with `.has_many_lazy("products", "category_id")`
to start with its related list collapsed. Open **Load** to fetch its
records, **Collapse** to close it, or **Reload Products** to fetch the
current page again. This works well on Show pages with several lists.

The browser remembers whether each association is open for a resource,
including when you visit another record of that resource. The list uses the
same access rules as `has_many`. Mount requires a matching `belongs_to`
field and rejects duplicate declarations of the same association.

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
