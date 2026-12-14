# Resources

## Record titles

Pages call a record `Products #12` unless you name a column for it:

```rust
products::resource().title("name")
```

## Order and page size

A list shows the newest records first, 20 to a page. Change either:

```rust
products::resource()
    .default_sort("name")       // or .default_sort_desc("published_at")
    .per_page(50)
```

Break ties with up to two more columns:

```rust
products::resource()
    .default_sort("status")
    .then_sort_desc("price")    // or .then_sort("name")
```

A user sorts by a column marked `sortable` by clicking its heading, and adds
more with Shift+click: once for smallest first, again to turn it round, a third
time to drop it. The address keeps it as `?sort=status,-price`, which the API
and the CSV export take too.

The column needn't be a field. Users can still sort by any `sortable` column and
switch between page sizes.

What a list is showing (search, filters, scope, sorting, page) is kept in its
address, so it survives a reload and can be sent to someone else.

## Panels and tabs

Group a long record into headed panels, or tabs:

```rust
Resource::new::<Entity, ActiveModel>("products", "Products")
    .field(Field::text("name"))
    .panel("Pricing", [Field::number("price"), Field::number("cost")])
    .tab("Description", [Field::textarea("description")])
    .tab("Media", [Field::file("photo")])
```

Fields outside any group come first, then panels, then the tabs. Translate their
names under `resources.products.sections.Pricing`.

## Menu

Group resources under headings and give them an emoji:

```rust
products::resource().group("Shop").icon("📦")
```
