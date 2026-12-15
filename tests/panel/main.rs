//! The panel through its HTTP API, against an in-memory SQLite database.
//!
//! One module per feature; what they share is in `support`.

mod support;

mod access;
mod action_confirmation;
mod action_dialog;
mod action_results;
mod action_visibility;
mod actions;
mod asset_cache;
mod bulk;
mod bulk_delete;
mod checks;
mod choices;
mod conditions;
mod conflicts;
mod counts;
mod datetime;
mod depends;
mod duplicate;
mod export;
mod field_rules;
mod fields;
mod files;
mod filter_choices;
mod filters;
mod format;
mod history;
mod hooks;
mod inline;
mod interface;
mod list_where;
mod lists;
mod many_files;
mod menu;
mod money;
mod options;
mod overrides;
mod pages;
mod prefill;
mod radio;
mod record_rules;
mod records;
mod relations;
mod rich_text;
mod rows;
mod search;
mod select_from;
mod sorting;
mod standalone_actions;
mod tags;
mod time;
mod trash;
mod validations;
mod virtual_inputs;
