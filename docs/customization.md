# Your own UI

Change how the panel looks and is laid out, and add your own pages and components.
The front page has its own guide: [Dashboard](dashboard.md). Most panels need no
frontend code at all.

## Look and feel

### Appearance

Set your brand and colour scheme:

```rust,ignore
use activeadmin::{ActiveAdmin, Appearance};

ActiveAdmin::new("Shop").appearance(
    Appearance::auto()
        .accent("#4f46e5")
        .neutral("#64748b")
        .logo("/brand/shop.svg")
        .logo_dark("/brand/shop-dark.svg")
        .logo_mobile("/brand/mark.svg")
        .favicon("/brand/icon.png"),
)
```

`Appearance::auto()` follows the operating system and reacts when it changes.
`Appearance::light()` and `Appearance::dark()` start fixed. Without a declaration the
panel starts light. The visitor's choice in the theme selector is kept in the browser.
`.lock()` enforces your scheme and hides the selector.

- Serve logos and favicon from same-origin paths in your app. The mobile logo shows on
  narrow screens, the dark one in dark mode.
- The app name still shows in the header and page title.
- Colours are six-digit hex. `.chart_colors([…])` sets six dashboard series colours.
  Your CSS can use the panel's Tailwind colour and chart variables.
- `mount` reports bad colours and asset paths.

### Custom styles

Load your stylesheet on every page, sign-in included:

```rust
use activeadmin::ActiveAdmin;

let active_admin = ActiveAdmin::new("Shop").style(include_str!("admin.css"));
```

It is linked at `/admin/custom.css` after the panel's own, so normal cascade rules
apply, and relative URLs resolve against that address. **The stylesheet is public.**
Pass compiled CSS if you use a preprocessor. An empty stylesheet or a CSS syntax error
stops `mount`, with the message in the panel's default language.

### A strict Content Security Policy

Have the browser run only the panel's files and yours:

```rust
use activeadmin::{ActiveAdmin, Csp};

let active_admin = ActiveAdmin::new("Shop").csp(Csp::strict());
```

The page then sends a `Content-Security-Policy` with no `unsafe-inline` or
`unsafe-eval`: scripts and styles only from the panel's origin (its files,
`ActiveAdmin::script`, `ActiveAdmin::style`), images also from `data:` and `blob:` (an
unsaved picked picture), no plugins, no `<base>`, no framing. The editors' styles
(rich text, code, Markdown) carry a per-page nonce, sent in `<meta name="csp-nonce">`.

If uploads or fonts are on another host, name it:

```rust
Csp::strict()
    .allow("img-src", "https://cdn.example.com")
    .allow("connect-src", "https://uploads.example.com")
```

`allow` takes `img-src`, `connect-src`, `font-src`, `frame-src`, `media-src`,
`script-src`, `style-src` or `worker-src`, one host or scheme at a time. `mount` refuses
`unsafe-inline`, `unsafe-eval`, a nonce, `*`, multiple sources (or one with `;`) and
other directives, so you can't loosen it by accident.

Your scripts must still be files (`.script(..)`), not inline code. A component adding a
`<style>` element must give it the nonce
(`document.querySelector('meta[name="csp-nonce"]').content`).

### Formats and the home page

By default dates and times follow the browser's format and time zone, and CSV keeps what
is stored. Set them so screen, forms and CSV agree:

```rust
ActiveAdmin::new("Shop")
    .timezone("Asia/Ho_Chi_Minh")
    .date_format("%d/%m/%Y")
    .date_time_format("%d/%m/%Y %H:%M")
    .home("orders")
```

- `timezone` is an IANA name. Times stay UTC in the database, and are shown, typed (the
  zone is named beside the box) and exported in this zone, summer time included. A
  filtered day starts and ends in it too.
- `date_format` and `date_time_format` accept only `%Y %y %m %d %e %H %M %S` and `%%`,
  so screen and CSV can't differ. Without `date_time_format`, the browser words times
  and CSV writes `2026-02-01 00:00:00`.
- `home` opens a resource at `/admin` instead of the dashboard, which stays in the menu.
  Users who can't read it get the usual front page.

`mount` refuses an unknown zone, other format letters, and a `home` that isn't a
resource.

## Navigation and layout

### Menu

Left alone, the menu lists every resource, page and dashboard. Those with the same
`.group("Shop")` share a heading, in declaration order. `.hide_from_menu()` drops a
resource without removing its pages.

To choose the order, add outside links or start a heading folded:

```rust
use activeadmin::{ActiveAdmin, Menu, MenuBar, MenuTarget};

ActiveAdmin::new("Shop")
    .menu(
        Menu::new()
            .section("Shop", |section| {
                section
                    .icon("store")
                    .group("Catalog", |group| {
                        group
                            .resource("products")
                            .icon("box")
                            .color("success")
                            .hotkey("g p")
                            .with(|items| {
                                items.link("Published", "/admin/products", MenuTarget::Here)
                            })
                            .action("products", "export")
                    })
                    .collapsed()
            })
            .link("Docs", "https://example.com/docs", MenuTarget::External)
            .visible(|_ctx, pid| async move { pid == "admin" }),
    )
    .profile_menu(MenuBar::new().link("Account", "/account", MenuTarget::Here))
    .header_menu(
        MenuBar::new().link("Docs", "https://example.com/docs", MenuTarget::External),
    )
```

| Call | Effect |
|---|---|
| `.collapsed()` | Starts a heading folded. Otherwise it starts open. |
| `.group` | Folds on its own; can't contain another group. |
| `.with` | Nests items under the preceding link, resource, page or dashboard. The parent still links to its page, and nested items don't nest again. |
| `.icon` | Before any item, the heading's picture; after an item, that item's, replacing the resource icon. |
| `.color` | Tints the icon: `neutral`, `info`, `success`, `warning` or `danger`. |
| `.hotkey("g p")` | g, then p, anywhere but in a text field. No duplicates. |
| `.action` | Runs a resource's standalone action in the list's dialog. |
| `.slot` | A place your script draws, registered like a [slot](#slots) under `window.activeadmin.slots`. |
| `.visible` | After an item, hides that item; after a section or top-level link, the whole thing. |

The browser remembers what each person opens or closes, and the current page's heading
stays open. `.profile_menu` adds links to the account menu, above language and sign-out,
and `.header_menu` along the top. Both hold links only.

People who can't read a resource, open a page or dashboard, or run an action don't see
it, and empty headings are left out. **A missing menu entry is not a lock.** Translate a
heading with `groups.Shop` and a link with `menu.Docs`.

`mount` refuses an empty menu, a repeated resource, page, dashboard or shortcut, nested
groups, a link that isn't `http`/`https` or a path starting with `/`, a colour that isn't
a tone, and `.visible` with nothing before it.

#### Resource clusters

Give several resources one sidebar entry and a navigation bar:

```rust
ActiveAdmin::new("App")
    .cluster("Settings", [taxes::resource(), currencies::resource()])
```

The cluster opens its first readable resource. Members are at
`/admin/_clusters/settings/taxes`, and old addresses like `/admin/taxes` open the same
page under the prefix. The sidebar shows one link, also in a custom menu, and each page
links to the readable members.

The prefix comes from the label; translate under `menu.Settings` to keep the address
stable. `mount` requires a non-empty cluster, unique prefix and unique resource names.
Declare each member only in its cluster, which registers it. Permissions, row scopes and
history work as usual.

### Breadcrumbs

Trails start at Home and end at the current page. Records opened, edited or created from a
`has_many` panel include the parent, and still do after reload. If a relationship changes
or an ancestor becomes unreadable, the trail shows what can be verified.

Replace the starting links, or insert one before a custom page's title:

```rust
use activeadmin::{ActiveAdmin, Breadcrumb, Page};

ActiveAdmin::new("Shop")
    .breadcrumbs([Breadcrumb::new("shop", "Shop admin", "/admin")])
    .page(
        Page::new("sales", "Sales")
            .breadcrumb(Breadcrumb::new("reports", "Reports", "/reports")),
    )
    .script(include_str!("admin.js"));
```

Translate under `breadcrumb_labels.shop` and `breadcrumb_labels.reports`. Keys are unique
within a group, of letters, digits, `_` or `-`. Every link needs a label and a same-site
path starting with `/`.

### Panel layout

```rust
use activeadmin::{ActiveAdmin, ContainerWidth};

ActiveAdmin::new("Shop")
    .sidebar_width(280)
    .container_width(ContainerWidth::Full)
    .back_to_top(Some(600))
```

- **Sidebar.** On desktop, collapse it to icons or drag its edge. With the handle focused,
  use arrow keys, or Home and End. The width is remembered, and may render narrower on a
  small window. `.sidebar_resizable(false)` fixes it. The initial width is 224px by
  default, from 160 to 480px. On mobile, the Menu button opens navigation, and choosing a
  page closes it.
- **Content width.** `ContainerWidth::Lg` (96rem) by default, or `Sm` (56rem), `Md`
  (72rem) or `Full`.
- **Back to top.** Shows after 400px of scrolling. `.back_to_top(Some(pixels))` sets a
  positive threshold and `None` hides it.

Printing uses the full page width and hides sidebar, account bar and floating controls.

### Keyboard shortcuts

Press `?`, or **Keyboard shortcuts** in the header, to see those on the current page,
menu commands included.

| Key | Action |
| --- | --- |
| `/` | Focus list search, or open global search if the page has no list search |
| `Mod+K` | Open global search |
| `N` | Create a record from Index when allowed |
| `E` | Edit the record from Show when allowed |
| `J` and `K` | Open the next or previous record in the current list |
| `Mod+Enter` or `Mod+S` | Use the visible Save or dialog confirmation button |
| `Shift+T` | Cycle the scheme when theme switching is available |
| `Esc` | Close the active dialog |

`Mod` is Command on macOS, or Control. Plain shortcuts pause while typing, and a modal
takes priority. Menu sequences such as `g p` still work.

To change them:

```rust,ignore
use activeadmin::{ActiveAdmin, Hotkeys};

ActiveAdmin::new("Shop").hotkeys(
    Hotkeys::new()
        .bind("create", Some("Shift+n"))
        .bind("theme", None)
        .badges(false),
)
```

`.enabled(false)` turns off shortcuts and badges. Rebindable: `help`, `search`,
`global_search`, `create`, `edit`, `save`, `save_alternate`, `theme`, `next_record` and
`previous_record`. Chords use lowercase letters, digits, `/`, `?` or modified `Enter`;
write modifiers as `Mod+`, `Alt+`, or `Shift+` with a letter. `mount` refuses unknown
actions, invalid chords and conflicts with other bindings or menu prefixes.

### What the panel remembers

The browser keeps how the panel looks, nothing about your data:

- the sidebar width and whether it's collapsed to icons;
- which menu groups are folded (the current page's stays open, and a
  [collapsed](#menu) one stays so until opened);
- the last tab on each resource's forms and pages.

An action's notice ("Repriced 1") stays until you leave the page. To dismiss it
automatically:

```rust
ActiveAdmin::new("Shop")
    .notice_timeout(Duration::from_secs(5))
```

`mount` refuses a timeout of zero.

## Pages and components

### Your own pages

For a report or tool that isn't a table, add a page. Your server code loads the data:

```rust
use serde_json::json;
use activeadmin::Page;

ActiveAdmin::new("My App")
    .page(
        Page::new("sales", "Sales report")
            .icon("chart")
            .load(|request| async move {
                let year = request.params.get("year").cloned();
                sales_in(&request.ctx, year).await.map_err(|e| e.to_string())
            }),
    )
    .script(include_str!("admin.js"))
```

and your JavaScript draws it, under the same key:

```js
// admin.js
activeadmin.page('sales', {
  render(el, data, { reload }) {
    const total = document.createElement('p');
    total.textContent = `Total: ${data.total}`;
    const lastYear = document.createElement('button');
    lastYear.className = 'btn';
    lastYear.textContent = '2025';
    // Loads again, with these as `request.params`.
    lastYear.onclick = () => reload({ year: '2025' });
    el.append(total, lastYear);
  },
});
```

`render` may return a function, called before the page is redrawn or left. Use
`textContent`, not `innerHTML`: your data may hold what users typed.

**Everyone in the panel sees every page.** A page runs your queries, so resource
permissions don't apply by themselves. Limit it with
`.authorize(|ctx, user_pid| async move { ... })`. `.group("Shop")` puts it under a menu
heading, and `pages.sales` in a locale file translates its name.

### Your own components

Draw a field your way, with no build step:

```rust
// In the resource. The default matches what the slider starts at.
Field::number("rating").component("stars").default(3)

ActiveAdmin::new("My App").script(include_str!("admin.js"))
```

```js
// admin.js
activeadmin.field('stars', {
  // In the list and on the record's page.
  show(el, value) {
    el.textContent = '★'.repeat(value);
  },
  // In the form. Call `onChange` with the new value.
  edit(el, value, onChange, { id }) {
    const input = document.createElement('input');
    input.id = id;
    input.type = 'range';
    input.min = 1;
    input.max = 5;
    input.value = value ?? 3;
    input.oninput = () => onChange(Number(input.value));
    el.append(input);
  },
});
```

Leave out `show` or `edit` to keep the built-in one. The field's kind still decides what
may be saved, and the server checks a `number` as before. A `json` field's value is its
text while edited.

Both get a last argument with `field`. In `edit`, put its `id` on the input so the label
works in a dialog. `show` also gets the whole `record`. Use `textContent`, not
`innerHTML`. **The script is public**, so keep secrets out.

### Slots

Add your own content beside a list, record page or form, without replacing it:

```rust
use activeadmin::Slot;

Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
    .slot(Slot::ShowAfterFields, "product-chart")
    .slot(Slot::IndexBefore, "product-chart")
```

```js
activeadmin.slot('product-chart', {
  render(el, subject, info) {
    // On a list, subject is { rows, page, total, total_pages, more }.
    // On a record page or a form, subject is the record.
    el.textContent = info.place === 'index_before' ? `${subject.total} products` : subject.name;
  },
});
```

The places are `IndexBefore` and `IndexAfter` (the resource's own list, not related
ones), `ShowBeforeFields`, `ShowAfterFields`, `FormBeforeFields` and `FormAfterFields`.
Blocks show in declaration order. Avo's slots can also wrap or replace a region; these
only add.

- A form slot sees the record the form opened with; typing doesn't redraw it. Lists and
  record pages redraw when data changes.
- `render` may return a function, called before redraw or leaving. Use `textContent`.
- Keys are letters, digits, `-` and `_`. One key may be used in several places, since it
  names one script.
- `mount` refuses the same key twice in one place, a list slot on a singleton, and a slot
  without [`ActiveAdmin::script`](#your-own-pages).
- A missing or throwing script shows the `errors.slot_failed` message.

### Embedded tables

Put a resource list inside a page of your app:

```rust
ActiveAdmin::new("App")
    .embed_route("/embed")
    .embed_ancestors(&["'self'", "https://shop.example"])
```

```html
<iframe src="/admin/embed/products?f.status=draft" title="Draft products"></iframe>
```

The list shows without sidebar or header, and records open under `/admin/embed`. Sign-in,
`authorize`, `rows` and history apply, and the API stays at `/admin/api`.

Other pages still send `X-Frame-Options: DENY` and, with a strict policy,
`frame-ancestors 'none'`. Embed pages drop `X-Frame-Options` and send your
`frame-ancestors`, or only `'self'` without `embed_ancestors`.

`mount` refuses a path that isn't one segment, a name the panel uses (`api`, `status` or
anything starting with `_`), a resource name, `embed_ancestors` without `embed_route`,
`*`, and sources other than `'self'`, `'none'` or an origin.

Sign-in is kept in the browser's storage. If your app is on another site, browsers give
the frame its own, so people sign in again inside it.

### Resource page controls

Choose which buttons appear and in what order:

```rust,ignore
products::resource()
    .show_controls(|c| c.back().edit().action("publish")
        .group("More", |g| g.link("Storefront", "/shop")))
    .index_controls(|c| c.create().export().actions())
    .edit_controls(|c| c.save().cancel())
```

| Toolbar | For | Offers |
|---|---|---|
| `show_controls` | Record page | `back`, `edit`, `delete`, `duplicate`, `public_page`, `editor`, `trash_actions`, `actions` |
| `index_controls` | List header | `create`, `export`, `trash`, `views`, `columns`, `layouts`, `editor`, `actions` |
| `edit_controls` | Edit and New pages | `save`, `cancel`, `publish`, `save_another` |

Omitted controls are hidden, an empty declaration hides the toolbar, and pages without one
keep the usual layout.

- `action` takes an action key: standalone on the list, a record action on Show or Edit.
  New has no record yet. `actions` offers the remaining eligible ones.
- `group` holds links and named actions. Translate labels with `menu.<label>`.
- `.visible(|ctx, pid| async move { ... })` after a control limits it by viewer.
  Permissions still apply to everything.

`mount` refuses repeated controls, invalid links, nested or empty groups, and controls or
actions the toolbar doesn't offer.

### Messages above a page

Show a note above the whole panel or one resource, as `info`, `success`, `warning` or
`error`:

```rust
ActiveAdmin::new("Shop")
    .callout(Callout::info("Maintenance on Sunday 02:00").dismissible())
    .resource(
        orders::resource()
            .callout(
                Callout::warning("Payments are slow today")
                    .link("Status page", "https://status.example.com")
                    .dismissible(),
            )
            .callout(
                Callout::error("This order is blocked")
                    .only_when(|order| order["status"] == "blocked"),
            ),
    )
```

A resource's callout shows above its list, and above its records' pages if bound to
records.

| Call | Effect |
|---|---|
| `link(label, url)` | A path on this site (`/admin/...`) or an `https://` address, so it can't run script. |
| `dismissible()` | Adds a close button, remembered per resource until the words, tone or link change. |
| `authorize(\|ctx, pid\| async { .. })` | Sent only to users it allows. A resource's callouts also go only to readers of the resource. |
| `only_when(\|record\| ..)` | Resource only: shows on matching records' page and edit form, not the list or create. `rows` is respected. |

Write the words in your users' language, as plain text. `mount` refuses a callout without
words, an unsafe or unlabelled link, and `only_when` on the whole panel.

## Accounts and setup

### Account profiles and staff roles

Show the user's name and avatar in the header's account menu:

```rust,ignore
use activeadmin::{ActiveAdmin, MenuBar, MenuTarget, Profile, StaffRole};

ActiveAdmin::new("Shop")
    .user_profile(|app, pid| async move {
        let person = users::find_by_pid(&app.db, &pid).await?;
        Some(Profile { name: person.name, avatar: person.avatar_url })
    })
    .profile_menu(MenuBar::new().link("Edit profile", "/account", MenuTarget::Here))
    .staff_role(|app, pid| async move {
        match users::staff_role(&app.db, &pid).await {
            Some("developer") => Some(StaffRole::Developer),
            Some("admin") => Some(StaffRole::Admin),
            _ => None,
        }
    })
```

Both lookups get the mount context and PID, on tenant panels too. Without a profile or
name, the panel uses `user_name`, then a translated label. The avatar is a same-origin
absolute path or HTTP(S) URL; initials show if it fails. With a strict CSP, allow the host
in `img-src`. The menu also holds language, two-step setup and sign-out as configured.

A staff role labels the user. Both roles can open
[Configuration status](#configuration-status) after authorization, unless you declare a
`status_page` rule, which then decides. A developer also sees the environment and database
backend. Record and resource permissions are unaffected.

### Configuration status

Give developers a page showing how the panel is set up:

```rust
ActiveAdmin::new("Shop").status_page(|ctx, pid| async move {
    is_developer(&ctx, &pid).await
})
```

Allowed viewers, who must also pass `ActiveAdmin::authorize`, open **Configuration
status** from the menu or `/admin/status`. It shows:

- the ActiveAdmin version;
- the Loco storage category, without values (if you replace the driver at runtime, check
  that in your app);
- history setup and configuration warnings;
- resource links you may read, leaving out those whose row rule is `Rows::None`;
- a **Security overview**: whether resources without a rule are closed (they are unless
  `open_by_default`), whether `ActiveAdmin::csp` is set, and whether a rich-text field you
  can see allows public pictures.

It only reads configuration metadata.
[Database roles](permissions.md#roles-in-the-database) deny unless granted and have their
own configuration. Review permissions, row rules, storage isolation and HTTPS with the
[production checklist](../README.md#before-deploying-to-production).

With `status_page` or `staff_role`, the panel owns the `status` path, so `mount` rejects a
resource with that name.
