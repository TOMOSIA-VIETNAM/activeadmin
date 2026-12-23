# Languages

English by default. `en` and `vi` have full built-in catalogs. Arabic (`ar`) and
Hebrew (`he`) ship translations for the panel shell, common actions and calendar.
Missing entries fall back to English.

```rust
ActiveAdmin::new("My App").locale("vi")            // one language
ActiveAdmin::new("My App").locales(&["vi", "en"])  // with a switcher; first is the default
```

Each request uses the language picked in the switcher or with `/admin?locale=en`,
else the browser's `Accept-Language`, else the default.

Your app's files in `config/locales/` can translate labels, change any message
from [`locales/en.yml`](../locales/en.yml), or add a language. For English, the
panel reads `en.yml` and every `*.en.yml`, so you can keep one file per
resource (`products.en.yml`). There's no top-level `en:` key.

```yaml
resources:
  products:
    label: Products
    empty_title: No products yet
    empty_text: Create the first one
    fields:
      name: Name
      price: Price
    options:
      status:
        draft: Draft
        published: Published
```

Anything not translated shows the label written in code, and missing messages
fall back to English.

A named dashboard uses the same files: `dashboards.<key>` is its menu name
and heading, and `dashboards.<key>.description` is the line under the heading.
See [More than one dashboard](customization.md#more-than-one-dashboard).

## Words in code

Text can also come from code, in the same form as a file:

```rust
ActiveAdmin::new("My App")
    .locales(&["en", "vi"])
    .translations("vi", include_str!("../locales/vi.yml"))
```

Where several say something about the same key, the last of these wins: the
panel's own text, a plugin's, the app's `translations`, the app's files. To keep
the files somewhere other than `config/locales`, use `locales_path("locales")`.

In an action, a hook or a rule, `ctx.t` gives a text in the user's language:

```rust
CustomAction::new("refund", "Refund", |ctx, ids| async move {
    refund(&ctx, &ids).await?;
    Ok(ctx.t_with("orders.refunded", &[("count", &ids.len().to_string())]))
})
```

Outside a request, such as in a job of your own, there is no language: `ctx.t`
gives the key back.

## Right-to-left languages and dates

Use language tags such as `ar` or `he-IL` in `ActiveAdmin::locales`. The panel
sets the document's language and writing direction from the selected tag,
including region and script subtags. It reads base language files before
region-specific files. Invalid language tags stop `mount`.

The date field's [calendar](fields.md) uses the locale's month and weekday
names, digits and button labels. Its grid and submitted date use the Gregorian
calendar, and the API still receives `YYYY-MM-DD`. The browser owns the
appearance of native date inputs. Set a custom week's first day with
`Field::first_day_of_week`.

## Plural messages

Use a `plurals` entry for a counted message. The browser and server select a
CLDR cardinal category for the active locale. The available keys are `zero`,
`one`, `two`, `few`, `many` and `other`. Include `other` as the fallback.
A regular string can replace a plural message in your app's locale file.

```yaml
plurals:
  values:
    item_count:
      one: "%{count} item"
      other: "%{count} items"
```

An invalid plural map stops `mount` and identifies the file and message.

## Record messages

Override the notices for a resource in each locale. The same resource can
have different wording in `products.en.yml` and `products.vi.yml`.

```yaml
resources:
  products:
    messages:
      created: Product added to the catalog.
      updated: Product changes saved.
      deleted: Product permanently deleted.
      trashed: Product moved to the trash.
      create_failed: Could not add the product.
      update_failed: Could not save the product changes.
      delete_failed: Could not delete the product.
```

Supply only the keys you want to override. Missing entries use the panel's
`record_messages` wording, which you can also override for all resources.
Use nonblank text and one of the listed keys. An invalid message declaration
stops `mount` and identifies the locale file and key.

The panel shows the notice after saving a record form or deleting one record.
Failure notices keep the server's details and field errors. Bulk actions have
their own result summaries.

## Content in several languages

The above is the panel's words. To keep a record's own text in several languages,
make a field translatable:

```rust
Field::text("title").required().translatable(&["en", "vi"])
Field::textarea("summary").translatable(&["en", "vi"])
```

Its column is JSON, `{"en": "Hello", "vi": "Xin chào"}`; in a Loco migration
that's `json` (or `json_null`). Works for `text`, `textarea`, `markdown` and
`rich_text` fields. The languages are the field's, apart from the panel's: use
any codes you like, and the first is the default.

- The form has a tab for each language, and marks those still empty.
- `required`, and a column that can't be empty, ask for the default language only.
  A language left blank is left out of the value.
- Every language that has text is held to the field's other rules, such as
  `max_len`, `validate` and `rich_text` clean-up, and an error says which.
- The list and the record's page show the language the panel is in, else the
  default, else the first that has anything.
- `searchable` looks in every language (and in the language codes of the JSON, so
  a search for `vi` also finds every record that has a Vietnamese text).
- A CSV or Excel export has a column for each language, `Title (en)`,
  `Title (vi)`; JSON exports keep the stored object.
- The history shows each language.

Over the API the value is that object. A `PUT` or `PATCH` that sends it replaces
the whole of it, so send every language to keep. A language the field doesn't
declare, or a value that isn't text, is refused.

`mount` refuses `translatable` on other kinds of field, on a column that isn't
JSON, with no languages or a repeated one, and together with `sortable`,
`filterable`, `unique`, `default` or editing in the list: none of those make
sense for a value that's an object.

Anything else of yours that reads the column as text sees the object: a
`belongs_to` label, `format`, a `before_save` hook, your own pages. Choose the
language there yourself.
