//! An amount of money, kept as a whole number of the currency's smallest unit:
//! cents for dollars, dong for dong. No amount is ever a float.

use serde_json::Value;

use crate::resource::{Field, Kind, Resource};

/// ISO 4217 currencies without a smaller unit, and those with a thousandth.
/// Every other one has hundredths.
const WHOLE: &[&str] = &[
    "BIF", "CLP", "DJF", "GNF", "ISK", "JPY", "KMF", "KRW", "PYG", "RWF", "UGX", "VND", "VUV",
    "XAF", "XOF", "XPF",
];
const THOUSANDTHS: &[&str] = &["BHD", "IQD", "JOD", "KWD", "LYD", "OMR", "TND"];

/// How many decimal places amounts in `currency` have.
fn places(currency: &str) -> u32 {
    if WHOLE.contains(&currency) {
        0
    } else if THOUSANDTHS.contains(&currency) {
        3
    } else {
        2
    }
}

/// Three capital letters, as ISO 4217 writes a currency.
fn is_code(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|b| b.is_ascii_uppercase())
}

/// `units` of `currency` written out: `12.50 USD`.
fn write(units: i64, currency: &str) -> String {
    let places = places(currency);
    if places == 0 {
        return format!("{units} {currency}");
    }
    let one = 10_u64.pow(places);
    let sign = if units < 0 { "-" } else { "" };
    let units = units.unsigned_abs();
    let width = places as usize;
    format!("{sign}{}.{:0width$} {currency}", units / one, units % one)
}

impl Field {
    /// An amount of money, for an integer column holding the currency's
    /// smallest unit: 1250 is 12.50 dollars, or 1250 dong. Say which currency
    /// with [`currency`](Field::currency) or
    /// [`currency_in`](Field::currency_in).
    ///
    /// ```ignore
    /// Field::money("price_cents").currency("USD")
    /// ```
    pub fn money(key: &str) -> Self {
        Self::new(key, Kind::Money)
    }

    /// Every record's [`money`](Field::money) is in this currency, such as
    /// `VND`.
    #[must_use]
    pub fn currency(mut self, code: &str) -> Self {
        self.currency = Some(code.to_string());
        self
    }

    /// Each record says its currency in another field, a
    /// [`select`](Field::select) of currency codes.
    ///
    /// ```ignore
    /// Field::money("total").currency_in("currency"),
    /// Field::select("currency", &[("VND", "VND"), ("USD", "USD")])
    /// ```
    #[must_use]
    pub fn currency_in(mut self, field: &str) -> Self {
        self.currency_in = Some(field.to_string());
        self
    }

    /// The amount `value` of this field in `record`, as a person would read it.
    pub(crate) fn written_amount(&self, value: &Value, record: &Value) -> Option<String> {
        let currency = self
            .currency
            .as_deref()
            .or_else(|| record[self.currency_in.as_deref()?].as_str())?;
        Some(write(value.as_i64()?, currency))
    }
}

impl Resource {
    /// Tell the interface how many places each currency a field may be in has,
    /// on the form and in each action's dialog.
    pub(crate) fn place_currencies(&mut self) {
        place(&mut self.fields);
        for action in &mut self.actions {
            place(&mut action.fields);
        }
    }
}

/// `currency_in` names a field among `fields`, those typed in beside it.
fn place(fields: &mut [Field]) {
    let codes: Vec<Vec<String>> = fields
        .iter()
        .map(|field| match (&field.currency, &field.currency_in) {
            (Some(code), _) => vec![code.clone()],
            (None, Some(other)) => fields
                .iter()
                .find(|f| &f.key == other)
                .map(|f| f.options.iter().map(|o| o.value.clone()).collect())
                .unwrap_or_default(),
            (None, None) => Vec::new(),
        })
        .collect();
    for (field, codes) in fields.iter_mut().zip(codes) {
        place(&mut field.look.list.fields);
        field.decimals = codes
            .into_iter()
            .map(|code| {
                let places = places(&code);
                (code, places)
            })
            .collect();
    }
}

impl Field {
    /// Why this field's currency settings make no sense among `beside`, the
    /// fields typed in with it, if they don't.
    pub(crate) fn bad_money(&self, beside: &[Field]) -> Option<String> {
        let (fixed, other) = (&self.currency, &self.currency_in);
        if self.kind != Kind::Money {
            return (fixed.is_some() || other.is_some())
                .then(|| "only `money` has a currency".to_string());
        }
        match (fixed, other) {
            (Some(code), None) => {
                (!is_code(code)).then(|| format!("`{code}` isn't a currency code, such as `USD`"))
            }
            (None, Some(other)) => {
                let codes = beside
                    .iter()
                    // The places of each code are worked out at boot.
                    .find(|f| &f.key == other && f.kind == Kind::Select && f.source.is_none());
                let Some(codes) = codes else {
                    return Some(format!(
                        "`currency_in` needs `{other}` to be a `select` of currency codes"
                    ));
                };
                if let Some(choice) = codes.options.iter().find(|o| !is_code(&o.value)) {
                    return Some(format!(
                        "`{}`, a choice of `{other}`, isn't a currency code",
                        choice.value
                    ));
                }
                // Amounts in different currencies can't be told apart by size.
                self.filterable
                    .then(|| "it can't be `filterable` in more than one currency".into())
            }
            _ => Some("it needs `currency` or `currency_in`, one of the two".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_each_currency_with_its_places() {
        assert_eq!(write(1250, "USD"), "12.50 USD");
        assert_eq!(write(5, "USD"), "0.05 USD");
        assert_eq!(write(-5, "EUR"), "-0.05 EUR");
        assert_eq!(write(150_000, "VND"), "150000 VND");
        assert_eq!(write(1234, "KWD"), "1.234 KWD");
        assert_eq!(write(i64::MIN, "USD"), "-92233720368547758.08 USD");
    }
}
