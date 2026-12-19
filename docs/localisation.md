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

This regenerates each `src/<code>.rs` catalogue expression from its JSON
source. Both are committed, so building the executable needs no Python.
Runtime dependencies are unchanged; syntax auditing uses test-only dependencies.

To add another language, create `src/<code>.json`, run the generator, and add
one entry to the `languages!` registry in `src/i18n.rs`. Each entry supplies its
enum variant, persistent code, native display name, catalogue expression
(`include!("<code>.rs")`), and game-summary separator. The registry generates
the language selector, serialization and catalogue lookup. No UI branches or
changes to `lib.rs` are needed. English is the first entry and uses source keys.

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

Finite dynamic option lists use `labels(REGISTRY)` (or a mapped registry)
and register their actual source values in `dynamic_translation_keys`.
Count messages use neutral wording such as `Installed games found: {n}`;
never append an English plural suffix to a translated fragment. Russian
instructions use the polite form. Successful-write banners choose headline
or detail by the operation, before translation.

Long segmented option groups wrap onto additional rows while retaining
their original option indexes. Russian game summaries use two lines so
both the inherited DPI setting and polling rate remain readable. This choice
comes from the language registry's layout metadata.

## Validation

Unit tests cover literal argument preservation (including braces and line
breaks), placeholders in the catalogue, missing preferences, both saved
languages, replacement of an existing preferences file, unknown future keys,
malformed preferences, and preservation of a deliberately invalid mouse
config. Registry metadata and neutral count wording are checked for every
registered language (counts 0, 1, 2, 5, 21, 22 and 25).

The catalogue audit parses production Rust syntax, including translation
calls within macro arguments. It compares all literal `tr`/`format_message`
keys and the finite category, playback, colour and curve-mode registries
against every translated catalogue, rejecting missing, unused and duplicate
keys. Unregistered dynamic calls fail rather than bypassing coverage. It also
checks that committed Rust catalogues match their JSON sources. Run these
checks with the ordinary `cargo test`; placeholder validation and existing
protocol/golden tests run alongside them.

Visual checks should include all settings pages, a narrow window, switching
both ways, reopening the window, and game/macro names equal to English UI
labels (such as `Power` and `Settings`). These names must remain unchanged.
Hardware writes, wireless reconnects and macro playback require separate
hardware acceptance; localisation tests do not establish those behaviours.
