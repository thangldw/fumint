//! WebAssembly bindings. Results are JSON strings (see `fumint::json`) to avoid a serde
//! dependency; offsets `start16`/`end16` index JavaScript strings directly.

use fumint::vi::ToneStyle;
use fumint::doc::Format;
use fumint::{Checker, Config, Lang};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Fumint {
    checker: Checker,
}

fn parse_lang(lang: Option<String>) -> Result<Option<Lang>, JsError> {
    match lang.as_deref() {
        None | Some("") | Some("auto") => Ok(None),
        Some(other) => Lang::parse(other)
            .map(Some)
            .ok_or_else(|| JsError::new(&format!("unknown language: {other}"))),
    }
}

fn format(markdown: Option<bool>) -> Format {
    if markdown == Some(true) {
        Format::Markdown
    } else {
        Format::Plain
    }
}

#[wasm_bindgen]
impl Fumint {
    /// `disabled`: rule names to turn off. `tone_style`: "auto" | "old" | "new".
    /// `words`: never flagged. `explain_vi`: explain Japanese findings in Vietnamese.
    /// `preset`: "strict" | "casual" | "technical" | "official" | "business".
    /// `dialect`: English spelling, "american" (default) | "british" | "australian" |
    /// "canadian" | "indian".
    #[wasm_bindgen(constructor)]
    pub fn new(
        disabled: Option<Vec<String>>,
        tone_style: Option<String>,
        words: Option<Vec<String>>,
        explain_vi: Option<bool>,
        preset: Option<String>,
        dialect: Option<String>,
    ) -> Fumint {
        let tone_style = match tone_style.as_deref() {
            Some("old") => ToneStyle::Old,
            Some("new") => ToneStyle::New,
            _ => ToneStyle::Auto,
        };
        let config = Config {
            disabled: disabled.unwrap_or_default(),
            tone_style,
            words: words.unwrap_or_default(),
            explain_vi: explain_vi.unwrap_or(false),
            dialect: dialect
                .as_deref()
                .and_then(fumint::Dialect::parse)
                .unwrap_or_default(),
            ..Config::default()
        };
        // An unknown preset name is ignored, like an unknown rule name.
        let config = match preset.as_deref().and_then(fumint::Preset::parse) {
            Some(p) => config.with_preset(p),
            None => config,
        };
        Fumint {
            checker: Checker::new(config),
        }
    }

    /// JSON array of findings. `lang`: "vi" | "ja" | "auto" (default, per paragraph).
    pub fn lint(
        &self,
        text: &str,
        lang: Option<String>,
        markdown: Option<bool>,
    ) -> Result<String, JsError> {
        let found = self
            .checker
            .check(text, parse_lang(lang)?, format(markdown))
            .map_err(|e| JsError::new(&e))?;
        let chars: Vec<char> = text.chars().collect();
        let items: Vec<String> = found
            .iter()
            .map(|f| fumint::json::finding(None, &chars, f))
            .collect();
        Ok(format!("[{}]", items.join(",")))
    }

    /// `text` with the first suggestion of every finding applied.
    pub fn fix(
        &self,
        text: &str,
        lang: Option<String>,
        markdown: Option<bool>,
    ) -> Result<String, JsError> {
        let found = self
            .checker
            .check(text, parse_lang(lang)?, format(markdown))
            .map_err(|e| JsError::new(&e))?;
        Ok(fumint::fix(text, &found))
    }

    /// JSON array of `{lang, name, description}` for every rule.
    pub fn rules() -> String {
        let mut items = Vec::new();
        for lang in Lang::ALL {
            let tag = lang.code();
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
