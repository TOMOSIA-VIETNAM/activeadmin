# Developer tools

Three pages for the people who build the app, so that looking into a record
doesn't mean opening a database console:

- A **Raw** tab on the record page: every column of the record as JSON.
- **Undeclared columns**: the columns of each table that no field declares, with
  the line that would add each.
- **Resource reference**: the resources, their fields, actions, filters and
  related resources, with search.

They are off unless you declare who gets them:

```rust
ActiveAdmin::new("App").developer_tools(|ctx, user_pid| async move {
    is_developer(&ctx, &user_pid).await
})
```

Return `false` when you can't tell, such as when a query fails. The rule is
asked on the server for every request. To anyone else the pages don't exist:
they answer 404 and the menu doesn't show them. It has nothing to do with
[`staff_role`](customization.md#configuration-status); use that lookup inside
the rule if that is what says who your developers are.

## What access they give

None to records. A developer reads what their account could read before:
`ActiveAdmin::authorize`, `Resource::authorize`, row rules, discriminators and
tenants all apply, and the pages list only the resources they may read.
While [acting as someone else](permissions.md#signing-in-as-someone-else), the
rule has to say yes both to the developer and to that user, and records are
those the user reaches.

What they add is columns no field declares, which the panel otherwise never
sends. That is why secrets are masked.

## Masking

A masked value shows as `[masked]`, which says that there is a value and nothing
about it. `null` stays `null`. These are masked:

- Columns of password and hidden fields.
- Columns of fields this user can't see (`visible_if`, on the field or its
  section).
- Columns and JSON keys whose name looks secret: `password`, `token`, `secret`,
  `api_key`, `otp`, `salt`, `pin`, `hash`, `digest`, `session`, `credential` and
  the like, in any casing.
- Values shaped like a password hash, a private key, a JSON web token, a bearer
  token or an address with a password in it, whatever the column is called.
- The `value` beside a `key` or `name` that names a secret, as in a settings
  table.

JSON columns are looked into, also when the JSON is kept in a text column. What
one resource keeps secret is secret on every resource over the same table, and a
column only a field of another resource reads is masked unless this user may see
it there.

A name is not proof. Mask what the rules miss, and show what they take for
secret by mistake:

```rust
Resource::new::<Entity, ActiveModel>("users", "Users")
    .mask_columns(&["national_id", "settings.account_number"])
    .unmask_columns(&["token_count"])
```

A dot reaches inside a JSON column; lists are passed through, so
`"items.code"` covers the `code` of every item. `unmask_columns` lifts only the
rule about names, and only for what it names: `mount` refuses it for a password
or hidden field, for a name that wasn't masked, and for unknown columns.

A computed field with `visible_if` doesn't mask the columns its function reads,
because the panel can't know them. Mask those with `mask_columns`.

Only `visible_if` counts as keeping a value from someone. `visible_when` and
`hide_on_show` tidy a page and don't mask a column.

Masking goes by what is declared and by names. A secret under an ordinary name
that nothing declares, such as a key pasted into a `notes` column, is shown to
developers. Give the tools only to people you would trust with that.

## The Raw tab

Values are as the model serializes them. A column the model leaves out
(`#[serde(skip_serializing)]`, or a field renamed from its column) shows as not
sent. Strings are cut after 2,000 bytes and lists after 100 entries, with their
size said; binary columns show only their size. Large integers keep every digit.
**Copy JSON** copies what is shown.

With [hidden record ids](permissions.md#hidden-record-ids), the tab shows ids as
the database stores them, `id` and foreign keys alike. Addresses still take only
the hidden form.

The answers are never cached (`Cache-Control: private, no-store`). The tab isn't
part of the [REST API](rest-api.md).

## Undeclared columns

Each column has its type, whether it takes null and the field that declares it.
For one without a field, the page shows the line
[`cargo activeadmin resource`](generators.md) would write. No line is shown for a
column that looks secret, or of a type the generator leaves out. The `id`,
`updated_at` and the columns a resource setting uses (lock version, soft delete,
position, drafts, discriminator) need none.

## Resource reference

The resources as this user has them: fields and choices of views, actions they
may run, filters, scopes and related resources, in their language. Fields,
actions and resources they may not see are left out.
