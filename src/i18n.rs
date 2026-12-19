//! Explicit UI localisation. GDI rendering, protocol tokens, paths, game names,
//! typed text and format arguments are never searched for translatable phrases.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

// Register each language once: the enum, selector, persistence, catalogue and
// layout metadata all derive from this declaration. UI code is language-agnostic.
macro_rules! languages {
    ($first:ident => ($first_code:literal, $first_label:literal, $first_catalogue:expr, $first_separator:literal),
     $($variant:ident => ($code:literal, $label:literal, $catalogue:expr, $separator:literal)),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum Language {
            #[serde(rename = $first_code)]
            $first,
            $(#[serde(rename = $code)] $variant),*
        }

        impl Default for Language {
            fn default() -> Self { Self::$first }
        }

        impl Language {
            pub const ALL: &'static [Self] = &[Self::$first, $(Self::$variant),*];

            pub fn code(self) -> &'static str {
                match self { Self::$first => $first_code, $(Self::$variant => $code),* }
            }

            pub fn label(self) -> &'static str {
                match self { Self::$first => $first_label, $(Self::$variant => $label),* }
            }

            pub fn catalogue(self) -> &'static [(&'static str, &'static str)] {
                match self { Self::$first => $first_catalogue, $(Self::$variant => $catalogue),* }
            }

            pub fn summary_separator(self) -> &'static str {
                match self { Self::$first => $first_separator, $(Self::$variant => $separator),* }
            }
        }
    };
}

languages! {
    English => ("en", "English", &[], "  ·  "),
    Russian => ("ru", "Русский", include!("ru.rs"), "\n"),
}

static CURRENT_LANGUAGE: AtomicU8 = AtomicU8::new(Language::English as u8);

pub fn current_language() -> Language {
    Language::ALL.get(CURRENT_LANGUAGE.load(Ordering::Relaxed) as usize).copied().unwrap_or_default()
}

fn catalogue(language: Language) -> &'static HashMap<&'static str, &'static str> {
    type Catalogues = HashMap<Language, HashMap<&'static str, &'static str>>;
    static CATALOGUES: OnceLock<Catalogues> = OnceLock::new();
    &CATALOGUES.get_or_init(|| Language::ALL.iter().map(|language| (*language, language.catalogue().iter().copied().collect())).collect())[&language]
}

fn tr_for(language: Language, text: &str) -> &str {
    catalogue(language).get(text).copied().unwrap_or(text)
}

/// Only call on a known UI label, never on a user's name, file path or input.
pub fn tr(text: &str) -> &str {
    tr_for(current_language(), text)
}

/// Finite UI option registries are also consumed by the catalogue coverage test.
/// This API is intentionally separate from literal messages and user input.
pub fn labels<const N: usize>(keys: [&str; N]) -> [String; N] {
    keys.map(|key| tr(key).to_string())
}

/// Substitute named or positional values exactly once. Inserted values remain
/// verbatim, even when they contain braces, newlines or another message's text.
fn render(template: &str, values: &[(&str, String)]) -> Option<String> {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    let mut positional = 0;
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let mut field = String::new();
                loop {
                    match chars.next()? {
                        '}' => break,
                        '{' => return None,
                        ch => field.push(ch),
                    }
                }
                let key = field.split(':').next()?;
                let key = if key.is_empty() {
                    let k = positional.to_string();
                    positional += 1;
                    k
                } else {
                    key.to_string()
                };
                out.push_str(&values.iter().find(|(k, _)| *k == key)?.1);
            }
            '}' => return None,
            ch => out.push(ch),
        }
    }
    Some(out)
}

fn format_for(language: Language, english: &str, values: &[(&str, String)]) -> String {
    render(tr_for(language, english), values).or_else(|| render(english, values)).unwrap_or_else(|| english.to_string())
}

/// Values are formatted by Rust at the call site (including numeric formats).
/// Localisation never attempts to extract values from an already formatted string.
pub fn format_message(english: &str, values: &[(&str, String)]) -> String {
    format_for(current_language(), english, values)
}

fn preferences_path() -> PathBuf {
    crate::config_path().with_file_name("ui.toml")
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Preferences {
    language: Language,
}

fn load_at(path: &Path) -> Result<Language, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str::<Preferences>(&text).map(|p| p.language).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Language::English),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn initialise() {
    CURRENT_LANGUAGE.store(load_at(&preferences_path()).unwrap_or_default() as u8, Ordering::Relaxed);
}

/// Update only the separate UI preferences. A damaged mouse config is not read,
/// rendered or overwritten. Keep unknown UI preference keys for future versions.
fn save_at(path: &Path, language: Language) -> Result<(), String> {
    let mut document = match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str::<toml::Table>(&text).map_err(|e| format!("{}: {e}", path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    document.insert("language".into(), toml::Value::String(language.code().into()));
    let text = toml::to_string(&document).map_err(|e| e.to_string())?;
    let parent = path.parent().ok_or("UI preferences have no parent directory")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temporary = parent.join(format!(".ui-{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e| e.to_string())?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(())
}

pub fn save_language(language: Language) -> Result<(), String> {
    save_at(&preferences_path(), language)?;
    CURRENT_LANGUAGE.store(language as u8, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_values_are_verbatim_and_never_reinterpreted() {
        for value in ["Power", "Settings", "4000 Hz", "Profile: Power", "{name}\nSettings", r"C:\Games\Power.exe", "Игра 🎮"] {
            assert_eq!(format_for(Language::Russian, "Profile: {}", &[("0", value.into())]), format!("Профиль: {value}"));
            assert_eq!(format_for(Language::English, "Profile: {}", &[("0", value.into())]), format!("Profile: {value}"));
        }
        assert_eq!(tr_for(Language::Russian, "Settings"), "Настройки");
        assert_eq!(render("{}%{}", &[("0", "50".into()), ("1", " charging".into())]), Some("50% charging".into()));
        assert_eq!(render("{{{name}}}", &[("name", "{text}".into())]), Some("{{text}}".into()));
    }

    #[test]
    fn new_mouse_assignments_keep_their_values_in_russian() {
        let ru = Language::Russian;
        assert_eq!(format_for(ru, "Side button {n}", &[("n", "12".into())]), "Боковая кнопка 12");
        assert_eq!(format_for(ru, "Numpad {k}", &[("k", "enter".into())]), "Цифровой блок: enter");
        assert_eq!(format_for(ru, "Unnamed function ({})", &[("0", "02020091000000".into())]), "Функция без названия (02020091000000)");
    }

    #[test]
    fn translated_templates_reference_existing_values() {
        for (en, ru) in Language::ALL.iter().flat_map(|language| language.catalogue()) {
            fn keys(template: &str) -> Vec<String> {
                let mut values = Vec::new();
                let mut remaining = template;
                let mut positional = 0;
                while let Some(start) = remaining.find('{') {
                    let end = remaining[start..].find('}').unwrap() + start;
                    let key = remaining[start + 1..end].split(':').next().unwrap();
                    let key = if key.is_empty() {
                        let k = positional.to_string();
                        positional += 1;
                        k
                    } else {
                        key.to_string()
                    };
                    values.push(key);
                    remaining = &remaining[end + 1..];
                }
                values
            }
            let values: Vec<_> = keys(en).into_iter().map(|k| (k, "value".to_string())).collect();
            let values: Vec<_> = values.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            assert!(render(ru, &values).is_some(), "translation placeholders do not match {en:?}: {ru:?}");
        }
    }

    #[test]
    fn language_registry_drives_preferences_and_metadata() {
        let mut codes = std::collections::HashSet::new();
        for (index, language) in Language::ALL.iter().copied().enumerate() {
            assert_eq!(language as usize, index);
            assert!(codes.insert(language.code()));
            assert!(!language.label().is_empty());
            assert!(!language.summary_separator().is_empty());
            let text = format!("language = {:?}", language.code());
            assert_eq!(toml::from_str::<Preferences>(&text).unwrap().language, language);
            assert_eq!(toml::Value::try_from(language).unwrap().as_str(), Some(language.code()));
        }
    }

    #[test]
    fn count_messages_preserve_every_count_without_suffix_fragments() {
        for language in Language::ALL.iter().copied() {
            for count in [0, 1, 2, 5, 21, 22, 25] {
                for template in ["Installed games found: {n}", "Custom assignments: {n}; remaining buttons use the Normal layout"] {
                    let text = format_for(language, template, &[("n", count.to_string())]);
                    assert!(text.contains(&count.to_string()));
                    assert!(!text.contains('{'));
                }
            }
        }
    }

    #[test]
    fn preferences_are_separate_atomic_and_preserve_unknown_keys() {
        let dir = std::env::temp_dir().join(format!("freenapse-ui-preferences-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ui.toml");
        let mouse = dir.join("config.toml");
        std::fs::write(&mouse, "not valid TOML; do not overwrite").unwrap();
        assert_eq!(load_at(&path).unwrap(), Language::English);
        save_at(&path, Language::Russian).unwrap();
        assert_eq!(load_at(&path).unwrap(), Language::Russian);
        std::fs::write(&path, "language = 'ru'\nfuture = 42\n").unwrap();
        save_at(&path, Language::English).unwrap();
        assert_eq!(load_at(&path).unwrap(), Language::English);
        let doc: toml::Table = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(doc["future"].as_integer(), Some(42));
        assert_eq!(std::fs::read_to_string(&mouse).unwrap(), "not valid TOML; do not overwrite");
        std::fs::write(&path, "invalid [").unwrap();
        assert!(save_at(&path, Language::Russian).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "invalid [");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&mouse).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }
}

#[cfg(test)]
mod coverage;
