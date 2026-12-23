use crate::{Field, Kind, Resource};

use super::rich_text;

impl Field {
    /// Show a tooltip beside the field label.
    #[must_use]
    pub fn tooltip(mut self, text: &str) -> Self {
        self.tooltip = Some(text.to_string());
        self
    }

    /// Show a tooltip beside the field label.
    #[must_use]
    pub fn label_tooltip(self, text: &str) -> Self {
        self.tooltip(text)
    }

    /// Show plain text below the field label.
    #[must_use]
    pub fn label_help(mut self, text: &str) -> Self {
        self.label_help = Some(text.to_string());
        self
    }

    /// Show formatted help below the input, cleaned like a rich-text field.
    #[must_use]
    pub fn help_html(mut self, html: &str) -> Self {
        self.help = None;
        self.help_html = Some(rich_text::clean(html));
        self
    }

    /// Focus this input when a form opens, if it is the first available
    /// input marked for autofocus.
    #[must_use]
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }

    /// Set the HTML autocomplete hint on a text-like input.
    #[must_use]
    pub fn autocomplete(mut self, hint: &str) -> Self {
        self.autocomplete = Some(hint.trim().to_string());
        self
    }

    pub(crate) fn bad_hints(&self, on_form: bool, has_label: bool) -> Option<&'static str> {
        if let Some(text) = &self.tooltip {
            if !has_label || text.trim().is_empty() {
                return Some("`tooltip` needs nonblank text and a visible label");
            }
        }
        if let Some(text) = &self.label_help {
            if !has_label || text.trim().is_empty() {
                return Some("`label_help` needs nonblank text and a visible label");
            }
        }
        if self
            .help_html
            .as_ref()
            .is_some_and(|html| !on_form || rich_text::plain_text(html).trim().is_empty())
        {
            return Some("`help_html` needs a form field and nonblank content after cleaning");
        }
        let native = on_form && !self.readonly && self.component.is_none();
        if self.autofocus
            && (!native
                || matches!(
                    self.kind,
                    Kind::Computed
                        | Kind::Aggregate
                        | Kind::Preview
                        | Kind::Repeater
                        | Kind::Blocks
                        | Kind::RichText
                        | Kind::Code
                        | Kind::Markdown
                        | Kind::BelongsTo
                        | Kind::ManyToMany
                ))
        {
            return Some("`autofocus` needs a built-in editable form field with a focusable input");
        }
        if let Some(hint) = &self.autocomplete {
            let text_like = matches!(
                self.kind,
                Kind::Text | Kind::Textarea | Kind::Email | Kind::Password | Kind::Date
            ) || (self.kind == Kind::Number
                && self.look.slider.is_none()
                && self.look.bar.is_none());
            if !native || !text_like || !valid_autocomplete(hint) {
                return Some("`autocomplete` needs a built-in text-like form field and valid HTML autocomplete tokens");
            }
        }
        None
    }
}

impl Resource {
    pub(crate) fn check_field_hints(&self) -> Result<(), String> {
        for field in &self.fields {
            let has_label = field.on_form
                || field.on_show
                || field.on_preview
                || (field.on_index && !self.singleton);
            if let Some(wrong) = field.bad_hints(field.on_form && !field.readonly, has_label) {
                return Err(format!("field `{}`: {wrong}", field.key));
            }
        }
        for action in &self.actions {
            for field in &action.fields {
                if let Some(wrong) = field.bad_hints(true, true) {
                    return Err(format!(
                        "action `{}`: field `{}`: {wrong}",
                        action.key, field.key
                    ));
                }
            }
        }
        Ok(())
    }
}

fn valid_autocomplete(hint: &str) -> bool {
    let lower = hint.to_ascii_lowercase();
    let words: Vec<_> = lower.split_ascii_whitespace().collect();
    if matches!(words.as_slice(), ["on" | "off"]) {
        return true;
    }
    let words = words.strip_suffix(&["webauthn"]).unwrap_or(&words);
    let words = match words {
        [section, rest @ ..]
            if section.starts_with("section-") && section.len() > "section-".len() =>
        {
            rest
        }
        words => words,
    };
    let words = match words {
        ["billing" | "shipping", rest @ ..] => rest,
        words => words,
    };
    match words {
        [contact] | ["home" | "work" | "mobile" | "fax" | "pager", contact]
            if matches!(
                *contact,
                "tel"
                    | "tel-country-code"
                    | "tel-national"
                    | "tel-area-code"
                    | "tel-local"
                    | "tel-local-prefix"
                    | "tel-local-suffix"
                    | "tel-extension"
                    | "email"
                    | "impp"
            ) =>
        {
            true
        }
        [token] => matches!(
            *token,
            "name"
                | "honorific-prefix"
                | "given-name"
                | "additional-name"
                | "family-name"
                | "honorific-suffix"
                | "nickname"
                | "username"
                | "new-password"
                | "current-password"
                | "one-time-code"
                | "organization-title"
                | "organization"
                | "street-address"
                | "address-line1"
                | "address-line2"
                | "address-line3"
                | "address-level4"
                | "address-level3"
                | "address-level2"
                | "address-level1"
                | "country"
                | "country-name"
                | "postal-code"
                | "cc-name"
                | "cc-given-name"
                | "cc-additional-name"
                | "cc-family-name"
                | "cc-number"
                | "cc-exp"
                | "cc-exp-month"
                | "cc-exp-year"
                | "cc-csc"
                | "cc-type"
                | "transaction-currency"
                | "transaction-amount"
                | "language"
                | "bday"
                | "bday-day"
                | "bday-month"
                | "bday-year"
                | "sex"
                | "url"
                | "photo"
        ),
        _ => false,
    }
}
