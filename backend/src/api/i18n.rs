//! Backend i18n for server-rendered documents (PDF, ICS): the single source of
//! truth is the frontend locale file, embedded at compile time. Keys are
//! dotted paths into that JSON; `{placeholder}` tokens in the resolved value
//! are substituted by the caller. The domain layer stays language-agnostic
//! and only ever receives final strings.

use serde_json::Value;
use std::sync::OnceLock;

const FR_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../frontend/src/i18n/locales/fr.json"
));

fn locale() -> &'static Value {
    static LOCALE: OnceLock<Value> = OnceLock::new();
    LOCALE.get_or_init(|| serde_json::from_str(FR_JSON).expect("embedded locale is valid JSON"))
}

/// Resolves a dotted key (`registers.etatDate.dueDate`) and substitutes
/// `{placeholder}` tokens. An unknown key returns the key itself: a missing
/// label is visible in the rendered document instead of crashing the export.
pub fn t(key: &str, params: &[(&str, &str)]) -> String {
    let mut current = locale();
    for segment in key.split('.') {
        current = match current.get(segment) {
            Some(value) => value,
            None => return key.to_string(),
        };
    }
    let mut text = current.as_str().unwrap_or(key).to_string();
    for (placeholder, value) in params {
        text = text.replace(&format!("{{{placeholder}}}"), value);
    }
    text
}
