# Roadmap

The goal is the ideas of Rails' Avo for Loco: describe resources in code, get a
complete admin panel, and extend it without forking. The first release is 0.1.0;
what is left below is not needed for it.

## Done

- Resources with create, read, update and delete
- Search, sorting, pagination
- Filters, including ranges of numbers, dates and times
- Your own filters
- History: who changed what, and when
- Rich text editor, with pictures
- `belongs_to` and `has_many`
- Computed fields
- Validations: length, range, pattern, unique, and your own
- Edit conflicts: a save never silently undoes another
- Permissions per record
- Trash: restore what was deleted
- Search across resources
- Your own pages
- Edit many records at once
- Edit in the list
- Duplicate a record
- Fill a new record's form from a link
- Scopes
- Timestamps that can be typed
- Switches, phone and mail links, stepped numbers, several choices in a `select`
- Choices that come from the app's code, and that follow another field
- Field types: text, number, boolean, select, date, time, radio, tags, money, email, password, JSON
- Colored labels for the choices of a select or radio
- Field options: help, placeholder, default, show or hide per page
- Custom actions, on one record or many, with a form if they need input
- Record titles
- Panels and tabs
- Your own field components
- CSV export
- Clearing out uploads that were never saved
- Menu groups and icons
- Dashboard with number and bar chart cards
- Many-to-many
- File uploads, with image previews
- Several files in one field
- Per-resource permissions
- Limit which rows each user sees
- Search as you type in `belongs_to` and many-to-many
- "New" on a `has_many` list, with the parent filled in
- Hooks before and after saving, knowing the signed-in user
- Hide or lock fields per user
- Default sort and page size
- UUID primary keys
- Hooks around deleting, and actions that know who runs them
- Lists that keep their search and filters in the address
- Translations
- Generators
- Delete many records at once
- Ask before leaving an unsaved form
- Limit a file's type and size
- Lock or hide fields depending on the record
- Parse and format values in Rust
- Rules across a record's fields
- Limit which records can be chosen
- Offer an action by record, user and page
- Red buttons and typed confirmation for actions that are hard to undo
- Keep the selection across pages; Shift+click selects a range
- "Not found" and "not allowed" pages inside the panel
- Sort by several columns
- Counts and sums of related records
- Previous and next record on a record's page
- A description, button name and width for an action's dialog
- Saving and deleting with the app's own code
- Caching headers and compression for the interface's files
- Inputs on a form with no column, read by hooks
- Resources left out of the menu
- A default condition on what lists and choices show
- Filters on text fields
- Actions that run on no record
- A default scope, counts on scope tabs, and leaving out "All"
- Selecting every record that matches, not only a page
- Filters that take several options, and default filters
- Filters whose choices the app works out, and filters only some users see
- Choices listed under headings
- Code in an editor with colors
- Markdown with a preview
- Key-value rows
- Actions that hand over a file or open a page
- Page sizes set for the whole panel, and lists that don't count their rows
- Signed webhooks when records change
- An outside search engine behind the search box
- Dependent and multi-value filters
- Repeater items that hold files, records, money, rich text and lists
- Forms filled in one step at a time
- Nested records as a tree, and moving them about it
- Cursor pagination for very large lists
- Saving the edit form by itself
- A block builder field
- Signing in as another user, and going back
- Record ids hidden in URLs and JSON
- Record pages scoped to a parent
- Resource clusters with shared navigation
- Cropping pictures before upload, aspect ratios and focal points
- Panel tables embedded without the sidebar or header
- Independent panels, kept apart by mount path
- Open panels told when records change
- Developer tools: a masked Raw tab, undeclared columns and a resource reference
- String primary keys and composite primary keys
- A split list and record view, a day-grouped timeline, and rows that expand
- Field cards, a movable page heading and stacked labels across the app

## To do

In order. The reasons are in [docs/avo-comparison.md](docs/avo-comparison.md).

1. More field types
