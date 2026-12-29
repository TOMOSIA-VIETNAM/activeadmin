# Files and rich text

Upload files and images into a column, and edit formatted text. Both need your
app's storage set up, shown under [Files](#files).

## Files

A text column holds the file's path:

```rust
Field::file("attachment")
```

Files go to your app's [Loco storage](https://loco.rs/docs/the-app/storage/), which
does nothing until you set it up in `impl Hooks for App`:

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

PNG, JPEG, GIF, WebP and AVIF images are previewed in the list, record page and
form. Clicking one downloads it instead of opening it in the browser. File and rich
text fields also work inside [repeaters](repeaters-and-blocks.md#repeater) and
[blocks](repeaters-and-blocks.md#blocks).

### Several files

Use a JSON column, holding an array of paths:

```rust
Field::files("attachments").accept(&[".pdf", "image/*"])
```

People pick several at once and remove them one by one, up to 100. `accept` and
`max_size` apply to each. Files can't be sorted, filtered, edited in the list or in
bulk.

### Types and size

A field takes any file up to 10 MB unless you say otherwise:

```rust
Field::file("photo").accept(&["image/*"])
Field::file("contract")
    .accept(&["application/pdf", ".docx"])
    .max_size(50 * 1024 * 1024)
```

- A MIME type (`image/*`, `audio/*`, `video/*` or one like `application/pdf`) is
  checked against the file's content, and the name must end to match. A type that
  can't be checked is refused at boot.
- An extension (`.csv`) only checks the name, which anyone can change. Keep it for
  kinds content can't identify.
- Files already saved aren't rechecked.

Standard uploads are held in memory while stored. Set `max_size` to what you need
and allow that request size at your reverse proxy. For larger files, use
[direct uploads](#direct-uploads).

### Which files a record can hold

A record can only be given a file that was just uploaded, or one the user could
already download: held in the same column by a record they can reach, when the
field's [rule](#who-may-upload-download-or-delete) allows. Knowing someone else's
path isn't enough; saving it is a 422. A resource with its
[own source](resources.md) can't be checked this way, so check before saving.

### Deleting old files

When a record is deleted, or its file replaced or removed, the panel deletes the old
file unless another record holds it. It only deletes files it uploaded.

A file is left behind if its form is never saved, or a record changes outside the
panel. Clear those with a task:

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
            .await
            .map_err(activeadmin::loco_error)?;
        println!("Deleted {deleted} files");
        Ok(())
    }
}
```

Add `pub mod clean_uploads;` to `src/tasks/mod.rs` and
`tasks.register(tasks::clean_uploads::CleanUploads);` to `register_tasks` in
`src/app.rs`, then run `cargo loco task clean_uploads`, by hand or on a schedule.
Don't share the storage with another database: its files would look unused.

### Direct uploads

Send large files straight to object storage:

```rust
Field::file("manual")
    .accept(&["application/pdf"])
    .max_size(256 * 1024 * 1024)
    .direct_upload()
```

It works on writable `file` and `files` fields.

**Set up your storage**

- Use Loco's S3-compatible or GCS storage with signing, object metadata, copy, read
  and delete permissions, and enable `storage_aws_s3` or `storage_gcp`. A custom
  driver can provide the same via `StorageDriver::direct_uploads` and
  `DirectUploadDriver`.
- In the bucket's CORS, allow your admin origin to `PUT` with `Content-Type`.
- A strict CSP needs the storage origin in `connect-src`, such as
  `Csp::strict().allow("connect-src", "https://files.example.com")`.
- Use HTTPS in production.

`mount` rejects the declaration if the field or any tenant storage can't support it.
The default limit stays 10 MiB per file; one direct PUT supports up to 5 GiB.

**How it works.** The browser sends the file to a temporary object. ActiveAdmin issues
a 15-minute URL, verifies the stored size and, for a MIME rule, a small sample of the
content, then copies it to a key the URL can't rewrite. The form can attach that key
for up to an hour, for the same user, tenant, field and record.

**Limits**

- These permissions are held in memory, so with several instances route signing,
  verification and submit to the same one.
- Duplicating a record needs new files for direct-upload fields.
- One user may have 64 uploads under way; another forgets the oldest. With those
  verified in the last hour they may hold 256, then new ones are a 429. All users
  together hold at most 1,024.
- Set a bucket lifecycle rule to expire abandoned objects under `station-pending/`:
  the signed URL can write its temporary key until it expires.
- Loco signs the content type, so the size is checked after upload. To reject excess
  bytes up front, use provider limits or a driver that binds the request size.
- `delete_unused_uploads` handles verified files never attached.

### Who may upload, download or delete

A file field follows its resource: who may read a record may download, and who may
edit it may add and remove. To narrow that:

```rust
use activeadmin::{Field, FileAction};

Field::file("contract").authorize_files(|ctx, pid, action| async move {
    match action {
        FileAction::Upload => true,
        FileAction::Download | FileAction::Delete => is_legal(&ctx, &pid).await,
    }
})
```

| Action | Covers |
|---|---|
| `Upload` | Storing a file and putting it in a record. |
| `Download` | Fetching a file, picture previews included. Without it, only the name shows. |
| `Delete` | Taking a file out of a record, by form, inline edit or API. Replacing needs `Delete` and `Upload`. |

A refused upload or download is a 403, a refused save a 422 naming the field, and
unusable buttons are hidden.

This is about a field's files. Deleting the record is `Action::Delete`, which takes
its files along. To hide the field entirely, use `visible_if`. If another resource on
the same table shows the column, give it the rule too.

### Cropping and aspect ratio

```rust
Field::file("photo").image_editor()                      // crop before uploading
Field::file("cover").image_editor().aspect_ratio("16:9") // only this shape
Field::files("gallery").aspect_ratio("1:1")              // each file, cropped in turn
```

With `image_editor`, picking a picture opens a dialog. Drag and resize the selection
with mouse, finger or keyboard: arrows move it or the focused handle, Shift for
bigger steps. It works on `file` and `files` fields, inside repeaters and blocks, on
action file fields and direct uploads. There's no rotate or zoom.

Cropping happens in the browser, so the server gets only the result:

- JPEG, PNG and WebP keep their type (a browser that can't write WebP sends PNG), so
  transparency stays. Photos are rotated per their Exif data.
- An uncropped picture uploads as the original file.
- A cropped one has at most 16 million pixels (4096 × 4096), and loses its metadata.
- GIF, SVG and animated PNG or WebP can't be cropped; without a ratio they upload as
  they are.

`aspect_ratio` is `width:height` in whole numbers and implies `image_editor`. The
server checks it on upload and whenever a save, from the form or REST API, adds a new
file (CSV import takes no files). A side may be a pixel off.

- Files whose size can't be read (SVG, AVIF, PDF) are refused, as is a GIF or
  animation of another shape.
- Files already held aren't rechecked.
- On a save, each new file is read once, from storage for a direct upload, so set
  `max_size` accordingly.

### Focal point

Keep the important part of a picture in view when it's cropped:

```rust
Field::file("photo").focal_point("photo_focus") // a nullable text column
```

The form shows the picture, where you mark the point by click, arrow keys or two
number inputs. The column holds a CSS `object-position` value such as `50% 30%`, or
nothing. Use it on your own pages:

```html
<img src="…" style="object-fit: cover; object-position: {{ photo_focus }}">
```

The panel uses it for the record's `avatar`, `cover` and thumbnail.

- Don't declare the column as a field. Its permissions follow the picture's, history
  records it, and it is validated (0 to 100 per side).
- Replacing the picture in the form clears it; the API keeps it until you change it.
- It needs a `Field::file` of a resource, not `files`, repeaters or blocks.

### Thumbnails and the lightbox

Lists and forms show a thumbnail, at most 160 pixels on the longer side, so photo
pages don't download originals. On the record page the original shows, and a click
opens it full screen with a download button.

Thumbnails are made when first viewed, so older uploads get them too. They are kept
under `station-thumbnails/`, deleted with their file and need the same download
permission. There is nothing to set up or install.

PNG, JPEG, GIF (first frame) and WebP are scaled. AVIF, pictures too large to decode
safely and files the panel didn't upload show from the original.

## Rich text

A text column holds HTML:

```rust
Field::rich_text("body")
```

The editor has headings, bold, italic, strikethrough, links, quotes, code and lists.
The record page shows the result; the list, CSV export and history show the words.

The server keeps only that formatting, on save and on read, so no script can hide in
the column even if something else wrote it. Links must be `http`, `https` or
`mailto` and open in a new tab. Saving through the panel therefore drops other
markup, such as tables. If your own pages print the column, clean it there too.

### Pictures

```rust
Field::rich_text("body").pictures()
```

Drop, paste or pick a PNG, JPEG, GIF or WebP up to 10 MB. It goes to your Loco
storage (see [Files](#files)), and the HTML holds `/admin/pictures/…`, so your pages
can show it as is.

**Anyone with that address can see the picture**, signed in or not. It holds a random
id that can't be guessed, but don't enable this for private pictures.

Pictures from other sites and captions are dropped. A picture no text shows any more
is deleted by `delete_unused_uploads`.
