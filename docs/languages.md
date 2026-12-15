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
