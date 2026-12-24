export type Feature = { title: string; text: string; href: string };

export const FEATURES: Feature[] = [
  { title: "Search and filters", text: "Search, filters and scopes with counts, also across a related record's name.", href: "/lists#filters" },
  { title: "Many ways to see rows", text: "Table, grid, kanban, calendar, tree, timeline, split view and map.", href: "/lists#kanban-board" },
  { title: "CSV, XLSX and JSON", text: "Export a list, or import records from CSV with a preview.", href: "/lists#export" },
  { title: "Edit in place", text: "Change a value in the list. Change or delete many records at once.", href: "/actions" },
  { title: "Rich fields", text: "Money, tags, JSON, blocks, locations, areas, countries, avatars and star ratings.", href: "/fields" },
  { title: "Relations", text: "belongs_to, has_many, many-to-many, polymorphic and has-one, with quick creation.", href: "/relations" },
  { title: "Uploads and rich text", text: "Image cropping, direct uploads to object storage and a media library.", href: "/files-and-rich-text" },
  { title: "Steps and autosave", text: "Forms in steps, reactive fields, autosave and edit conflicts.", href: "/forms" },
  { title: "Permissions", text: "Per resource, record, row and field. Optional tenant isolation.", href: "/permissions" },
  { title: "Two-step sign-in", text: "A second factor, SSO, and signing in as someone else.", href: "/permissions#two-step-sign-in" },
  { title: "Trash and history", text: "Undo a delete and see who changed what and when.", href: "/records" },
  { title: "Comments and live updates", text: "Comments on records, and notices when someone else edits.", href: "/realtime" },
  { title: "Dashboards", text: "Metrics with period comparison, charts, tables and more than one dashboard.", href: "/customization#more-than-one-dashboard" },
  { title: "Themes and branding", text: "Light, dark and system modes, your logo and accent, keyboard shortcuts.", href: "/customization#appearance" },
  { title: "Languages", text: "Translate every label. Right-to-left layouts for Arabic and Hebrew.", href: "/languages" },
  { title: "REST API and OpenAPI", text: "Scoped bearer tokens, a record CLI and an OpenAPI document.", href: "/rest-api" },
  { title: "Webhooks", text: "Signed with Standard Webhooks, retried, with a delivery log.", href: "/webhooks" },
  { title: "MCP and assistant", text: "A scoped MCP server and an in-panel assistant for staff.", href: "/mcp" },
  { title: "Generators", text: "Resources, actions, filters, scopes and cards from the terminal.", href: "/generators" },
  { title: "Plugins", text: "Ship fields, pages, routes and translations in a crate.", href: "/plugins" },
];
