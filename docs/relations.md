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
