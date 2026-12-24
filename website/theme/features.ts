export type Feature = { title: string; text: string; href: string };

export const FEATURES: Feature[] = [
  { title: "Lists that work", text: "Search, filters, scopes with counts, editing in place. Table, kanban, calendar, tree or map.", href: "/lists" },
  { title: "Forms that check themselves", text: "Validations, reactive fields, uploads, rich text, steps and autosave.", href: "/forms" },
  { title: "Access you can reason about", text: "Rules per resource, record, row and field. A resource with no rule stays closed.", href: "/permissions" },
  { title: "Dashboards", text: "Metrics with period comparison, charts and tables.", href: "/customization#more-than-one-dashboard" },
  { title: "Trash and history", text: "Undo a delete and see who changed what.", href: "/records" },
  { title: "REST API and webhooks", text: "Scoped tokens, OpenAPI, signed webhooks with retries.", href: "/rest-api" },
  { title: "Generators", text: "cargo activeadmin resource --all writes a file per table.", href: "/generators" },
  { title: "Tested like your app", text: "Mount the panel inside cargo test and check rules for real.", href: "/testing" },
];
