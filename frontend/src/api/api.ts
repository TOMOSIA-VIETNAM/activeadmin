import { apiPath } from '../lib/panelPath.ts';
import type { Job } from '../lib/jobProgress';
import type { Display } from '../lib/display';
import { chosenLocale, t } from '../lib/i18n';
import type { HotkeyConfig } from '../lib/hotkeys';
import { clearTenant, tenantApi } from './tenant';

export type Step = { at: number; label: string };
/** A slider's ends and how far it moves at a time. */
export type FieldSlider = { min: number; max: number; step?: number };
export type FieldBar = { full: number; steps?: Step[]; suffix?: string; tone?: Tone; step?: number };
export type Tone = 'neutral' | 'info' | 'success' | 'warning' | 'danger';
/** What a value of a `status` field says: still going, done, went wrong, or none of those. */
export type State = 'loading' | 'success' | 'failed' | 'neutral';
export type Kind = 'blocks' | 'text' | 'textarea' | 'number' | 'money' | 'boolean' | 'select' | 'multi_select' | 'datetime' | 'stamp' | 'color' | 'belongs_to' | 'computed' | 'date' | 'time' | 'tags' | 'email' | 'password' | 'json' | 'many_to_many' | 'file' | 'files' | 'rich_text' | 'code' | 'markdown' | 'key_value' | 'repeater' | 'aggregate' | 'preview' | 'status' | 'range' | 'stars' | 'external_image' | 'gravatar' | 'country' | 'boolean_group' | 'checkbox_list' | 'heading' | 'hidden' | 'record_link' | 'location' | 'area' | 'array' | 'belongs_to_any';

export type Field = {
  /** A `rich_text` field that pictures can be put into. */
  pictures: boolean;
  /** What a `file` field takes: types and extensions. */
  accept?: string[];
  /** What this user may not do with the field's files. */
  denied_files?: ('upload' | 'download' | 'delete')[];
  /** Pictures are cropped in the browser before they're uploaded. */
  image_editor?: boolean;
  /** `width:height`. */
  aspect_ratio?: string;
  /** The column a file field's focal point is kept in. */
  focal_point?: string;
  /** The file field whose focal point this one holds. */
  focal_of?: string;
  /** The biggest file a `file` field takes, in bytes, if it says. */
  max_size?: number;
  direct_upload?: boolean;
  key: string;
  label: string;
  kind: Kind;
  association_table?: boolean;
  /** `group` is the heading a choice is listed under. */
  options: { value: string; label: string; group?: string }[];
  /** A `select` shown as radio buttons. */
  radio?: boolean;
  /** The colors the app gave its choices. */
  tones?: Record<string, Tone>;
  toggle?: boolean;
  protocol?: 'mailto' | 'tel';
  rows?: number;
  /** What a `code` field is written in. */
  language?: string;
  /** The only keys a `key_value` field has. */
  fixed_keys?: string[];
  /** The fields of each item of a `repeater`, or the types of block of `blocks`, each with its own. */
  items?: Field[];
  /** The item field whose value heads an item. */
  item_title?: string;
  /** The picture of a type of block. */
  icon?: string;
  /** What a `key_value` field heads its columns. */
  key_label?: string;
  value_label?: string;
  /** Set on a number shown as a bar. */
  bar?: FieldBar;
  add_label?: string;
  remove_label?: string;
  /** What to show in the empty value of a fixed key. */
  row_hints?: Record<string, string>;
  revealable?: boolean;
  /** A `datetime` told as how long ago. */
  relative?: boolean;
  /** The app works out the choices, so a form asks for them again. */
  dynamic?: boolean;
  /** The fields its choices follow. */
  depends_on?: string[];
  derivation?: { source: string };
  /** A button beside the input that asks the app for a value. */
  field_action?: { key: string; label: string };
  /** A number or range picked on a slider. */
  slider?: FieldSlider;
  /** A translatable field's languages, the first the default. */
  translations?: string[];
  /** What `tags` offer while typing, and whether nothing else is taken. */
  suggestions?: string[];
  only_suggestions?: boolean;
  /** The currency of `money`, or the field of the record that says it. */
  currency?: string;
  currency_in?: string;
  decimals?: Record<string, number>;
  target: { resource: string; display: string } | null;
  required: boolean;
  readonly: boolean;
  sortable: boolean;
  searchable: boolean;
  searchable_individually?: boolean;
  /** A many-to-many picked from Available and Chosen lists. */
  dual_list?: boolean;
  filterable: boolean;
  /** Its filter shows how many rows each choice would leave. */
  facets?: boolean;
  /** Whether its filter takes several options, separated by commas. */
  filter_many: boolean;
  filter_when?: FilterWhen;
  /** What its filter is set to when the list opens. */
  filter_default: string | null;
  on_index: boolean;
  stars_max?: number;
  image_size?: { width: number; height: number; radius: number };
  avatar?: { size: number; rounded: boolean; fallback: string | null };
  country?: { display_code: boolean; include_blank: boolean | null };
  heading_html?: string;
  open_in_new_tab?: boolean;
  static_map_url?: string;
  area_tiles?: { url: string; attribution: string };
  reference?: { targets: { resource: string; display: string; label: string }[] };
  array?: { columns: { key: string; label: string }[]; rows_per_page: number };
  checkbox_list?: { searchable?: boolean; details: Record<string, { description?: string; image?: string }> };
  align?: 'left' | 'center' | 'right';
  index_class?: string;
  index_data?: Record<string, string>;
  summaries?: Summary[];
  summarizable?: boolean;
  link_to_record?: boolean;
  can_create?: boolean;
  field_order?: 'computed' | 'display';
  copyable?: boolean;
  visible_from?: 'sm' | 'md' | 'lg' | 'xl' | 'two_xl';
  /** Each user may hide this column of the list. */
  toggleable?: boolean;
  /** Hidden in the list until a user turns it on. */
  hidden_by_default?: boolean;
  on_show: boolean;
  on_form: boolean;
  /** Changed right in the list. */
  inline_editable: boolean;
  help: string | null;
  null_values?: string[];
  help_html?: string;
  tooltip?: string;
  label_help?: string;
  autofocus?: boolean;
  autocomplete?: string;
  placeholder: string | null;
  date_format?: string;
  date_picker?: {
    min_date: string | null;
    max_date: string | null;
    disabled_dates: string[];
    first_day_of_week: number | null;
  };
  select_blank?: boolean;
  select_blank_label?: string;
  select_display_value?: boolean;
  nil_as_indeterminate?: boolean;
  as_html?: boolean;
  default: unknown;
  width?: 'full' | 'two_thirds' | 'half' | 'third';
  /** The label goes above the field; `false` keeps it beside, whatever its neighbours do. */
  stacked?: boolean;
  /** Index into the resource's sections. */
  section: number | null;
  /** Index into the resource's field cards. */
  card?: number;
  /** Drawn by the app's own script, registered under this name. */
  component: string | null;
  /** For a `status` field: the state each value stands for. */
  states?: Record<string, State>;
  /** For a count or sum: what it's over, and where it leads. */
  /** A column of the record this `belongs_to` field points at: it's saved there, so a new record has nothing to set. */
  through?: { key: string; column: string };
  tally?: { resource: string; key: string; to: 'list' | 'record' | null };
};

type SaveDestination = 'index' | 'show' | 'edit' | { path: string };

/** What an association rule still allows. Missing means the child resource decides. */
export type AssociationAccess = {
  create: boolean;
  attach: boolean;
  detach: boolean;
  destroy: boolean;
};

export type HasMany = {
  resource: string;
  key: string;
  lazy?: boolean;
  expandable_on_index?: boolean;
  attachable?: boolean;
  nested?: { limit: number };
  can?: AssociationAccess;
};
export type ActionParent = { resource: string; id: Id; key: string };
export type CustomAction = {
  association?: Pick<ActionParent, 'resource' | 'key'>;
  icon?: string;
  group?: number;
  /** Runs on no record; its button is at the top of the list. */
  standalone?: boolean;
  key: string;
  label: string;
  confirm: boolean;
  fields: Field[];
  /** Hard to undo, so its buttons are red. */
  destructive?: boolean;
  /** What has to be typed to run it. */
  confirm_text?: string;
  /** What running it will do. */
  description?: string;
  /** What the button that runs it is called, if not by its own name. */
  confirm_label?: string;
  /** Queued, and run in the background. */
  background?: boolean;
  wide?: boolean;
  closes_on_backdrop?: boolean;
  /** The one page it has a button on; both if not given. */
  view?: 'index' | 'show';
};
/** A filter the app wrote. Without choices, the user types the value. */
export type CustomFilter = {
  key: string;
  label: string;
  icon?: string;
  choices: { value: string; label: string }[] | null;
  /** Whether several of them may be picked. */
  many: boolean;
  default: string | null;
  /** Shown only while the filter `key` holds one of `values`. */
  when: FilterWhen | null;
};
/** What a filter waits on before it is shown. */
export type FilterWhen = { key: string; values: string[] };
/** A box of words above a page. */
export type Callout = {
  id: string;
  tone: Tone;
  text: string;
  link: { label: string; url: string } | null;
  dismissible: boolean;
  /** Only for the records it holds for, which say so in `_callouts`. */
  on_record: boolean;
};
export type PageControl =
  | { kind: 'builtin'; key: string }
  | { kind: 'link'; label: string; href: string }
  | { kind: 'action'; key: string }
  | { kind: 'group'; label: string; items: PageControl[] };

export type Resource = {
  calendar?: boolean;
  color?: string | null;
  hotkey?: string | null;
  comments?: boolean;
  impersonate?: boolean;
  importable?: boolean;
  kanban?: { field: string; movable: boolean };
  tree?: { parent: string; movable: boolean; ordered: boolean; default: boolean };
  show_controls?: PageControl[];
  index_controls?: PageControl[];
  edit_controls?: PageControl[];
  /** The local source link when enabled in Loco development mode. */
  editor_url?: string | null;
  description?: string | null;
  click_row_to_view?: boolean;
  split_view?: { default: boolean };
  timeline?: { field: string; kind: 'date' | 'datetime' };
  expand_row?: boolean;
  callouts: Callout[];
  /** What an empty list says, in place of the usual words. */
  /** Filters apply on pressing Apply, not at each change. */
  defer_filters: boolean;
  /** Whether the search box has anything to ask. */
  searches: boolean;
  /** Whether a search puts the best match first, until a column is sorted by. */
  ranked: boolean;
  /** A person can add conditions on the filterable fields. */
  dynamic_filters: boolean;
  refresh_every_ms?: number | null;
  empty_state: { title: string; text: string | null } | null;
  /** Whether the menu lists it. */
  in_menu: boolean;
  name: string;
  label: string;
  /** The menu heading it sits under. */
  group: string | null;
  icon: string | null;
  fields: Field[];
  /** App-drawn content beside this resource's pages. Absent when there is none. */
  slots?: { place: string; key: string }[];
  confirm_on_save?: boolean;
  /** Which fields go on each card on a phone, in display order. */
  mobile_card?: string[] | null;
  grid?: { default: boolean } | null;
  map?: { default: boolean } | null;
  custom_views?: { items: { key: string; label: string }[]; default: string | null };
  row_controls?: { placement: 'left' | 'right'; floating: boolean; on_hover: boolean };
  row_actions?: string[];
  /** Panels and tabs that group the fields. */
  sections: ({ label: string; tab: boolean; side: boolean; step?: boolean; start?: boolean; key?: string; description?: string; loading?: 'lazy' | 'manual' } | null)[];
  section_nav?: boolean;
  /** The titles of cards that fields sit in, inside a section. */
  field_cards?: ({ label: string; description: string | null } | null)[];
  /** How many sections go above the page's heading. */
  header_after?: number;
  has_many: HasMany[];
  nested_in?: { resource: string; key: string } | null;
  has_one?: HasMany[];
  after_create?: SaveDestination | null;
  after_update?: SaveDestination | null;
  scopes: { key: string; label: string; columns?: string[] }[];
  /** The tab the list opens on, if not "All". */
  default_scope: string | null;
  without_all: boolean;
  filters: CustomFilter[];
  /** Whether the list can be downloaded as CSV. */
  exportable: boolean;
  /** It has one record, opened on its form, and no list. */
  singleton?: boolean;
  /** Lists may be saved under a name here; `share` says whether this user may share them. */
  views?: { share: boolean };
  /** The date field a list can be narrowed by, year then month then day. */
  date_hierarchy?: string;
  /** Versions of a record are kept, to compare and go back to. */
  versions?: boolean;
  /** Records are drafts until published: the status column, and whether this user may publish. */
  drafts?: { status: string; can_publish: boolean };
  /** Records can be locked while they are edited, for this many seconds without a sign of life. */
  lock_seconds?: number;
  /** The Edit form saves these fields by itself, this many milliseconds after the last change. */
  autosave?: { after: number; fields: string[] };
  /** Each user may put the columns of the list in their own order. */
  reorderable_columns?: boolean;
  /** Integer field this user can use to reorder records. */
  position?: string;
  /** What an export offers, for a resource that can be exported. */
  export: { formats: ('csv' | 'json' | 'xlsx')[]; columns: { key: string; label: string }[] } | null;
  /** The order the list starts in. */
  sort: { key: string; descending: boolean }[];
  per_page: number;
  /** Whether the next page loads as the end of the table is reached. */
  infinite_scroll?: boolean;
  /** Columns a user can group the table by, and the one it starts grouped by. */
  group_by?: string[];
  default_group?: string | null;
  density?: Density;
  page_sizes: number[];
  /** Whether records show who changed them. */
  history: boolean;
  /** Whether deleting moves records to a trash. */
  trash: boolean;
  /** Seconds a delete can be undone for, or null if it can't. */
  undo_seconds: number | null;
  /** The fields this user may change on many records at once. */
  bulk: string[];
  /** The fields a copy of a record starts with; `null` if it can't be copied. */
  duplicate: string[] | null;
  /** The fields a link may fill on a new record. */
  prefill: string[];
  /** The custom actions this user may run. */
  actions: CustomAction[];
  /** What the signed-in user may do besides reading. */
  can: { create: boolean; update: boolean; delete: boolean };
};
/** A page of the app's own. */
export type BreadcrumbLink = { label: string; href: string };
export type Page = {
  key: string;
  label: string;
  group: string | null;
  icon: string | null;
  breadcrumbs?: BreadcrumbLink[];
  parent?: string;
  form?: boolean;
  navigation?: boolean;
};
/** A dashboard besides the front page. */
export type PanelDashboard = { key: string; label: string; description: string | null; group: string | null; icon: string | null };
/** One declared sidebar entry: a heading's item, a nested group, or a link on its own. */
export type MenuRef = {
  resource?: string; page?: string; dashboard?: string; label?: string; href?: string; external?: boolean;
  icon?: string | null; color?: Tone; hotkey?: string; action?: string; slot?: string;
  group?: boolean; key?: string; collapsed?: boolean; items?: MenuRef[];
};
export type MenuSection = { key: string; label: string; icon?: string | null; collapsed?: boolean; items: MenuRef[] };
export type MenuNode = MenuSection | MenuRef;
export type PanelLayout = {
  sidebar: { width: number; min_width: number; max_width: number; resizable: boolean };
  container_width: 'sm' | 'md' | 'lg' | 'full';
  back_to_top: number | null;
};
export type Cluster = { key: string; label: string; resources: string[] };
export type Meta = { clusters?: Cluster[]; notifications?: boolean; assistant?: { resources: string[] }; layout: PanelLayout; hotkeys?: HotkeyConfig; title: string; callouts: Callout[]; notice_timeout: number | null; display?: Display; home: string | null; user: string | null; user_avatar?: string | null; staff_role?: 'admin' | 'developer' | null; /** Present when the app has two-step sign-in. */ /** Whether this user may set the roles. */ roles?: boolean; status_page?: boolean; /** Whether this user may open the audit log. */ audit_log?: boolean; /** Whether this user may see the webhook deliveries. */ webhook_log?: boolean; mfa?: { enabled: boolean; required: boolean } | null; impersonating?: { pid: string; name: string } | null; resources: Resource[]; pages: Page[]; dashboards?: PanelDashboard[]; dashboard: boolean; search: boolean; breadcrumbs?: BreadcrumbLink[] | null; menu?: MenuNode[]; menu_extension?: MenuNode[]; profile?: MenuRef[]; header?: MenuRef[] };
export type Bar = { label: string; value: number };
export type Density = 'tight' | 'normal' | 'relaxed';
type RecordCard = { empty: string; density: Density };
export type CardCell = string | number | boolean | null;
export type TableCard = RecordCard & {
  resource: string | null;
  headers: string[];
  rows: { cells: CardCell[]; record: Id | null }[];
};
export type ListCard = RecordCard & { resource: string; fields: string[]; rows: Row[] };
export type MetricDisplay = {
  prefix: string | null;
  suffix: string | null;
  format: { style: 'compact' } | { style: 'decimal'; digits: number } | null;
  trend: { change: number | null } | null;
};
export type Chart = {
  kind: 'line' | 'area' | 'column' | 'stacked' | 'pie' | 'donut';
  labels: string[];
  series: { label: string; values: (number | null)[] }[];
};
export type RecentAction = {
  key: Id;
  record: Id;
  title: string | null;
  resource: string;
  resource_label: string;
  action: string;
  label: string | null;
  at: string;
};
export type Card = {
  key: string;
  label: string;
  divider?: string;
  size?: { cols: number; rows: number };
  display_header?: boolean;
  pending?: boolean;
  wide?: boolean;
  refresh_ms?: number;
  refresh_button?: boolean;
  range?: string;
  ranges?: { key: string; label: string }[];
  error?: string;
  data?:
    | { value: unknown; display?: MetricDisplay }
    | { custom: { component: string; value: unknown } }
    | { bars: Bar[] }
    | { table: TableCard }
    | { list: ListCard }
    | { chart: Chart; colors?: Record<string, Tone>; empty: string }
    | { recent_actions: RecentAction[]; empty: string };
};
export type DiscreetItem =
  | { kind: 'id' }
  | { kind: 'timestamps'; values: { key: 'created_at' | 'updated_at'; value: string }[] }
  | { kind: 'link'; key: string; label: string; url: string; icon: string | null };

/** A record's primary key: a number, or a UUID as text. */
export type Id = number | string;
export type RecordImage = string | { field: string; path: string; position?: string };

export type Row = {
  /** The readable typed resource for this record and its rendered associations. */
  _record_resource?: string;
  _association_resources?: Record<string, Record<string, string>>;
  _tone?: Tone;
  _images?: { avatar?: RecordImage; cover?: RecordImage };
  _grid?: { title: string; body?: string | null; cover?: string | null; badge?: string | null };
  _kanban?: Row['_grid'];
  _map?: { point: [number, number]; label?: string | null };
  _public_url?: string;
  id: Id;
  /** A name per foreign key; a list of them for a many-to-many. */
  _labels?: Record<string, string | string[]>;
  /** Values as the app words them, by field. */
  _formatted?: Record<string, string>;
  /** What to call the record, if its resource names a column for that. */
  _title?: unknown;
  /** Which version this is, if its resource notices edit conflicts. */
  _version?: unknown;
  _discreet?: DiscreetItem[];
  /** The callouts that hold for this record. */
  _callouts?: string[];
  _cards?: Card[];
  /** What the user may do with this record, if that differs between records. */
  _can?: { update: boolean; delete: boolean; restore?: boolean; actions: string[]; impersonate?: boolean };
  /** Fields that can't be changed on this record. */
  _locked?: string[];
  /** Fields that don't apply to this record. */
  _hidden?: string[];
  /** Fields left off its page for having no value. */
  _blank?: string[];
  /** Visibility and badge counts for the record's configured sections. */
  _sections?: Record<number, { hidden?: boolean; badge?: number }>;
  /** Set on a record that's in the trash. */
  _trashed?: boolean;
  /** On a record's page, for a resource with drafts: whether it is published. */
  _published?: boolean;
  /** Who is editing the record, if someone else is. */
  _held_by?: string;
} & Record<string, unknown>;
/** `depth` is how far down its tree a record is, when choices come as one. */
export type Choice = { id: Id; label: string; group?: string; depth?: number };
export type Summary = 'sum' | 'avg' | 'count' | 'min' | 'max';
export type ListSummaries = Record<string, Partial<Record<Summary, { page: number | null; all: number | null }>>>;

export type List = {
  summaries?: ListSummaries;
  rows: Row[];
  /** `null`, as is `total_pages`, on a list that isn't counted. */
  total: number | null;
  page: number;
  total_pages: number | null;
  /** On a list paged by cursor: where the pages next to this one start. */
  cursors?: { next: string | null; previous: string | null };
  /** Whether there is a next page. */
  more: boolean;
  /** Rows per tab, by scope; "All" is under ''. */
  scope_counts?: Record<string, number>;
  cards?: Card[];
};

const TOKEN = 'station_token';
const PROOF = 'station_mfa';
const ORIGINAL = 'station_impersonator_token';
const ORIGINAL_PROOF = 'station_impersonator_mfa';
let hostSession = false;
export const session = {
  useHost: () => { hostSession = true; },
  get: () => localStorage.getItem(TOKEN),
  set: (token: string) => localStorage.setItem(TOKEN, token),
  /** What the server gave for the second step of this sign-in. */
  proof: () => localStorage.getItem(PROOF),
  setProof: (proof: string) => localStorage.setItem(PROOF, proof),
  beginImpersonation: (token: string) => {
    const current = localStorage.getItem(TOKEN);
    if (current) localStorage.setItem(ORIGINAL, current);
    const proof = localStorage.getItem(PROOF);
    if (proof) localStorage.setItem(ORIGINAL_PROOF, proof);
    localStorage.removeItem(PROOF);
    localStorage.setItem(TOKEN, token);
  },
  endImpersonation: () => {
    const original = localStorage.getItem(ORIGINAL);
    const proof = localStorage.getItem(ORIGINAL_PROOF);
    localStorage.removeItem(ORIGINAL);
    localStorage.removeItem(ORIGINAL_PROOF);
    if (original) localStorage.setItem(TOKEN, original);
    else localStorage.removeItem(TOKEN);
    if (proof) localStorage.setItem(PROOF, proof);
    else localStorage.removeItem(PROOF);
  },
  clear: () => {
    localStorage.removeItem(TOKEN);
    localStorage.removeItem(PROOF);
    localStorage.removeItem(ORIGINAL);
    localStorage.removeItem(ORIGINAL_PROOF);
    clearTenant();
  },
};

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
    /** Messages per field, for validation failures. */
    readonly fields: Record<string, string> = {},
    /** Signed in, but the second step is to be given (`verify`) or set up (`setup`). */
    readonly mfa?: 'verify' | 'setup',
    /** What the server sent, for an answer that says more than its message. */
    readonly body?: Record<string, unknown> | null,
  ) {
    super(message);
  }
}

/** `fetch` as the signed-in user, throwing an [`ApiError`] on failure. */
async function send(url: string, init: RequestInit, type: string): Promise<Response> {
  const token = session.get();
  const chosen = chosenLocale();
  return checked(await fetch(tenantApi(url), {
    ...init,
    ...(hostSession ? { mode: 'same-origin' } : {}),
    headers: {
      'Content-Type': type,
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
      ...(hostSession ? { 'X-Station-Request': '1' } : {}),
      ...(session.proof() ? { 'X-Mfa-Token': session.proof()! } : {}),
      ...(chosen ? { 'X-Locale': chosen } : {}),
    },
  }));
}

async function checked(res: Response): Promise<Response> {
  if (!res.ok) {
    const data = await res.json().catch(() => null);
    throw new ApiError(data?.message ?? `HTTP ${res.status}`, res.status, data?.errors, data?.mfa, data);
  }
  return res;
}

/** End the session through the host app. A successful response may be empty. */
export async function endHostSession(path: string): Promise<void> {
  await checked(await fetch(path, {
    method: 'POST',
    mode: 'same-origin',
    headers: { 'X-Station-Request': '1' },
  }));
}

/** `keepalive`: let the request finish though the page is closing. */
export async function request<T>(url: string, method = 'GET', body?: unknown, { keepalive = false, signal }: { keepalive?: boolean; signal?: AbortSignal } = {}): Promise<T> {
  const init = { method, body: body === undefined ? undefined : JSON.stringify(body), keepalive, signal };
  const res = await send(url, init, 'application/json');
  return res.status === 204 ? (undefined as T) : res.json();
}

/** Store a file, returning the path to save in the record. */
export async function upload(url: string, file: File): Promise<string> {
  const target = `${url}?${new URLSearchParams({ filename: file.name })}`;
  const res = await send(target, { method: 'POST', body: file }, 'application/octet-stream');
  return (await res.json()).path;
}

/** Transfer the body to storage and return the verified path for the form. */
export async function uploadDirect(url: string, file: File, record?: Id): Promise<string> {
  const scope = { record: record == null ? undefined : String(record) };
  const grant = await request<{ url: string; token: string; headers: [string, string][] }>(
    `${url}/direct`, 'POST', { ...scope, filename: file.name, size: file.size },
  );
  try {
    const response = await fetch(grant.url, {
      method: 'PUT', headers: grant.headers, body: file, mode: 'cors', credentials: 'omit', redirect: 'error',
      referrerPolicy: 'no-referrer',
    });
    if (!response.ok) throw new Error();
  } catch {
    throw new Error(t('direct_upload.failed'));
  }
  const verified = await request<{ path: string }>(`${url}/direct/complete`, 'POST', {
    ...scope, token: grant.token,
  });
  return verified.path;
}

export const blobOf = async (url: string) => (await send(url, {}, 'application/json')).blob();

/** Save a file to the user's computer. */
function save(blob: Blob, filename: string) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = filename;
  link.click();
  URL.revokeObjectURL(link.href);
}

/** Save what's at `url`. A plain link couldn't send the token. */
export async function download(url: string, filename: string) {
  save(await blobOf(url), filename);
}

/**
 * Download a list, or if it is too long for that, queue its export: the job
 * to follow, otherwise none.
 */
export async function downloadOrQueue(url: string, filename: string): Promise<Job | undefined> {
  const res = await send(url, {}, 'application/json');
  if (res.status === 202) return (await res.json()).job;
  save(await res.blob(), filename);
  return undefined;
}

export type ActionFeedback = {
  tone: 'success' | 'info' | 'warning' | 'error';
  message: string;
};
export type NoticeContent = string | ActionFeedback[];

/** What a custom action sends back. */
export type ActionDone = {
  message: string;
  feedback?: ActionFeedback[];
  /** A page to open next. */
  redirect?: string;
  /** A file to save, in base64. */
  download?: { name: string; data: string };
  /** Queued rather than run: the job to follow. */
  job?: Job;
  next?: { token: string; action: CustomAction; count: number };
};

/** Save a file sent inside a reply. */
export function saveSent({ name, data }: NonNullable<ActionDone['download']>) {
  const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
  save(new Blob([bytes], { type: 'application/octet-stream' }), name);
}

export const fileName = (path: string) => path.split('/').pop() ?? path;

/** An id short enough to read: a UUID's first part says which record it is. */
export const shortId = (id: Id) => (typeof id === 'string' && id.length === 36 ? id.slice(0, 8) : String(id));

/** The record's title, else `Products #12`. */
export const titleOf = (resource: Resource, id: Id, row?: Row) =>
  row?._title ? String(row._title) : `${resource.label} #${shortId(id)}`;

export const endpoint = (resource: Resource, id?: Id) =>
  apiPath(`resources/${resource.name}${id === undefined ? '' : `/${id}`}`);
