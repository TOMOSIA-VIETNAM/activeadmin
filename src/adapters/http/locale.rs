use std::sync::Arc;

use axum::http::HeaderMap;

use super::AppState;
use activeadmin_core::i18n::{self, Messages};

/// The language of one request.
#[derive(Clone)]
pub(super) struct Lang {
    pub code: String,
    pub messages: Arc<Messages>,
}

impl Lang {
    pub fn of(state: &AppState, headers: &HeaderMap) -> Self {
        let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let code = i18n::pick(
            &state.active_admin.locales,
            text("x-locale"),
            text("accept-language"),
        );
        Self {
            code: code.to_string(),
            messages: state.active_admin.translations[code].clone(),
        }
    }
}
