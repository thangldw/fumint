//! WebAssembly bindings. Results are JSON strings (see `fumint::json`) to avoid a serde
//! dependency; offsets `start16`/`end16` index JavaScript strings directly.

use fumint::vi::ToneStyle;
use fumint::{Checker, Config, Lang};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Fumint {
    checker: Checker,
}

fn parse_lang(lang: Option<String>) -> Result<Option<Lang>, JsError> {
    match lang.as_deref() {
        None | Some("") | Some("auto") => Ok(None),
        Some("vi") => Ok(Some(Lang::Vi)),
        Some("ja") => Ok(Some(Lang::Ja)),
        Some(other) => Err(JsError::new(&format!("unknown language: {other}"))),
    }
}

#[wasm_bindgen]
impl Fumint {
    /// `disabled`: rule names to turn off. `tone_style`: "auto" | "old" | "new".
    #[wasm_bindgen(constructor)]
    pub fn new(disabled: Option<Vec<String>>, tone_style: Option<String>) -> Fumint {
        let tone_style = match tone_style.as_deref() {
            Some("old") => ToneStyle::Old,
            Some("new") => ToneStyle::New,
            _ => ToneStyle::Auto,
        };
        Fumint {
            checker: Checker::new(Config {
                disabled: disabled.unwrap_or_default(),
                tone_style,
            }),
        }
    }

    /// JSON array of lints. `lang`: "vi" | "ja" | "auto" (default).
    pub fn lint(&self, text: &str, lang: Option<String>) -> Result<String, JsError> {
        let (lang, lints) = self
            .checker
            .lint(text, parse_lang(lang)?)
            .map_err(|e| JsError::new(&e))?;
        let chars: Vec<char> = text.chars().collect();
        let items: Vec<String> = lints
            .iter()
            .map(|l| fumint::json::lint(None, lang, &chars, l))
            .collect();
        Ok(format!("[{}]", items.join(",")))
    }

    /// `text` with the first suggestion of every lint applied.
    pub fn fix(&self, text: &str, lang: Option<String>) -> Result<String, JsError> {
        let (_, lints) = self
            .checker
            .lint(text, parse_lang(lang)?)
            .map_err(|e| JsError::new(&e))?;
        Ok(fumint::apply_first_suggestions(text, &lints))
    }

    /// JSON array of `{lang, name, description}` for every rule.
    pub fn rules() -> String {
        let mut items = Vec::new();
        for (lang, tag) in [(Lang::Vi, "vi"), (Lang::Ja, "ja")] {
            for r in Checker::rules(lang) {
                items.push(format!(
                    "{{\"lang\":\"{tag}\",\"name\":{},\"description\":{}}}",
                    fumint::json::string(r.name),
                    fumint::json::string(r.description)
                ));
            }
        }
        format!("[{}]", items.join(","))
    }
}
