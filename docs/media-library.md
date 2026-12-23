# Media library

Add a library for reusable uploads. Each asset is a record in an application
table. Staff can search assets, preview images, download files and manage
assets according to their permissions.

## Register the library

Define a SeaORM entity with a primary key, a name column and a text column for
the file path. Then register it in the panel.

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

Empty labels use **Media library** and **File** from the locale catalog.
Set custom labels in code or use the usual `resources.assets` translations.
In a custom menu, add a resource entry for `assets`.

Mount requires a database-backed list resource, a single-file field shown
on list and detail pages, and a resource permission rule or panel roles.
Use `rows` to limit which assets a user can reach, `visible_if` to control
who sees the file field and `authorize_files` to restrict upload, download
or replacement further. Panel downloads use the owning asset record and
check its current permissions. Trashed assets cannot be downloaded.

See the [files guide](files-and-rich-text.md) for storage setup, format and
size limits, previews, and upload cleanup.

## Reuse an asset

Give a resource a foreign key to your asset table and add a relation.

```rust
Field::belongs_to("asset_id", "assets", "name")
```

The picker and links use the same asset permissions and row rules. ActiveAdmin
checks references before deleting an asset. Files in existing record fields
continue to be managed by those fields. Rich-text uploads use the editor's
existing upload flow.
