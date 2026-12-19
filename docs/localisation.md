# Localisation

Settings → Interface language selects English or Russian. English is the
default when no UI preference exists. This preference belongs to the app,
not an onboard profile: `ui.toml` is stored beside the mouse configuration
files (in `%APPDATA%\freenapse`, or beside the executable in portable mode).

Changing language writes only that preference, then rebuilds the settings
window and refreshes the tray tooltip. It does not reload, validate or write
the mouse config, reset a game profile, or queue HID operations. Preference
writes use a temporary file and rename; a malformed existing UI preference
file is left untouched and the error is displayed. Unknown preference keys
are retained. CLI output, diagnostic logs and low-level errors remain English.

## Translations

`src/ru.json` maps canonical English UI messages to Russian. Run:

```text
python tools/generate_translations.py
cargo fmt
```

This regenerates `src/ru.rs`. The JSON and generated Rust are committed so
building the executable needs neither Python nor new dependencies. Tests
validate placeholder names against the English messages.

Use `i18n::tr("known UI label")` for fixed labels. For a formatted message,
pass its exact English template and each value explicitly:

```rust,ignore
format_message("Profile: {}", &[("0", game_name.clone())])
format_message("Firmware {a}.{b}", &[("a", major.to_string()), ("b", minor.to_string())])
```

Named fields and positional fields are supported. Format numbers at the call
site (for example `format!("{:04x}", product_id)`). Inserted values are copied
verbatim; their contents are never interpreted as templates or translated.
Do not pass game names, macro names, user-entered text, executable names,
paths, registry keys, configuration keys or protocol values to `tr`.
Rendering helpers do not translate anything implicitly.

Long segmented option groups wrap onto additional rows while retaining
their original option indexes. Russian game summaries use two lines so
both the inherited DPI setting and polling rate remain readable.

## Validation

Unit tests cover literal argument preservation (including braces and line
breaks), placeholders in the catalogue, missing preferences, both saved
languages, replacement of an existing preferences file, unknown future keys,
malformed preferences, and preservation of a deliberately invalid mouse
config. The ordinary protocol/golden tests remain unchanged.

Visual checks should include all settings pages, a narrow window, switching
both ways, reopening the window, and game/macro names equal to English UI
labels (such as `Power` and `Settings`). These names must remain unchanged.
Hardware writes, wireless reconnects and macro playback require separate
hardware acceptance; localisation tests do not establish those behaviours.
