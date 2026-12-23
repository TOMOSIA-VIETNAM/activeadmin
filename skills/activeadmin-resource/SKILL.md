---
name: activeadmin-resource
description: Add or edit an ActiveAdmin resource, field, custom action, or list filter in a Loco app backed by SeaORM. Use this for the host app's declarations and mount tests.
---

# ActiveAdmin resource

Read the SeaORM model in `src/models/_entities/` and the app's existing
`src/admin/mod.rs` before editing. Match the app's installed ActiveAdmin
version. Use one `Resource::new::<Entity, ActiveModel>(key, label)` per admin
page, with a unique key and an integer, UUID or string `id`. Multiple pages can use
the same entity.

## Declare and register

Start from [the compiled product example](assets/products.rs). Replace its
model import, resource key, columns and restrictions with those of the app.
Check whether each declared column is expected on the list, detail and form.
Omit secrets and undeclared columns. Use `Field::select` with explicit
choices and `Field::belongs_to("category_id", "categories", "name")` with an
already registered target. The latter names the foreign key, resource and
display column in that order. `has_many("products", "category_id")` belongs on
the parent resource and needs the matching child field.

For a new `src/admin/products.rs`, add `mod products;` in `src/admin/mod.rs`
and add `.resource(products::resource())` to its `ActiveAdmin` builder. Preserve
the app's `ActiveAdmin::authorize` and any existing mounts. In a Loco app that
has installed the panel, `Hooks::after_routes` calls
`crate::admin::active_admin().mount(router, ctx)` and returns its result. An
older app calls them `Station` and `station()`: follow what it has.

- The panel rule decides who can enter. A resource rule limits
  `Action::{Read, Create, Update, Delete}` for admitted users. Without a resource
  rule, admitted users can perform all resource operations.
- Use `.rows(|ctx, pid| async move { ... })` for row access, returning
  `Rows::All` or a SeaORM `Condition` converted with `.into()`.
  Filters and scopes are conveniences users can remove.
- Attach a text filter with `.filter(CustomFilter::text(key, label, |value| ...))`.
  Return a SeaORM condition with bound values. Give it a distinct key that
  contains no dot and matches no field key. Empty query values skip the
  filter. For a nonempty value that cannot be parsed, you can return
  `Condition::all().add(Column::Id.is_null())` to match no primary keys.
- Attach a custom action with `.action(CustomAction::new(key, label, |ctx, ids| async move { ... }))`.
  It returns `Result<String, String>`. It requires Update by default. Use
  `.requires(Action::Read)` for an operation that only reads. Use
  `CustomAction::with_context` when the handler needs the PID or locale.
  Add input fields to the action with `.field(...)` and confirmation with
  `.confirm()` as needed. Use the selected IDs and preserve existing access
  and write rules in the host app.
- Translate visible labels under `resources.<key>` in the app's
  `config/locales/en.yml` and `config/locales/vi.yml`. The [English](assets/locales/en.yml)
  and [Vietnamese](assets/locales/vi.yml) samples show the keys for this
  resource, its fields, action and filter. Merge the keys into existing catalogs.
  Offer both languages with `.locales(&["en", "vi"])` where appropriate.

## Verify

Run the app's Rust checks. Mount with its test `AppContext` and use a
fixture user that the app's panel rule admits. Use the app's authenticated
request helper or a Loco JWT in the `Authorization: Bearer <token>` header
when bearer auth is configured.

- Send `GET /admin/api/resources/<resource>?f.<filter_key>=value` and check
  `rows` and `total` in the list response.
- Send `POST /admin/api/resources/<resource>/actions/<action>` with
  `Content-Type: application/json` and `{"ids": [1]}`, using fixture IDs.
  The action reply includes `message` and `skipped`.
- Check expected refusals with a user outside the rule and with invalid
  input. Invalid declarations such as duplicate action keys or a filter
  sharing a field key must fail when the panel mounts.
