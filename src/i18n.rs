//! Explicit UI localisation. GDI rendering, protocol tokens, paths, game names,
//! typed text and format arguments are never searched for translatable phrases.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ru")]
    Russian,
}

static RUSSIAN: AtomicBool = AtomicBool::new(false);

pub fn is_russian() -> bool {
    RUSSIAN.load(Ordering::Relaxed)
}

fn catalogue() -> &'static HashMap<&'static str, &'static str> {
    static CATALOGUE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    CATALOGUE.get_or_init(|| crate::ru::RU.iter().copied().collect())
}

fn tr_for(language: Language, text: &str) -> &str {
    if language == Language::Russian { catalogue().get(text).copied().unwrap_or(text) } else { text }
}

/// Only call on a known UI label, never on a user's name, file path or input.
pub fn tr(text: &str) -> &str {
    tr_for(if is_russian() { Language::Russian } else { Language::English }, text)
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
    format_for(if is_russian() { Language::Russian } else { Language::English }, english, values)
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
    RUSSIAN.store(load_at(&preferences_path()).unwrap_or_default() == Language::Russian, Ordering::Relaxed);
}

/// Update only the separate UI preferences. A damaged mouse config is not read,
/// rendered or overwritten. Keep unknown UI preference keys for future versions.
fn save_at(path: &Path, language: Language) -> Result<(), String> {
    let mut document = match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str::<toml::Table>(&text).map_err(|e| format!("{}: {e}", path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    document.insert("language".into(), toml::Value::String(if language == Language::Russian { "ru" } else { "en" }.into()));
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
    RUSSIAN.store(language == Language::Russian, Ordering::Relaxed);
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
    fn translated_templates_reference_existing_values() {
        for (en, ru) in crate::ru::RU {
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
