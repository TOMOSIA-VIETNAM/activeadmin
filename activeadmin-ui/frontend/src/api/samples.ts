// Written by `tests/panel/samples.rs`: what the server really sends, checked against the types by `tsc`.
import type { ActionDone, Card, Choice, Field, List, Meta, Row } from './api';
import type { Group } from '../app/GlobalSearch';
import type { Loaded } from '../features/dashboard/Dashboard';
import type { SavedView } from '../features/list/savedViews';
import type { Level } from '../features/list/tree';
import type { FacetCounts } from '../features/list/facets';
import type { Offered as AttachOffered } from '../features/list/AttachDialog';
import type { Result as BulkEditResult } from '../features/list/BulkEdit';
import type { Result as BulkDeleteResult } from '../features/list/BulkDelete';
import type { Offered as DateOffered } from '../features/list/DateHierarchy';
import type { Impact } from '../features/list/deleteImpact';
import type { Counts } from '../features/list/Distribution';
import type { Preview as ImportPreview } from '../features/list/ImportDialog';
import type { Result as CalendarResult } from '../features/list/ListCalendar';
import type { Preview as RecordPreview } from '../features/list/RecordPreview';
import type { Page as NoticePage } from '../features/notifications/Notifications';
import type { Page as PivotPage } from '../features/record/AssociationTable';
import type { Page as AuditPage } from '../features/record/AuditLog';
import type { Page as CommentPage } from '../features/record/Comments';
import type { Entry } from '../features/record/History';
import type { Taken } from '../features/record/useRecordLock';
import type { Version } from '../features/record/Versions';
import type { Locale } from '../lib/i18n';
import type { Configuration } from '../pages/StatusPage';

export const locale = {
  "appearance": {
    "locked": false,
    "logo": null,
    "logo_dark": null,
    "logo_mobile": null,
    "scheme": "light"
  },
  "auth": null,
  "direction": "ltr",
  "locale": "en",
  "locales": [
    {
      "code": "en",
      "name": "English"
    },
    {
      "code": "vi",
      "name": "Tiếng Việt"
    }
  ],
  "messages": {
    "dashboard.recent_actions": "My recent actions",
    "language.name": "English"
  },
  "tenancy": false,
  "title": "Samples"
} satisfies Locale;

export const status = {
  "history": true,
  "resources": [
    {
      "key": "products",
      "label": "Products"
    },
    {
      "key": "gadgets",
      "label": "Gadgets"
    },
    {
      "key": "categories",
      "label": "Categories"
    }
  ],
  "security": {
    "explicit_authorization": false,
    "panel_csp": false,
    "public_pictures": false
  },
  "storage": "default",
  "version": "fixed",
  "warnings": [
    "Upload fields are visible and Loco is using its default storage configuration. Check how the app provides storage.",
    "Open to everyone let into the panel, for lack of an authorize rule: Products, Gadgets, Categories"
  ]
} satisfies Configuration;

export const meta = {
  "audit_log": true,
  "breadcrumbs": [
    {
      "href": "/admin",
      "label": "Home"
    }
  ],
  "callouts": [
    {
      "dismissible": false,
      "id": "5644b1d1d4e7557f",
      "link": null,
      "on_record": false,
      "text": "Welcome",
      "tone": "info"
    }
  ],
  "clusters": [
    {
      "key": "catalog",
      "label": "Catalog",
      "resources": [
        "categories"
      ]
    }
  ],
  "dashboard": true,
  "dashboards": [
    {
      "description": "What was sold",
      "group": "Shop",
      "icon": "chart",
      "key": "sales",
      "label": "Sales"
    }
  ],
  "display": {
    "date_format": "%d/%m/%Y",
    "date_time_format": null,
    "timezone": "Asia/Ho_Chi_Minh"
  },
  "embed": "embed",
  "header": [
    {
      "external": false,
      "href": "/help",
      "icon": "info",
      "label": "Help"
    }
  ],
  "home": "products",
  "hotkeys": {
    "badges": true,
    "bindings": {
      "create": "n",
      "edit": "e",
      "global_search": "Mod+k",
      "help": "?",
      "next_record": "j",
      "previous_record": "k",
      "save": "Mod+Enter",
      "save_alternate": "Mod+s",
      "search": "/",
      "theme": "Shift+t"
    },
    "enabled": true
  },
  "impersonating": null,
  "layout": {
    "back_to_top": 400,
    "container_width": "lg",
    "sidebar": {
      "max_width": 480,
      "min_width": 160,
      "resizable": true,
      "width": 224
    }
  },
  "menu": [
    {
      "collapsed": true,
      "items": [
        {
          "color": "info",
          "hotkey": "g s",
          "icon": "box",
          "items": [
            {
              "external": false,
              "href": "/admin/products",
              "label": "All"
            }
          ],
          "resource": "products"
        },
        {
          "resource": "gadgets"
        },
        {
          "group": true,
          "items": [
            {
              "page": "reports"
            },
            {
              "dashboard": "sales"
            }
          ],
          "key": "More",
          "label": "More"
        },
        {
          "action": "sync",
          "resource": "products"
        }
      ],
      "key": "Shop",
      "label": "Shop"
    },
    {
      "external": true,
      "href": "https://example.com",
      "label": "Docs"
    }
  ],
  "mfa": null,
  "notice_timeout": 5000,
  "notifications": true,
  "pages": [
    {
      "breadcrumbs": [
        {
          "href": "/admin",
          "label": "Shop"
        }
      ],
      "group": "Shop",
      "icon": "chart",
      "key": "reports",
      "label": "Reports"
    },
    {
      "form": true,
      "group": null,
      "icon": null,
      "key": "invite",
      "label": "Invite"
    }
  ],
  "profile": [
    {
      "external": false,
      "href": "/account",
      "label": "Account"
    }
  ],
  "realtime": true,
  "resources": [
    {
      "actions": [
        {
          "confirm": true,
          "confirm_label": "Publish now",
          "description": "Shows the products in the shop",
          "fields": [],
          "icon": "check",
          "key": "publish",
          "label": "Publish"
        },
        {
          "confirm": true,
          "confirm_text": "PURGE",
          "destructive": true,
          "fields": [],
          "key": "purge",
          "label": "Purge"
        },
        {
          "confirm": false,
          "fields": [],
          "group": 1,
          "key": "sync",
          "label": "Sync",
          "standalone": true
        },
        {
          "closes_on_backdrop": true,
          "confirm": false,
          "fields": [
            {
              "component": null,
              "default": null,
              "filter_default": null,
              "filter_many": false,
              "filterable": false,
              "help": null,
              "inline_editable": false,
              "key": "reason",
              "kind": "text",
              "label": "Reason",
              "on_form": true,
              "on_index": true,
              "on_show": true,
              "options": [],
              "pictures": false,
              "placeholder": null,
              "readonly": false,
              "required": true,
              "searchable": false,
              "section": null,
              "sortable": false,
              "target": null,
              "virtual_input": false
            }
          ],
          "group": 1,
          "key": "ask",
          "label": "Ask",
          "wide": true
        }
      ],
      "after_create": null,
      "after_update": null,
      "autosave": {
        "after": 2000,
        "fields": [
          "name",
          "price",
          "status",
          "description",
          "category_id",
          "category_name",
          "tags"
        ]
      },
      "bulk": [
        "status"
      ],
      "callouts": [],
      "can": {
        "create": true,
        "delete": true,
        "update": true
      },
      "click_row_to_view": false,
      "comments": true,
      "confirm_on_save": false,
      "default_group": null,
      "default_scope": null,
      "defer_filters": false,
      "density": "normal",
      "duplicate": [
        "name",
        "price",
        "status",
        "description",
        "category_id",
        "category_name",
        "tags"
      ],
      "dynamic_filters": false,
      "editor_url": null,
      "empty_state": null,
      "expand_row": true,
      "export": {
        "columns": [
          {
            "key": "id",
            "label": "ID"
          },
          {
            "key": "name",
            "label": "Name"
          },
          {
            "key": "price",
            "label": "Price"
          },
          {
            "key": "status",
            "label": "Status"
          },
          {
            "key": "description",
            "label": "Description"
          },
          {
            "key": "category_id",
            "label": "Category"
          },
          {
            "key": "category_name",
            "label": "Category name"
          },
          {
            "key": "created_at",
            "label": "Created"
          },
          {
            "key": "tags",
            "label": "Tags"
          },
          {
            "key": "members",
            "label": "Members"
          }
        ],
        "formats": [
          "csv"
        ]
      },
      "exportable": true,
      "fields": [
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "preview",
          "kind": "preview",
          "label": "Preview",
          "on_form": false,
          "on_index": true,
          "on_show": false,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": true,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "copyable": true,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "name",
          "kind": "text",
          "label": "Name",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": true,
          "searchable": true,
          "section": null,
          "sortable": true,
          "target": null,
          "virtual_input": false
        },
        {
          "align": "right",
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": true,
          "key": "price",
          "kind": "number",
          "label": "Price",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": true,
          "searchable": false,
          "section": null,
          "sortable": true,
          "summaries": [
            "sum",
            "avg"
          ],
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "facets": true,
          "filter_default": null,
          "filter_many": true,
          "filterable": true,
          "help": null,
          "inline_editable": false,
          "key": "status",
          "kind": "select",
          "label": "Status",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [
            {
              "label": "Draft",
              "value": "draft"
            },
            {
              "label": "Published",
              "value": "published"
            }
          ],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": true,
          "searchable": false,
          "section": null,
          "sortable": true,
          "summarizable": true,
          "target": null,
          "tones": {
            "draft": "warning"
          },
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": "What the shop shows",
          "inline_editable": false,
          "key": "description",
          "kind": "textarea",
          "label": "Description",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": "Describe it",
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "can_create": true,
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": true,
          "help": null,
          "inline_editable": false,
          "key": "category_id",
          "kind": "belongs_to",
          "label": "Category",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "target": {
            "display": "name",
            "resource": "categories"
          },
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "category_name",
          "kind": "text",
          "label": "Category name",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "target": null,
          "through": {
            "column": "name",
            "key": "category_id"
          },
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "created_at",
          "kind": "datetime",
          "label": "Created",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": true,
          "relative": true,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": true,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "dual_list": true,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "tags",
          "kind": "many_to_many",
          "label": "Tags",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "target": {
            "display": "name",
            "resource": "categories"
          },
          "virtual_input": false
        },
        {
          "association_table": true,
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "members",
          "kind": "many_to_many",
          "label": "Members",
          "on_form": false,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "target": {
            "display": "name",
            "resource": "categories"
          },
          "virtual_input": false
        }
      ],
      "filters": [
        {
          "choices": [
            {
              "label": "All",
              "value": "all"
            }
          ],
          "default": null,
          "icon": "box",
          "key": "stock",
          "label": "Stock",
          "many": false,
          "when": null
        },
        {
          "choices": null,
          "default": null,
          "key": "like",
          "label": "Name like",
          "many": false,
          "when": null
        }
      ],
      "group": null,
      "group_by": [
        "status"
      ],
      "has_many": [],
      "has_one": [],
      "history": true,
      "icon": null,
      "importable": true,
      "in_menu": true,
      "infinite_scroll": false,
      "kanban": {
        "field": "status",
        "movable": true
      },
      "label": "Products",
      "lock_seconds": 300,
      "mobile_card": [
        "name",
        "price"
      ],
      "name": "products",
      "page_sizes": [
        20,
        50,
        100
      ],
      "per_page": 20,
      "prefill": [
        "name"
      ],
      "ranked": false,
      "refresh_every_ms": null,
      "reorderable_columns": true,
      "row_actions": [
        "publish"
      ],
      "row_controls": {
        "floating": true,
        "on_hover": false,
        "placement": "right"
      },
      "scopes": [
        {
          "columns": [
            "name",
            "price"
          ],
          "key": "drafts",
          "label": "Drafts"
        }
      ],
      "searches": true,
      "section_nav": false,
      "sections": [],
      "show_controls": [
        {
          "href": "/docs",
          "kind": "link",
          "label": "Docs"
        },
        {
          "items": [
            {
              "key": "publish",
              "kind": "action"
            }
          ],
          "kind": "group",
          "label": "More"
        }
      ],
      "singleton": false,
      "sort": [
        {
          "descending": true,
          "key": "id"
        }
      ],
      "split_view": {
        "default": false
      },
      "trash": false,
      "undo_seconds": null,
      "versions": true,
      "views": {
        "share": true
      },
      "without_all": false
    },
    {
      "actions": [],
      "after_create": "index",
      "after_update": {
        "path": "/done"
      },
      "bulk": [],
      "calendar": true,
      "callouts": [
        {
          "dismissible": true,
          "id": "3cba0e4724514221",
          "link": {
            "label": "Docs",
            "url": "https://example.com"
          },
          "on_record": false,
          "text": "Check the stock",
          "tone": "warning"
        }
      ],
      "can": {
        "create": true,
        "delete": true,
        "update": true
      },
      "click_row_to_view": false,
      "color": "#16a34a",
      "confirm_on_save": true,
      "date_hierarchy": "day",
      "default_group": null,
      "default_scope": null,
      "defer_filters": true,
      "density": "normal",
      "description": "Every kind of field",
      "duplicate": null,
      "dynamic_filters": true,
      "editor_url": null,
      "empty_state": {
        "text": "Add the first one",
        "title": "No gadgets"
      },
      "export": null,
      "exportable": false,
      "field_cards": [
        {
          "description": "Kept apart",
          "label": "Notes"
        }
      ],
      "fields": [
        {
          "autofocus": true,
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "name",
          "kind": "text",
          "label": "Name",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": true,
          "searchable": true,
          "section": 0,
          "sortable": true,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "derivation": {
            "source": "name"
          },
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "slug",
          "kind": "text",
          "label": "Slug",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": true,
          "help": null,
          "inline_editable": false,
          "key": "enabled",
          "kind": "boolean",
          "label": "Enabled",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "toggle": true,
          "virtual_input": false
        },
        {
          "component": null,
          "currency": "USD",
          "decimals": {
            "USD": 2
          },
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "price",
          "kind": "money",
          "label": "Price",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "virtual_input": false,
          "visible_from": "md",
          "width": "half"
        },
        {
          "component": null,
          "date_format": "%d/%m/%Y",
          "date_picker": {
            "disabled_dates": [],
            "first_day_of_week": 1,
            "max_date": null,
            "min_date": "2020-01-01"
          },
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "day",
          "kind": "date",
          "label": "Day",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "opens_at",
          "kind": "time",
          "label": "Opens at",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": true,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "seen_at",
          "kind": "stamp",
          "label": "Seen at",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "starts_at",
          "kind": "datetime",
          "label": "Starts at",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "tint",
          "kind": "color",
          "label": "Tint",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "toggleable": true,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "labels",
          "kind": "tags",
          "label": "Labels",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "only_suggestions": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "suggestions": [
            "new",
            "sale"
          ],
          "target": null,
          "virtual_input": false
        },
        {
          "autocomplete": "email",
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "help_html": "<em>Optional</em>",
          "hidden_by_default": true,
          "inline_editable": false,
          "key": "contact",
          "kind": "text",
          "label": "Contact",
          "label_help": "An address",
          "null_values": [
            "N/A"
          ],
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "protocol": "mailto",
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "target": null,
          "toggleable": true,
          "tooltip": "Who to ask",
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "field_action": {
            "key": "fill",
            "label": "Fill"
          },
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "index_class": "font-bold",
          "index_data": {
            "role": "contact"
          },
          "inline_editable": false,
          "key": "email",
          "kind": "email",
          "label": "Email",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 0,
          "sortable": false,
          "stacked": true,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "settings",
          "kind": "json",
          "label": "Settings",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "script",
          "kind": "code",
          "label": "Script",
          "language": "json",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "rows": 8,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "notes",
          "kind": "markdown",
          "label": "Notes",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "add_label": "Add",
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "fixed_keys": [
            "size"
          ],
          "help": null,
          "inline_editable": false,
          "key": "properties",
          "key_label": "Property",
          "kind": "key_value",
          "label": "Properties",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "remove_label": "Remove",
          "required": false,
          "row_hints": {
            "size": "cm"
          },
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "value_label": "Value",
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "item_title": "name",
          "items": [
            {
              "component": null,
              "default": null,
              "filter_default": null,
              "filter_many": false,
              "filterable": false,
              "help": null,
              "inline_editable": false,
              "key": "name",
              "kind": "text",
              "label": "Name",
              "on_form": true,
              "on_index": true,
              "on_show": true,
              "options": [],
              "pictures": false,
              "placeholder": null,
              "readonly": false,
              "required": true,
              "searchable": false,
              "section": null,
              "sortable": false,
              "target": null,
              "virtual_input": false
            },
            {
              "component": null,
              "default": null,
              "filter_default": null,
              "filter_many": false,
              "filterable": false,
              "help": null,
              "inline_editable": false,
              "key": "quantity",
              "kind": "number",
              "label": "Quantity",
              "on_form": true,
              "on_index": true,
              "on_show": true,
              "options": [],
              "pictures": false,
              "placeholder": null,
              "readonly": false,
              "required": false,
              "searchable": false,
              "section": null,
              "sortable": false,
              "target": null,
              "virtual_input": false
            }
          ],
          "key": "parts",
          "kind": "repeater",
          "label": "Parts",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "items": [
            {
              "component": null,
              "default": null,
              "filter_default": null,
              "filter_many": false,
              "filterable": false,
              "help": null,
              "inline_editable": false,
              "items": [
                {
                  "component": null,
                  "default": null,
                  "filter_default": null,
                  "filter_many": false,
                  "filterable": false,
                  "help": null,
                  "inline_editable": false,
                  "key": "text",
                  "kind": "text",
                  "label": "Text",
                  "on_form": true,
                  "on_index": true,
                  "on_show": true,
                  "options": [],
                  "pictures": false,
                  "placeholder": null,
                  "readonly": false,
                  "required": true,
                  "searchable": false,
                  "section": null,
                  "sortable": false,
                  "target": null,
                  "virtual_input": false
                }
              ],
              "key": "heading",
              "kind": "block",
              "label": "Heading",
              "on_form": true,
              "on_index": true,
              "on_show": true,
              "options": [],
              "pictures": false,
              "placeholder": null,
              "readonly": false,
              "required": false,
              "searchable": false,
              "section": null,
              "sortable": false,
              "target": null,
              "virtual_input": false
            },
            {
              "component": null,
              "default": null,
              "filter_default": null,
              "filter_many": false,
              "filterable": false,
              "help": null,
              "icon": "message",
              "inline_editable": false,
              "item_title": "text",
              "items": [
                {
                  "component": null,
                  "default": null,
                  "filter_default": null,
                  "filter_many": false,
                  "filterable": false,
                  "help": null,
                  "inline_editable": false,
                  "key": "text",
                  "kind": "textarea",
                  "label": "Text",
                  "on_form": true,
                  "on_index": false,
                  "on_show": true,
                  "options": [],
                  "pictures": false,
                  "placeholder": null,
                  "readonly": false,
                  "required": false,
                  "searchable": false,
                  "section": null,
                  "sortable": false,
                  "target": null,
                  "virtual_input": false
                }
              ],
              "key": "quote",
              "kind": "block",
              "label": "Pull quote",
              "on_form": true,
              "on_index": true,
              "on_show": true,
              "options": [],
              "pictures": false,
              "placeholder": null,
              "readonly": false,
              "required": false,
              "searchable": false,
              "section": null,
              "sortable": false,
              "target": null,
              "virtual_input": false
            }
          ],
          "key": "content",
          "kind": "blocks",
          "label": "Content",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "array": {
            "columns": [
              {
                "key": "name",
                "label": "Name"
              }
            ],
            "rows_per_page": 10
          },
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "entries",
          "kind": "array",
          "label": "Entries",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "state",
          "kind": "status",
          "label": "State",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [
            {
              "label": "Running",
              "value": "running"
            },
            {
              "label": "Done",
              "value": "done"
            },
            {
              "label": "Broken",
              "value": "broken"
            }
          ],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "states": {
            "broken": "failed",
            "done": "success",
            "draft": "neutral",
            "running": "loading"
          },
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "discount",
          "kind": "number",
          "label": "Discount",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "slider": {
            "max": 100.0,
            "min": 0.0,
            "step": 5.0
          },
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "weight",
          "kind": "range",
          "label": "Weight",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "slider": {
            "max": 1000.0,
            "min": 0.0,
            "step": 10.0
          },
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "rating",
          "kind": "stars",
          "label": "Rating",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "stars_max": 5.0,
          "target": null,
          "virtual_input": false
        },
        {
          "bar": {
            "full": 100.0,
            "steps": [
              {
                "at": 50.0,
                "label": "Half"
              }
            ],
            "suffix": "%",
            "tone": "success"
          },
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "done",
          "kind": "number",
          "label": "Done",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "country": {
            "display_code": false,
            "include_blank": null
          },
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": true,
          "help": null,
          "inline_editable": false,
          "key": "origin",
          "kind": "country",
          "label": "Origin",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [
            {
              "label": "Afghanistan",
              "value": "AF"
            },
            {
              "label": "Albania",
              "value": "AL"
            },
            {
              "label": "Algeria",
              "value": "DZ"
            }
          ],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "permissions",
          "kind": "boolean_group",
          "label": "Permissions",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [
            {
              "label": "Read",
              "value": "read"
            }
          ],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "checkbox_list": {
            "details": {
              "a": {
                "description": "The first",
                "image": "https://example.com/a.png"
              }
            },
            "searchable": true
          },
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "picks",
          "kind": "checkbox_list",
          "label": "Picks",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [
            {
              "label": "Alpha",
              "value": "a"
            }
          ],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "sizes",
          "kind": "multi_select",
          "label": "Sizes",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [
            {
              "label": "S",
              "value": "s"
            },
            {
              "label": "M",
              "value": "m"
            }
          ],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "priority",
          "kind": "select",
          "label": "Priority",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [
            {
              "label": "Low",
              "value": "low"
            },
            {
              "label": "High",
              "value": "high"
            }
          ],
          "pictures": false,
          "placeholder": null,
          "radio": true,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 1,
          "sortable": false,
          "target": null,
          "tones": {
            "high": "danger"
          },
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "secret",
          "kind": "password",
          "label": "Secret",
          "on_form": true,
          "on_index": false,
          "on_show": false,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "revealable": true,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "location",
          "kind": "location",
          "label": "Location",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "static_map_url": "https://maps.example.test/map?lat={lat}&lng={lng}",
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "image_size": {
            "height": 48,
            "radius": 8,
            "width": 64
          },
          "inline_editable": false,
          "key": "picture",
          "kind": "external_image",
          "label": "Picture",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "avatar": {
            "fallback": null,
            "rounded": true,
            "size": 48
          },
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "owner",
          "kind": "gravatar",
          "label": "Owner",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "accept": [
            ".png"
          ],
          "aspect_ratio": "4:3",
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "image_editor": true,
          "inline_editable": false,
          "key": "attachment",
          "kind": "file",
          "label": "Attachment",
          "max_size": 1000000,
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "photos",
          "kind": "files",
          "label": "Photos",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "story",
          "kind": "rich_text",
          "label": "Story",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "area_tiles": {
            "attribution": "Map",
            "url": "https://tiles.example.test/{z}/{x}/{y}.png"
          },
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "outline",
          "kind": "area",
          "label": "Outline",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "headline",
          "kind": "text",
          "label": "Headline",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "translations": [
            "en",
            "vi"
          ],
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "subject_id",
          "kind": "belongs_to_any",
          "label": "Subject",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "reference": {
            "targets": [
              {
                "display": "name",
                "label": "Products",
                "resource": "products"
              },
              {
                "display": "name",
                "label": "Categories",
                "resource": "categories"
              }
            ]
          },
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "parent_id",
          "kind": "belongs_to",
          "label": "Parent",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": {
            "display": "name",
            "resource": "gadgets"
          },
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "internal",
          "kind": "hidden",
          "label": "Internal",
          "on_form": true,
          "on_index": false,
          "on_show": false,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "heading_html": "<strong>Extras</strong>",
          "help": null,
          "inline_editable": false,
          "key": "heading_extras",
          "kind": "heading",
          "label": "Extras",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": true,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "shout",
          "kind": "computed",
          "label": "Shout",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": true,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "shelf",
          "kind": "record_link",
          "label": "Shelf",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "open_in_new_tab": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": true,
          "required": false,
          "searchable": false,
          "section": 2,
          "sortable": false,
          "target": {
            "display": "id",
            "resource": "categories"
          },
          "virtual_input": false
        },
        {
          "card": 0,
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "story_note",
          "kind": "textarea",
          "label": "Story note",
          "on_form": true,
          "on_index": false,
          "on_show": false,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": 3,
          "sortable": false,
          "target": null,
          "virtual_input": true
        }
      ],
      "filters": [],
      "grid": {
        "default": false
      },
      "group": "Inventory",
      "group_by": [],
      "has_many": [],
      "has_one": [],
      "history": true,
      "hotkey": "g r",
      "icon": "box",
      "in_menu": true,
      "infinite_scroll": false,
      "label": "Gadgets",
      "map": {
        "default": false
      },
      "mobile_card": null,
      "name": "gadgets",
      "page_sizes": [
        5,
        20,
        50,
        100
      ],
      "per_page": 5,
      "prefill": [],
      "ranked": false,
      "refresh_every_ms": 30000,
      "reorderable_columns": false,
      "row_actions": [],
      "row_controls": {
        "floating": true,
        "on_hover": false,
        "placement": "right"
      },
      "scopes": [],
      "searches": true,
      "section_nav": true,
      "sections": [
        {
          "label": "Basics",
          "side": false,
          "tab": false
        },
        {
          "description": "Structured values",
          "label": "Data",
          "loading": "lazy",
          "side": false,
          "tab": true
        },
        {
          "label": "Media",
          "side": false,
          "tab": true
        },
        {
          "label": "",
          "side": false,
          "tab": false
        }
      ],
      "singleton": false,
      "sort": [
        {
          "descending": false,
          "key": "name"
        }
      ],
      "timeline": {
        "field": "day",
        "kind": "date"
      },
      "trash": true,
      "tree": {
        "default": false,
        "movable": true,
        "ordered": false,
        "parent": "parent_id"
      },
      "undo_seconds": null,
      "views": {
        "share": true
      },
      "without_all": false
    },
    {
      "actions": [],
      "after_create": null,
      "after_update": null,
      "bulk": [],
      "callouts": [],
      "can": {
        "create": true,
        "delete": true,
        "update": true
      },
      "click_row_to_view": false,
      "confirm_on_save": false,
      "default_group": null,
      "default_scope": null,
      "defer_filters": false,
      "density": "normal",
      "duplicate": null,
      "dynamic_filters": false,
      "editor_url": null,
      "empty_state": null,
      "export": null,
      "exportable": false,
      "fields": [
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "name",
          "kind": "text",
          "label": "Name",
          "on_form": true,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": true,
          "searchable": true,
          "section": null,
          "sortable": false,
          "target": null,
          "virtual_input": false
        },
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "items",
          "kind": "aggregate",
          "label": "Items",
          "on_form": false,
          "on_index": true,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": true,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "tally": {
            "key": "category_id",
            "resource": "products",
            "to": "list"
          },
          "target": null,
          "virtual_input": false
        }
      ],
      "filters": [],
      "group": null,
      "group_by": [],
      "has_many": [
        {
          "attachable": true,
          "can": {
            "attach": true,
            "create": true,
            "destroy": true,
            "detach": true
          },
          "key": "category_id",
          "resource": "products"
        }
      ],
      "has_one": [],
      "history": true,
      "icon": null,
      "in_menu": false,
      "infinite_scroll": false,
      "label": "Categories",
      "mobile_card": null,
      "name": "categories",
      "page_sizes": [
        20,
        50,
        100
      ],
      "per_page": 20,
      "prefill": [],
      "ranked": false,
      "refresh_every_ms": null,
      "reorderable_columns": false,
      "row_actions": [],
      "row_controls": {
        "floating": true,
        "on_hover": false,
        "placement": "right"
      },
      "scopes": [],
      "searches": true,
      "section_nav": false,
      "sections": [],
      "singleton": false,
      "sort": [
        {
          "descending": true,
          "key": "id"
        }
      ],
      "trash": false,
      "undo_seconds": null,
      "views": {
        "share": true
      },
      "without_all": false
    }
  ],
  "roles": false,
  "search": true,
  "staff_role": null,
  "status_page": true,
  "title": "Samples",
  "user": "Ada Admin",
  "user_avatar": "/ada.png",
  "webhook_log": false
} satisfies Meta;

export const list = {
  "cards": [
    {
      "data": {
        "value": 3
      },
      "key": "total",
      "label": "Total"
    }
  ],
  "more": false,
  "page": 1,
  "rows": [
    {
      "_kanban": {
        "badge": null,
        "body": null,
        "cover": null,
        "title": "Lamp"
      },
      "_labels": {
        "members": [],
        "tags": []
      },
      "_title": "Lamp",
      "_tone": "info",
      "category_id": null,
      "category_name": null,
      "created_at": "2026-03-04T05:06:07Z",
      "description": null,
      "id": 3,
      "members": [],
      "name": "Lamp",
      "price": 50,
      "status": "draft",
      "tags": []
    },
    {
      "_kanban": {
        "badge": null,
        "body": null,
        "cover": null,
        "title": "Desk"
      },
      "_labels": {
        "category_id": "Office",
        "members": [],
        "tags": []
      },
      "_title": "Desk",
      "_tone": "info",
      "category_id": 2,
      "category_name": "Office",
      "created_at": "2026-02-03T04:05:06Z",
      "description": null,
      "id": 2,
      "members": [],
      "name": "Desk",
      "price": 900,
      "status": "published",
      "tags": []
    },
    {
      "_kanban": {
        "badge": null,
        "body": null,
        "cover": null,
        "title": "Mouse"
      },
      "_labels": {
        "category_id": "Peripherals",
        "members": [
          "Peripherals"
        ],
        "tags": [
          "Office"
        ]
      },
      "_title": "Mouse",
      "_tone": "info",
      "category_id": 1,
      "category_name": "Peripherals",
      "created_at": "2026-01-02T03:04:05Z",
      "description": "A mouse",
      "id": 1,
      "members": [
        1
      ],
      "name": "Mouse",
      "price": 120,
      "status": "draft",
      "tags": [
        2
      ]
    }
  ],
  "scope_counts": {
    "": 3,
    "drafts": 2
  },
  "summaries": {
    "price": {
      "avg": {
        "all": 356.6666666666667,
        "page": 356.6666666666667
      },
      "sum": {
        "all": 1070.0,
        "page": 1070.0
      }
    }
  },
  "total": 3,
  "total_pages": 1
} satisfies List;

export const gadgetList = {
  "more": false,
  "page": 1,
  "rows": [
    {
      "_grid": {
        "badge": null,
        "body": null,
        "cover": null,
        "title": ""
      },
      "_labels": {
        "parent_id": "Widget",
        "shelf": "Peripherals"
      },
      "_title": "Part",
      "attachment": null,
      "contact": null,
      "content": null,
      "day": null,
      "discount": null,
      "done": null,
      "email": null,
      "enabled": false,
      "entries": null,
      "headline": null,
      "id": 2,
      "labels": null,
      "location": null,
      "name": "Part",
      "notes": null,
      "opens_at": null,
      "origin": null,
      "outline": null,
      "owner": null,
      "parent_id": 1,
      "parts": null,
      "permissions": null,
      "photos": null,
      "picks": null,
      "picture": null,
      "price": null,
      "priority": null,
      "properties": null,
      "rating": null,
      "script": null,
      "seen_at": null,
      "settings": null,
      "shelf": 1,
      "shout": "PART",
      "sizes": null,
      "slug": null,
      "starts_at": null,
      "state": null,
      "story": null,
      "subject_id": null,
      "tint": null,
      "weight": null
    },
    {
      "_grid": {
        "badge": null,
        "body": null,
        "cover": null,
        "title": ""
      },
      "_images": {
        "avatar": "https://example.com/a.png"
      },
      "_labels": {
        "shelf": "Peripherals",
        "subject_id": "Mouse"
      },
      "_map": {
        "label": "Widget",
        "point": [
          10.5,
          106.7
        ]
      },
      "_title": "Widget",
      "attachment": null,
      "contact": "a@example.com",
      "content": [
        {
          "data": {
            "text": "Hi"
          },
          "type": "heading"
        }
      ],
      "day": "2026-01-15",
      "discount": 10,
      "done": 60,
      "email": "a@example.com",
      "enabled": true,
      "entries": [
        {
          "name": "One"
        }
      ],
      "headline": {
        "en": "Hello",
        "vi": "Xin chao"
      },
      "id": 1,
      "labels": [
        "new"
      ],
      "location": "10.5, 106.7",
      "name": "Widget",
      "notes": "**Hi**",
      "opens_at": "09:30:00",
      "origin": "VN",
      "outline": null,
      "owner": "owner@example.com",
      "parent_id": null,
      "parts": [
        {
          "name": "Bolt",
          "quantity": 2
        }
      ],
      "permissions": {
        "read": true
      },
      "photos": null,
      "picks": [
        "a"
      ],
      "picture": "https://example.com/a.png",
      "price": 1250,
      "priority": "high",
      "properties": {
        "size": "10"
      },
      "rating": 4,
      "script": "{}",
      "seen_at": "2026-01-15T09:30:00Z",
      "settings": {
        "a": 1
      },
      "shelf": 1,
      "shout": "WIDGET",
      "sizes": [
        "s"
      ],
      "slug": "widget",
      "starts_at": "2026-01-15T09:30:00Z",
      "state": "draft",
      "story": "<p>Story</p>",
      "subject_id": {
        "id": 1,
        "type": "products"
      },
      "tint": "#336699",
      "weight": [
        100,
        500
      ]
    }
  ],
  "total": 2,
  "total_pages": 1
} satisfies List;

export const record = {
  "_cards": [
    {
      "data": {
        "value": 3
      },
      "key": "total",
      "label": "Total"
    }
  ],
  "_discreet": [
    {
      "kind": "id"
    },
    {
      "icon": "link",
      "key": "shop",
      "kind": "link",
      "label": "In the shop",
      "url": "/shop"
    }
  ],
  "_labels": {
    "category_id": "Peripherals",
    "tags": [
      "Office"
    ]
  },
  "_title": "Mouse",
  "category_id": 1,
  "category_name": "Peripherals",
  "created_at": "2026-01-02T03:04:05Z",
  "description": "A mouse",
  "id": 1,
  "members": null,
  "name": "Mouse",
  "price": 120,
  "status": "draft",
  "tags": [
    2
  ]
} satisfies Row;

export const gadget = {
  "_images": {
    "avatar": "https://example.com/a.png"
  },
  "_labels": {
    "shelf": "Peripherals",
    "subject_id": "Mouse"
  },
  "_title": "Widget",
  "attachment": null,
  "contact": "a@example.com",
  "content": [
    {
      "data": {
        "text": "Hi"
      },
      "type": "heading"
    }
  ],
  "day": "2026-01-15",
  "discount": 10,
  "done": 60,
  "email": "a@example.com",
  "enabled": true,
  "entries": [
    {
      "name": "One"
    }
  ],
  "headline": {
    "en": "Hello",
    "vi": "Xin chao"
  },
  "id": 1,
  "internal": "x",
  "labels": [
    "new"
  ],
  "location": "10.5, 106.7",
  "name": "Widget",
  "notes": "**Hi**",
  "opens_at": "09:30:00",
  "origin": "VN",
  "outline": null,
  "owner": "owner@example.com",
  "parent_id": null,
  "parts": [
    {
      "name": "Bolt",
      "quantity": 2
    }
  ],
  "permissions": {
    "read": true
  },
  "photos": null,
  "picks": [
    "a"
  ],
  "picture": "https://example.com/a.png",
  "price": 1250,
  "priority": "high",
  "properties": {
    "size": "10"
  },
  "rating": 4,
  "script": "{}",
  "seen_at": "2026-01-15T09:30:00Z",
  "settings": {
    "a": 1
  },
  "shelf": 1,
  "shout": "WIDGET",
  "sizes": [
    "s"
  ],
  "slug": "widget",
  "starts_at": "2026-01-15T09:30:00Z",
  "state": "draft",
  "story": "<p>Story</p>",
  "subject_id": {
    "id": 1,
    "type": "products"
  },
  "tint": "#336699",
  "weight": [
    100,
    500
  ]
} satisfies Row;

export const relatedList = {
  "more": false,
  "page": 1,
  "rows": [
    {
      "_labels": {
        "category_id": "Peripherals",
        "members": [
          "Peripherals"
        ],
        "tags": [
          "Office"
        ]
      },
      "_title": "Mouse",
      "_tone": "info",
      "category_id": 1,
      "category_name": "Peripherals",
      "created_at": "2026-01-02T03:04:05Z",
      "description": "A mouse",
      "id": 1,
      "members": [
        1
      ],
      "name": "Mouse",
      "price": 120,
      "status": "draft",
      "tags": [
        2
      ]
    }
  ],
  "scope_counts": {
    "": 1,
    "drafts": 1
  },
  "total": 1,
  "total_pages": 1
} satisfies List;

export const attachOptions = {
  "choices": [
    {
      "id": 3,
      "label": "Lamp"
    },
    {
      "id": 2,
      "label": "Desk"
    }
  ],
  "more": false
} satisfies AttachOffered;

export const pivot = {
  "editable": true,
  "fields": [
    {
      "component": null,
      "default": null,
      "filter_default": null,
      "filter_many": false,
      "filterable": false,
      "help": null,
      "inline_editable": false,
      "key": "role",
      "kind": "select",
      "label": "Role",
      "on_form": true,
      "on_index": true,
      "on_show": true,
      "options": [
        {
          "label": "Member",
          "value": "member"
        },
        {
          "label": "Lead",
          "value": "lead"
        }
      ],
      "pictures": false,
      "placeholder": null,
      "readonly": false,
      "required": true,
      "searchable": false,
      "section": null,
      "sortable": false,
      "target": null,
      "virtual_input": false
    },
    {
      "component": null,
      "default": null,
      "filter_default": null,
      "filter_many": false,
      "filterable": false,
      "help": null,
      "inline_editable": false,
      "key": "position",
      "kind": "number",
      "label": "Position",
      "on_form": true,
      "on_index": true,
      "on_show": true,
      "options": [],
      "pictures": false,
      "placeholder": null,
      "readonly": false,
      "required": false,
      "searchable": false,
      "section": null,
      "sortable": false,
      "target": null,
      "virtual_input": false
    }
  ],
  "more": false,
  "page": 1,
  "rows": [
    {
      "id": 1,
      "label": "Peripherals",
      "pivot": {
        "position": 1,
        "role": "lead"
      }
    }
  ],
  "total": 1,
  "total_pages": 1
} satisfies PivotPage;

export const choices = [
  {
    "id": 2,
    "label": "Office"
  },
  {
    "id": 1,
    "label": "Peripherals"
  }
] satisfies Choice[];

export const facets = {
  "status": {
    "draft": 2,
    "published": 1
  }
} satisfies FacetCounts;

export const distribution = {
  "more": false,
  "values": [
    {
      "count": 2,
      "value": "draft"
    },
    {
      "count": 1,
      "value": "published"
    }
  ]
} satisfies Counts;

export const preview = {
  "fields": [
    {
      "component": null,
      "copyable": true,
      "default": null,
      "filter_default": null,
      "filter_many": false,
      "filterable": false,
      "help": null,
      "inline_editable": false,
      "key": "name",
      "kind": "text",
      "label": "Name",
      "on_form": true,
      "on_index": true,
      "on_show": true,
      "options": [],
      "pictures": false,
      "placeholder": null,
      "readonly": false,
      "required": true,
      "searchable": true,
      "section": null,
      "sortable": true,
      "target": null,
      "virtual_input": false
    },
    {
      "component": null,
      "default": null,
      "filter_default": null,
      "filter_many": false,
      "filterable": false,
      "help": "What the shop shows",
      "inline_editable": false,
      "key": "description",
      "kind": "textarea",
      "label": "Description",
      "on_form": true,
      "on_index": false,
      "on_show": true,
      "options": [],
      "pictures": false,
      "placeholder": "Describe it",
      "readonly": false,
      "required": false,
      "searchable": false,
      "section": null,
      "sortable": false,
      "target": null,
      "virtual_input": false
    }
  ],
  "row": {
    "description": "A mouse",
    "id": 1,
    "name": "Mouse"
  }
} satisfies RecordPreview;

export const tree = {
  "more": false,
  "rows": [
    {
      "_title": "Widget",
      "children": 1,
      "id": 1
    }
  ]
} satisfies Level;

export const calendar = {
  "events": [
    {
      "all_day": true,
      "end": null,
      "id": "1",
      "start": "2026-01-15",
      "title": "Widget",
      "tone": null
    }
  ],
  "more": false
} satisfies CalendarResult;

export const dateHierarchy = {
  "date": "",
  "field": "day",
  "items": [
    {
      "count": 1,
      "value": "2026"
    }
  ],
  "level": "year"
} satisfies DateOffered;

export const views = {
  "views": [
    {
      "columns": null,
      "id": 1,
      "mine": true,
      "name": "Cheap",
      "query": "sort=price",
      "shared": true
    }
  ]
} satisfies { views: SavedView[] };

export const comments = {
  "before": null,
  "comments": [
    {
      "at": "2026-01-05T03:04:05Z",
      "body": "Looks good",
      "id": "1",
      "removable": true,
      "user": "Ada Admin"
    }
  ],
  "may_write": true
} satisfies CommentPage;

export const versions = [
  {
    "at": "2026-01-03T03:04:05Z",
    "id": 1,
    "user": "Ada Admin"
  }
] satisfies Version[];

export const comparison = {
  "changes": {
    "category_id": [
      null,
      1
    ],
    "description": [
      null,
      "A mouse"
    ],
    "price": [
      100,
      120
    ],
    "tags": [
      null,
      [
        2
      ]
    ]
  }
} satisfies Pick<Entry, 'changes'>;

export const history = [
  {
    "action": "action",
    "at": "2026-01-04T03:04:05Z",
    "changes": {},
    "id": 3,
    "label": "Publish",
    "revertible": false,
    "user": "Ada Admin"
  },
  {
    "action": "update",
    "at": "2026-01-03T03:04:05Z",
    "changes": {
      "price": [
        100,
        120
      ]
    },
    "id": 2,
    "label": null,
    "revertible": true,
    "user": "Ada Admin"
  },
  {
    "action": "create",
    "at": "2026-01-02T03:04:05Z",
    "changes": {},
    "id": 1,
    "label": null,
    "revertible": false,
    "user": "Ada Admin"
  }
] satisfies Entry[];

export const auditLog = {
  "entries": [
    {
      "action": "action",
      "at": "2026-01-04T03:04:05Z",
      "changes": {},
      "exists": true,
      "id": 3,
      "label": "Publish",
      "record": 1,
      "resource": "products",
      "revertible": false,
      "user": "Ada Admin",
      "user_pid": "admin"
    },
    {
      "action": "update",
      "at": "2026-01-03T03:04:05Z",
      "changes": {
        "price": [
          100,
          120
        ]
      },
      "exists": true,
      "id": 2,
      "label": null,
      "record": 1,
      "resource": "products",
      "revertible": true,
      "user": "Ada Admin",
      "user_pid": "admin"
    },
    {
      "action": "create",
      "at": "2026-01-02T03:04:05Z",
      "changes": {},
      "exists": true,
      "id": 1,
      "label": null,
      "record": 1,
      "resource": "products",
      "revertible": false,
      "user": "Ada Admin",
      "user_pid": "admin"
    }
  ],
  "next": null,
  "resources": [
    {
      "label": "Products",
      "name": "products"
    },
    {
      "label": "Gadgets",
      "name": "gadgets"
    },
    {
      "label": "Categories",
      "name": "categories"
    }
  ]
} satisfies AuditPage;

export const search = [
  {
    "label": "Products",
    "more": false,
    "resource": "products",
    "results": [
      {
        "id": 1,
        "title": "Mouse"
      }
    ]
  }
] satisfies Group[];

export const dashboard = {
  "cards": [
    {
      "data": {
        "display": {
          "format": {
            "digits": 2,
            "style": "decimal"
          },
          "prefix": "$",
          "suffix": " USD",
          "trend": {
            "change": 0.2
          }
        },
        "value": 12
      },
      "key": "orders",
      "label": "Orders",
      "size": {
        "cols": 1,
        "rows": 1
      }
    },
    {
      "key": "slow",
      "label": "Slow",
      "pending": true,
      "wide": false
    },
    {
      "data": {
        "value": "now"
      },
      "display_header": false,
      "key": "fresh",
      "label": "Fresh",
      "refresh_button": true,
      "refresh_ms": 60000
    },
    {
      "data": {
        "value": 7
      },
      "key": "ranged",
      "label": "Ranged",
      "range": "7"
    },
    {
      "data": {
        "bars": [
          {
            "label": "Draft",
            "value": 2.0
          }
        ]
      },
      "divider": "Charts",
      "key": "bars",
      "label": "Bars"
    },
    {
      "data": {
        "chart": {
          "kind": "line",
          "labels": [
            "Jan"
          ],
          "series": [
            {
              "label": "Paid",
              "values": [
                3.0
              ]
            }
          ]
        },
        "empty": "No records found."
      },
      "key": "line",
      "label": "Line"
    },
    {
      "data": {
        "chart": {
          "kind": "stacked",
          "labels": [
            "Jan"
          ],
          "series": [
            {
              "label": "Paid",
              "values": [
                3.0
              ]
            }
          ]
        },
        "colors": {
          "Paid": "success"
        },
        "empty": "No records found."
      },
      "key": "stacked",
      "label": "Stacked"
    },
    {
      "data": {
        "chart": {
          "kind": "donut",
          "labels": [
            "A"
          ],
          "series": [
            {
              "label": "",
              "values": [
                1.0
              ]
            }
          ]
        },
        "empty": "No records found."
      },
      "key": "donut",
      "label": "Donut"
    },
    {
      "data": {
        "table": {
          "density": "normal",
          "empty": "No records found.",
          "headers": [
            "Name"
          ],
          "resource": "products",
          "rows": [
            {
              "cells": [
                "Mouse"
              ],
              "record": 1
            }
          ]
        }
      },
      "key": "top",
      "label": "Top"
    },
    {
      "data": {
        "list": {
          "density": "normal",
          "empty": "No records found.",
          "fields": [
            "name",
            "price"
          ],
          "resource": "products",
          "rows": [
            {
              "id": 3,
              "name": "Lamp",
              "price": 50
            },
            {
              "id": 2,
              "name": "Desk",
              "price": 900
            },
            {
              "id": 1,
              "name": "Mouse",
              "price": 120
            }
          ]
        }
      },
      "key": "latest",
      "label": "Latest"
    },
    {
      "data": {
        "empty": "No recent actions.",
        "recent_actions": [
          {
            "action": "action",
            "at": "2026-01-04T03:04:05Z",
            "key": 3,
            "label": "Publish",
            "record": 1,
            "resource": "products",
            "resource_label": "Products",
            "title": "Mouse"
          },
          {
            "action": "update",
            "at": "2026-01-03T03:04:05Z",
            "key": 2,
            "label": null,
            "record": 1,
            "resource": "products",
            "resource_label": "Products",
            "title": "Mouse"
          },
          {
            "action": "create",
            "at": "2026-01-02T03:04:05Z",
            "key": 1,
            "label": null,
            "record": 1,
            "resource": "products",
            "resource_label": "Products",
            "title": "Mouse"
          }
        ]
      },
      "key": "recent_actions",
      "label": "My recent actions"
    },
    {
      "data": {
        "custom": {
          "component": "spark",
          "value": {
            "points": [
              1,
              2
            ]
          }
        }
      },
      "key": "spark",
      "label": "Spark",
      "range": "7"
    }
  ],
  "range": "7",
  "ranges": [
    {
      "key": "7",
      "label": "7 days"
    },
    {
      "key": "30",
      "label": "30 days"
    }
  ]
} satisfies Loaded;

export const card = {
  "data": {
    "value": 1
  },
  "key": "slow",
  "label": "Slow"
} satisfies Card;

export const namedDashboard = {
  "cards": [
    {
      "data": {
        "value": 4
      },
      "key": "sold",
      "label": "Sold"
    }
  ],
  "controls": [
    {
      "kind": "refresh"
    },
    {
      "key": "sync",
      "kind": "action",
      "resource": "products"
    },
    {
      "href": "/reports",
      "kind": "link",
      "label": "Reports"
    }
  ],
  "reloads": true
} satisfies Loaded;

export const notifications = {
  "more": false,
  "notifications": [
    {
      "body": "3 rows",
      "created_at": "2026-01-06T03:04:05Z",
      "id": "1",
      "level": "success",
      "read": false,
      "record": {
        "id": "1",
        "resource": "products"
      },
      "title": "Import done"
    }
  ]
} satisfies NoticePage;

export const unread = {
  "unread": 1
} satisfies { unread: number };

export const customPage = {
  "data": {
    "total": 2
  }
} satisfies { data: unknown };

export const pageForm = {
  "fields": [
    {
      "component": null,
      "default": null,
      "filter_default": null,
      "filter_many": false,
      "filterable": false,
      "help": null,
      "inline_editable": false,
      "key": "email",
      "kind": "email",
      "label": "Email",
      "on_form": true,
      "on_index": true,
      "on_show": true,
      "options": [],
      "pictures": false,
      "placeholder": null,
      "readonly": false,
      "required": true,
      "searchable": false,
      "section": null,
      "sortable": false,
      "target": null,
      "virtual_input": false
    }
  ]
} satisfies { fields: Field[] };

export const lock = {
  "expires_in": 300,
  "mine": true
} satisfies Taken;

export const actionDone = {
  "message": "Published",
  "skipped": []
} satisfies ActionDone;

export const actionStep = {
  "message": "",
  "next": {
    "action": {
      "confirm": false,
      "fields": [
        {
          "component": null,
          "default": null,
          "filter_default": null,
          "filter_many": false,
          "filterable": false,
          "help": null,
          "inline_editable": false,
          "key": "note",
          "kind": "textarea",
          "label": "Note",
          "on_form": true,
          "on_index": false,
          "on_show": true,
          "options": [],
          "pictures": false,
          "placeholder": null,
          "readonly": false,
          "required": false,
          "searchable": false,
          "section": null,
          "sortable": false,
          "target": null,
          "virtual_input": false
        }
      ],
      "key": "answer",
      "label": "Answer"
    },
    "count": 1,
    "token": "fixed"
  },
  "skipped": []
} satisfies ActionDone;

export const fieldAction = {
  "value": "a@example.com"
} satisfies { value: unknown };

export const derived = {
  "value": "widget"
} satisfies { value: string | null };

export const importPreview = {
  "errors": [],
  "fields": [
    {
      "key": "name",
      "label": "Name"
    },
    {
      "key": "price",
      "label": "Price"
    },
    {
      "key": "status",
      "label": "Status"
    }
  ],
  "headers": [
    "name",
    "price",
    "status"
  ],
  "mapping": [
    "name",
    "price",
    "status"
  ],
  "rows": 1,
  "sample": [
    {
      "cells": [
        "Pen",
        "2",
        "draft"
      ],
      "line": 2
    }
  ],
  "token": "fixed"
} satisfies ImportPreview;

export const deleteImpact = {
  "items": [
    {
      "count": 2,
      "resource": "Products"
    }
  ],
  "restricted": false
} satisfies Impact;

export const bulkEdit = {
  "failed": [],
  "saved": 1
} satisfies BulkEditResult;

export const bulkDelete = {
  "deleted": 1,
  "failed": []
} satisfies BulkDeleteResult;
