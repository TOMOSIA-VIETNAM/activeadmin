# Import and export

Take records out of a list as a file, or bring them in from a CSV. Both are off
until the resource enables them.

## Export

```rust
use activeadmin::ExportFormat::{Csv, Json, Xlsx};

products::resource().exportable()                         // CSV
products::resource().export_formats(&[Csv, Xlsx, Json])   // the first is the usual one
```

Everyone who may read the list gets an **Export** button. In its box you pick the
format (if there is a choice), the columns, and, with rows ticked, whether to
export only those. It downloads every row matching the search, filters and scope,
in the current order, up to 10,000.

| Format | What's in it |
|---|---|
| CSV, XLSX | What the list shows, in words: foreign keys and choices by name, dates as the panel writes them. XLSX numbers are numbers, and text that looks like a formula stays text. |
| JSON | A list of objects keyed by field, with stored values (a `belongs_to` is its id), for other programs. |

Passwords and previews are left out of all of them.

`mount` refuses `export_formats` with no format, or one listed twice.

### From the API

`.../resources/{name}/export` takes the list's parameters, plus:

| Parameter | Meaning |
|---|---|
| `format` | One the resource offers. |
| `columns` | Comma-separated keys, and `id`. |
| `ids` | Up to 500, within what the rest of the request allows. |

A format the resource doesn't offer, a missing column or an invalid id is refused.

### More than 10,000 rows

A longer list is refused, so nobody gets part of it without noticing. To allow it:

```rust
products::resource().export_in_background()   // implies `exportable`
```

Past 10,000 rows the panel answers "Queued: Export Products." and builds the file
in the background, up to 200,000 rows. The job appears in the same box as
[actions run in the background](actions.md#in-the-background). When ready,
**Download** fetches the file for an hour, then it is deleted. You can cancel a
running job. The API answers `202` with the job, and the file is at
`.../jobs/{id}/file` for the user who asked.

Format, columns, `ids`, search, filters and [`rows`](permissions.md) work as for
a download, as the user who asked.

Keep in mind: the file is in the server's temporary folder and jobs are in its
memory, so they end on restart and don't suit several servers. The 200,000 limit
is what one server holds in memory while building the file.

## Import records from CSV

Say which fields people may fill from a file:

```rust
products::resource().importable(&["name", "price", "status"])
```

The import button needs the panel's read and create permissions.

### The file

A UTF-8, comma-separated file with a header row: up to 50 columns, 250 data rows
and 256 KiB.

Columns can map to writable text, textarea, email, number, boolean, select, date,
time and datetime fields that the user can edit.

- Selects take their stored option keys.
- Booleans take `true`, `false`, `1` and `0`.
- Dates and times use the record API's formats.
- Fields you leave out get the usual create defaults. Mapped columns take the
  file's values, blank cells included.

### Steps

1. Upload the file. The panel matches header names to field keys.
2. Check or change the mapping.
3. Preview sample rows and validation errors by line number. Nothing is saved yet.
4. Confirm to create one record per row. The confirmation lasts 15 minutes and
   works once.

Each save checks field and row permissions again and runs the usual hooks and
history. A save can still fail after the preview, such as on a uniqueness
conflict. The result says how many rows were created and which failed. To retry,
make a new CSV with the failed rows.
