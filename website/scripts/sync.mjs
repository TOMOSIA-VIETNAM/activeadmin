// Copies ../docs into ./docs for Rspress and fixes what only works on GitHub:
// links that leave docs/ point at the repository instead, and README.md
// becomes the index page. The Markdown in ../docs stays the single source.
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, '../../docs');
const out = join(here, '../docs');
const repo = 'https://github.com/TOMOSIA-VIETNAM/activeadmin';

// What search results show under each page's title. Kept here, not in the
// Markdown, because GitHub would print front matter above the page.
const descriptions = {
  'getting-started': 'Add a Rust admin panel to a Loco or axum app: install ActiveAdmin, generate a resource from a SeaORM table and sign in at /admin.',
  'features': 'Everything the ActiveAdmin Rust admin panel does: lists, forms, relations, permissions, REST API and more.',
  'databases': 'The databases ActiveAdmin supports through SeaORM, and what to set up for each in your Rust admin panel.',
  'resources': 'Declare a resource to manage a SeaORM table in your Rust admin panel: columns, menu, scopes and behaviour.',
  'fields': 'Field types of the ActiveAdmin Rust admin panel, common options and field discovery from SeaORM columns.',
  'choice-fields': 'Selects, radio buttons, checkboxes, countries, states and tags in your Rust admin panel.',
  'value-fields': 'Number, money, date, code, image and location fields in your Rust admin panel.',
  'repeaters-and-blocks': 'Repeater and block fields: edit lists of items inside a record in your Rust admin panel.',
  'field-rules': 'Field validations, reactive fields and computed values in your Rust admin panel.',
  'relations': 'Show and edit belongs_to, has_many, many-to-many, has-one and polymorphic relations in a Rust admin panel.',
  'lists': 'Columns, row controls, editing in place and pagination for the lists of your Rust admin panel.',
  'search-and-filters': 'Search, filters, scopes, saved views and search engines for lists in your Rust admin panel.',
  'views': 'Grid, Kanban, calendar, tree, timeline, split and map views in your Rust admin panel.',
  'import-export': 'Export records and import them from CSV in your Rust admin panel.',
  'forms': 'Build admin forms in Rust: layout, validations, autosave and forms in steps.',
  'actions': 'Add custom actions, batch actions and action forms to records in your Rust admin panel.',
  'files-and-rich-text': 'File uploads, image cropping and rich text editing in the ActiveAdmin Rust admin panel.',
  'media-library': 'A library of reusable uploads in your Rust admin panel: search, preview and manage assets.',
  'permissions': 'Role-based access control in a Rust admin panel: who gets in, and what they may do with each resource and row.',
  'records': 'Hooks, trash, undo, history, versions and record comments in your Rust admin panel.',
  'realtime': 'Keep lists and records in your Rust admin panel up to date as other people change them.',
  'notifications': 'A persistent notification inbox with a bell in your Rust admin panel.',
  'rest-api': 'A REST API for the resources of your Rust admin panel, with tokens and the same permissions.',
  'webhooks': 'Send webhooks when records change in your Rust admin panel.',
  'mcp': 'Connect AI agents to your Rust admin panel through its MCP server.',
  'assistant': 'Add a read-only chat assistant to your Rust admin panel, answered by a model you call.',
  'dashboard': 'Metrics, charts and custom cards on the dashboard of your Rust admin panel.',
  'customization': 'Change the menu, theme, layout and pages of your Rust admin panel.',
  'parts': 'Build a Rust admin panel from reusable parts: shared settings, policies and resources as types.',
  'plugins': 'Write and use plugins that extend the ActiveAdmin Rust admin panel.',
  'languages': 'Translate your Rust admin panel and add languages.',
  'developer-tools': 'See a record as raw JSON and find undeclared columns, from inside your Rust admin panel.',
  'generators': 'CLI generators of cargo activeadmin: a Rust CRUD generator for resources and more.',
  'testing': 'Test the resources and permissions of your Rust admin panel.',
  'upgrading': 'Upgrade ActiveAdmin for Rust from one version to the next.',
};

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
cpSync(join(here, '../assets'), join(out, 'public'), { recursive: true });
cpSync(join(src, 'images'), join(out, 'images'), { recursive: true });

for (const name of readdirSync(src).filter((f) => f.endsWith('.md'))) {
  let text = readFileSync(join(src, name), 'utf8');
  // ](../CONVENTIONS.md) -> the file on GitHub. Folders go to tree/, files to blob/.
  text = text.replace(/\]\(\.\.\/([^)#\s]+)(#[^)\s]*)?\)/g, (_, path, hash = '') => {
    const kind = /\.[a-z]+$/i.test(path) ? 'blob' : 'tree';
    return `](${repo}/${kind}/main/${path}${hash})`;
  });
  // ```rust,ignore and similar: the highlighter knows only the language.
  text = text.replace(/^```([a-z0-9]+),[a-z_,]+$/gim, '```$1');
  if (name === 'README.md') {
    // The home page: hero and cards from home.md, then the table of pages.
    const home = readFileSync(join(here, '../home.md'), 'utf8');
    // The sidebar lists every page, so the table is not repeated.
    const version = readFileSync(join(here, '../../Cargo.toml'), 'utf8').match(/^version = "(.+)"$/m)[1];
    text = home.replace('{version}', version);
  } else {
    const description = descriptions[name.slice(0, -3)];
    if (description) text = `---\ndescription: ${JSON.stringify(description)}\n---\n\n${text}`;
  }
  const target = name === 'README.md' ? 'index.md' : name;
  writeFileSync(join(out, target), text);
}

// Sidebar: groups in the order a reader needs them.
const group = (label, items) => ({ type: 'section-header', label, items });
const groups = [
  ['Start', ['index', 'getting-started', 'features', 'databases']],
  ['Build the panel', ['resources', 'fields', 'choice-fields', 'value-fields', 'repeaters-and-blocks', 'field-rules', 'relations', 'forms', 'actions', 'files-and-rich-text', 'media-library']],
  ['Lists', ['lists', 'search-and-filters', 'views', 'import-export']],
  ['Access and records', ['permissions', 'records', 'realtime', 'notifications']],
  ['Connect', ['rest-api', 'webhooks', 'mcp', 'assistant']],
  ['Make it yours', ['dashboard', 'customization', 'parts', 'plugins', 'languages', 'developer-tools']],
  ['Tooling', ['generators', 'testing']],
  ['Reference', ['upgrading']],
];
const meta = [];
for (const [label, files] of groups) {
  meta.push({ type: 'section-header', label });
  for (const f of files) meta.push(f === 'index' ? { type: 'file', name: 'index', label: 'Introduction' } : f);
}
writeFileSync(join(out, '_meta.json'), JSON.stringify(meta, null, 2));
writeFileSync(
  join(out, '_nav.json'),
  JSON.stringify(
    [
      { text: 'Guide', link: '/getting-started', activeMatch: '^/(?!$)' },
      { text: 'Use cases', link: '/#use-cases' },
      { text: 'Roadmap', link: 'https://github.com/TOMOSIA-VIETNAM/activeadmin/blob/main/ROADMAP.md' },
      { text: 'crates.io', link: 'https://crates.io/crates/activeadmin' },
    ],
    null,
    2,
  ),
);
