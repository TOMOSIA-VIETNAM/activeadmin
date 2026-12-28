# Files and rich text

## Files

```rust
Field::file("attachment") // a text column, holding the file's path
```

A file field, or a rich text field, can also be a field of the items of a
[repeater](fields.md#repeater) or of a block of [blocks](fields.md#blocks).

Files go to your app's [Loco storage](https://loco.rs/docs/the-app/storage/),
which does nothing until you set it up in `impl Hooks for App`:

```rust
use loco_rs::storage::{self, Storage};

async fn after_context(ctx: AppContext) -> Result<AppContext> {
    let store = storage::drivers::local::new_with_prefix("uploads")?;
    Ok(ctx
        .into_builder()
        .storage(Storage::single(store).into())
        .build())
}
```

Images (PNG, JPEG, GIF, WebP, AVIF) are previewed in the list, on the record's
page and in the form. Clicking one downloads it rather than opening it in the
browser.

For several files in one field, give a JSON column, which holds an array of
their paths:

```rust
Field::files("attachments").accept(&[".pdf", "image/*"])
```

People pick several at once and take them off one by one, up to 100.
`accept` and `max_size` apply to each. Files can't be sorted by, filtered,
edited in the list or in bulk.

A field takes any file up to 10 MB unless it says otherwise:

```rust
Field::file("photo").accept(&["image/*"])
Field::file("contract")
    .accept(&["application/pdf", ".docx"])
    .max_size(50 * 1024 * 1024)
```

A type (`image/*`, `audio/*`, `video/*`, or one such as `application/pdf`) is
told by what's in the file, and the name must end to match. An extension
(`.csv`) only looks at the name, which anyone can change, so keep it for kinds
that can't be told by their content. A type that can't be is refused at boot.
Files already saved aren't checked again.

Standard uploads are held in memory while they're stored. Set `max_size` to
the limit you need and allow requests of that size at your reverse proxy.
For larger files, use [direct uploads](#direct-uploads).

When a record is deleted, or its file replaced or removed, the panel deletes
the old file, unless another record still holds it. It only deletes files it
uploaded itself.

A record can only be given a file that was just uploaded, or one the user could
download already: one that some record they can reach holds in the same column,
when the field's [rule](#who-may-upload-download-or-delete) lets them download.
Knowing the path of someone else's file isn't enough, and saving it answers 422.
This can't be checked for a resource with a [source of its own](resources.md):
check there, before saving, that the user may have the file.

A file is left behind if its form is never saved, or if the record is changed
outside the panel's create, edit and delete. Clear those out with a task:

```rust
// src/tasks/clean_uploads.rs
use std::time::Duration;

use loco_rs::{prelude::*, task::Vars};

pub struct CleanUploads;

#[async_trait]
impl Task for CleanUploads {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "clean_uploads".to_string(),
            detail: "Delete uploads no record holds".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        // Newer files may belong to a form that's still open.
        let day = Duration::from_secs(24 * 60 * 60);
        let deleted = crate::admin::active_admin()
            .delete_unused_uploads(activeadmin::context_of(ctx), day)
            .await?;
        println!("Deleted {deleted} files");
        Ok(())
    }
}
```

Add `pub mod clean_uploads;` to `src/tasks/mod.rs` and
`tasks.register(tasks::clean_uploads::CleanUploads);` to `register_tasks` in
`src/app.rs`, then run `cargo loco task clean_uploads`, by hand or on a
schedule. Don't share the storage with another database: its files would look
unused.

### Direct uploads

Opt in on a writable `Field::file` or `Field::files` backed by object storage:

```rust
Field::file("manual")
    .accept(&["application/pdf"])
    .max_size(256 * 1024 * 1024)
    .direct_upload()
```

Use a configured Loco S3-compatible or GCS storage provider with signing,
object metadata, copy, read and delete permissions. Enable Loco's
`storage_aws_s3` or `storage_gcp` feature for your provider. A custom storage driver
can expose the same operations via `StorageDriver::direct_uploads` and
`DirectUploadDriver`. The panel rejects the declaration at mount if the
field or any applicable tenant storage cannot support it. The default limit
is still 10 MiB per file. A single direct PUT supports up to 5 GiB.

Allow your admin site's origin to send `PUT` with the `Content-Type` header
in the bucket's CORS settings. A strict ActiveAdmin CSP also needs the object
storage origin in `connect-src`, for example
`Csp::strict().allow("connect-src", "https://files.example.com")`.
Use an HTTPS endpoint in production.

The browser sends the body straight to a temporary object. ActiveAdmin issues a
15-minute URL and verifies the stored size and, for a MIME rule, a small
sample of the content. It copies the object to a separate key that the URL
cannot rewrite. The form can attach that key for up to one hour, with the
same user, tenant, field and record scope. These permissions are held in
memory. In a multi-instance deployment route signing, verification and
form submission to the same instance. When duplicating a record, select new
files for its direct-upload fields.

One user may have 64 uploads under way: another one forgets their oldest. With
those verified in the last hour they may hold 256, after which beginning one
answers 429. All users together hold at most 1,024.

Set a bucket lifecycle rule to expire abandoned objects under
`station-pending/`. The signed URL can write its temporary key until it
expires. Loco signs the content type, so ActiveAdmin checks the actual size
after upload. Use provider-side limits or a custom driver that can bind the
request size when you need storage to reject excess bytes before accepting
them. `delete_unused_uploads` handles verified files that were never attached.

### Who may upload, download or delete

A file field follows its resource: who may read a record may download its files,
and who may edit it may add and remove them. To narrow that for one field:

```rust
use activeadmin::{Field, FileAction};

Field::file("contract").authorize_files(|ctx, pid, action| async move {
    match action {
        FileAction::Upload => true,
        FileAction::Download | FileAction::Delete => is_legal(&ctx, &pid).await,
    }
})
```

- `Upload`: storing a file, and putting one in a record.
- `Download`: fetching a file, including the preview of a picture. Without it the
  user sees the file's name only.
- `Delete`: taking a file out of a record, however the save arrives: the form, an
  inline edit or the API. Replacing a file needs both `Delete` and `Upload`.

A refused upload or download answers 403, a refused save 422 naming the field.
The panel leaves out the buttons the user can't use.

This is about the files of a field. Deleting the record itself is for
`Action::Delete` to allow, and takes its files along. A field the user shouldn't
know of at all wants `visible_if`. If another resource on the same table shows
the column, give its field the rule too.

### Cropping and aspect ratio

```rust
Field::file("photo").image_editor()                    // crop before uploading
Field::file("cover").image_editor().aspect_ratio("16:9") // only this shape
Field::files("gallery").aspect_ratio("1:1")            // each file, cropped in turn
```

With `image_editor`, picking a picture opens it in a dialog. The selection is
dragged and resized with a mouse, a finger or the keyboard: arrow keys move it,
or move the focused handle, with Shift for bigger steps. It works for
`Field::file`, `Field::files`, files inside a repeater or a block, file fields of actions
and direct uploads. Rotating and zooming aren't offered.

Cropping happens in the browser, so the server receives only the result:

- A JPEG, PNG or WebP keeps its type (a browser that can't write WebP sends
  PNG), so transparency stays. Photos are turned as their Exif data says.
- A picture left uncut is uploaded as the original file.
- A cropped picture has at most 16 million pixels (4096 × 4096), so very large
  photos are scaled down. Cropping also drops the file's metadata.
- GIF, SVG and animated PNG or WebP can't be cropped. Without a ratio they are
  uploaded as they are.

`aspect_ratio` is written `width:height` with whole numbers, and implies
`image_editor`. The server checks it too, reading the picture's header: on
upload, and whenever a save, from the form or the REST API, puts a new file in
the record (CSV import takes no files). A side may be a pixel off, for rounding. Anything whose size can't
be read (SVG, AVIF, PDF) is refused, and so is a GIF or animated picture of
another shape. Files a record already holds aren't checked again. On a save,
the panel reads each new file once; for a direct upload it reads it back from
storage once, so set `max_size` accordingly.

### Focal point

```rust
Field::file("photo").focal_point("photo_focus") // a nullable text column
```

The form shows the picture under the field, where clicking it (or the arrow
keys, or two number inputs) marks the part to keep in view. The column holds
it as CSS `object-position` takes it, such as `50% 30%`, or nothing. Use it in
your own pages wherever the picture is cut to another shape:

```html
<img src="…" style="object-fit: cover; object-position: {{ photo_focus }}">
```

The panel does the same for the record's `avatar` and `cover` pictures and the
file's thumbnail. Don't declare the column as a field: whoever may see or edit
the picture may see or edit its focal point, the history records it, and it is
validated (0 to 100 for each side) however it is written. Replacing the picture
in the form clears it; the API keeps it until you change it. It needs a
`Field::file` of a resource: not `files`, and not inside a repeater or a block.

### Thumbnails and the lightbox

Lists and forms show a small version of an uploaded picture, at most 160 pixels
on its longer side, so a page of photos doesn't download every original. On the
record's page the picture is shown from the original, and a click opens it over
the page, with a button to download it.

A thumbnail is made the first time someone sees it and kept in your storage
under `station-thumbnails/`, so pictures uploaded earlier get one too. It
is deleted with its file, and needs the same permission to download. There is
nothing to set up, and no system library to install.

PNG, JPEG, GIF (its first frame) and WebP are scaled. AVIF, pictures too large
to decode safely and files the panel didn't upload are shown from the original.

## Rich text

```rust
Field::rich_text("body") // a text column, holding HTML
```

The form gets an editor with headings, bold, italic, strikethrough, links,
quotes, code and lists. The record's page shows the result; the list, CSV export
and history show its words.

The server keeps only that formatting, both when saving and when reading, so a
script can't hide in the column even if something else wrote it. Links must be
`http`, `https` or `mailto`, and open in a new tab. Saving a record through the
panel therefore drops any other markup the column held, such as tables.

If your own pages print this column, clean it there too: other code may write to
it.

### Pictures

```rust
Field::rich_text("body").pictures()
```

Drop, paste or pick a PNG, JPEG, GIF or WebP of up to 10 MB. It's kept in the
app's Loco storage (see [Files](#files) to set one up) and the HTML holds its
address, `/admin/pictures/…`, so your own pages can show it as it is.

**Anyone with that address can see the picture**, signed in or not. The address
holds a random id and can't be guessed. Don't turn this on for text whose
pictures must stay private.

Pictures from other sites are dropped, and so are captions. A picture no text
shows any more is deleted by `delete_unused_uploads`, like an abandoned upload.
