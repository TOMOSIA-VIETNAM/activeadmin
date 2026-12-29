# Media library

Keep reusable uploads in one place, where staff can search, preview, download and
manage them. Each asset is a record in your own table.

## Register the library

Define a SeaORM entity with a primary key, a name column and a text column for the
file path, then register it:

```rust
use activeadmin::{ActiveAdmin, Field, Resource};

let media = Resource::new::<assets::Entity, assets::ActiveModel>("assets", "")
    .title("name")
    .field(Field::text("name").required().searchable().sortable())
    .field(Field::file("file").label("").required())
    .authorize(|ctx, pid, action| async move {
        may_access_media(&ctx, &pid, action).await
    });

let active_admin = ActiveAdmin::new("Back office")
    .authorize(authorize_staff)
    .media_library(media, "file");
```

Empty labels become **Media library** and **File** from the locale files. Set your
own in code or under `resources.assets`. In a custom menu, add an entry for
`assets`.

`mount` requires a database-backed list resource, a single-file field shown on list
and record pages, and a permission rule or panel roles.

- `rows` limits which assets a user can reach, `visible_if` who sees the file, and
  `authorize_files` who may upload, download or replace it.
- Downloads check the asset record's current permissions. Trashed assets can't be
  downloaded.

See [Files and rich text](files-and-rich-text.md) for storage, limits, previews and
cleanup.

## Reuse an asset

Give a resource a foreign key to the asset table:

```rust
Field::belongs_to("asset_id", "assets", "name")
```

The picker and links use the asset's permissions and row rules, and the panel
checks references before deleting an asset. Files in other fields stay managed by
those fields, and rich text keeps its own upload.
