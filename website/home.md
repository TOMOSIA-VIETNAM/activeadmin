---
pageType: home
hero:
  badge: v0.2.1
  name: ActiveAdmin
  text: The admin panel, written in Rust.
  image:
    src: /images/dashboard-desktop.jpg
    alt: The dashboard of a shop admin built with ActiveAdmin
  tagline: Describe your tables. Get an admin at /admin. Works with Loco and axum.
  actions:
    - theme: brand
      text: Get started
      link: /getting-started
    - theme: alt
      text: Everything it can do
      link: /features
features:
  - title: Lists that work
    details: Search, filters, scopes with counts, sorting, editing in place, CSV import and export. See rows as a table, grid, kanban, calendar, tree or map.
    link: /lists
  - title: Forms that check themselves
    details: Validations, fields that react to each other, relations, uploads, rich text, image cropping, autosave and steps.
    link: /forms
  - title: Access you can reason about
    details: Roles, and rules per resource, record, row and field. A resource with no rule stays closed.
    link: /permissions
  - title: Open to your systems
    details: A REST API with OpenAPI, signed webhooks with retries, and an MCP server.
    link: /rest-api
  - title: Generators that read your model
    details: cargo activeadmin resource --all writes a resource file for each table.
    link: /generators
  - title: Tested like your app
    details: Mount the panel inside cargo test and check rules and actions for real.
    link: /testing
---
