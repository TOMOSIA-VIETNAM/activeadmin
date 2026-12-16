# Languages

English by default. `en` and `vi` are built in.

```rust
Station::new("My App").locale("vi")            // one language
Station::new("My App").locales(&["vi", "en"])  // with a switcher; first is the default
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
