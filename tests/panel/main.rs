//! The panel through its HTTP API, against an in-memory SQLite database.
//!
//! One module per feature; what they share is in `support`.

mod resource_skill;
mod support;
mod models {
    pub mod _entities {
        pub(crate) use crate::support::products;
    }
}
#[cfg(feature = "testing")]
mod testing;

mod access;
mod action_confirmation;
mod action_dialog;
mod action_results;
mod action_visibility;
mod actions;
mod asset_cache;
mod background_actions;
mod breadcrumbs;
mod bulk;
mod bulk_delete;
mod callouts;
mod card_metrics;
mod card_recent_actions;
mod card_records;
mod card_refresh;
mod card_resource;
mod checks;
mod choices;
mod code;
mod color;
mod column_search;
mod conditions;
mod conflicts;
mod counts;
mod csp;
mod datetime;
mod deferred_filters;
mod depends;
mod discreet;
mod display;
mod duplicate;
mod editor_links;
mod empty_state;
mod export;
mod field_rules;
mod fields;
mod files;
mod filter_choices;
mod filters;
mod for_column;
mod format;
mod grouped_choices;
mod history;
mod hooks;
mod inline;
mod interface;
mod key_value;
mod layout;
mod lazy_associations;
mod list_summaries;
mod list_where;
mod lists;
mod many_files;
mod markdown;
mod menu;
mod mfa;
mod mobile_list;
mod money;
mod notices;
mod options;
mod overrides;
mod pages;
mod prefill;
mod previews;
mod progress;
mod public_page;
mod radio;
mod record_links;
mod record_rules;
mod records;
mod relations;
mod repeater;
mod rich_text;
mod roles;
mod rows;
mod save_destination;
mod saved_views;
mod scope_columns;
mod search;
mod select_from;
mod singleton;
mod sorting;
mod stamp;
mod standalone_actions;
mod status;
mod status_page;
mod tags;
mod through;
mod time;
mod trash;
mod undoable_delete;
mod user_columns;
mod validations;
mod virtual_inputs;
