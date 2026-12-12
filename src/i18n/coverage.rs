//! Audit production translation calls as Rust syntax, not text/regex. Dynamic
//! options are read from the same registries that produce their actual UI labels.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use syn::visit::{self, Visit};
use syn::{Attribute, Expr, ExprCall, ItemFn, ItemMod, Lit};

use super::Language;

#[derive(Default)]
struct Calls {
    literal: BTreeSet<String>,
    registries: BTreeSet<String>,
    errors: Vec<String>,
}

fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| attr.path().is_ident("cfg") && attr.parse_args::<syn::Path>().is_ok_and(|path| path.is_ident("test")))
}

// Only finite, named registries are allowed through labels(); an unregistered
// dynamic translation fails the test instead of silently bypassing coverage.
fn registry_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(path) => path.path.get_ident().map(ToString::to_string),
        Expr::MethodCall(call) if call.method == "map" => registry_name(&call.receiver),
        _ => None,
    }
}

impl<'ast> Visit<'ast> for Calls {
    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        // syn leaves macro arguments as tokens. Inspect call-shaped subtrees so
        // keys inside vec![...], format!(...) and nested macros count as well.
        fn tokens(calls: &mut Calls, stream: proc_macro2::TokenStream) {
            let parts: Vec<_> = stream.into_iter().collect();
            let mut index = 0;
            while index < parts.len() {
                if let proc_macro2::TokenTree::Ident(name) = &parts[index] {
                    if matches!(name.to_string().as_str(), "tr" | "format_message" | "labels") {
                        if let Some(proc_macro2::TokenTree::Group(args)) = parts.get(index + 1) {
                            if args.delimiter() == proc_macro2::Delimiter::Parenthesis {
                                let call = proc_macro2::TokenStream::from_iter(parts[index..=index + 1].iter().cloned());
                                calls.visit_expr_call(&syn::parse2::<ExprCall>(call).unwrap());
                                index += 2;
                                continue;
                            }
                        }
                    }
                }
                if let proc_macro2::TokenTree::Group(group) = &parts[index] {
                    tokens(calls, group.stream());
                }
                index += 1;
            }
        }
        tokens(self, node.tokens.clone());
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        if !test_only(&node.attrs) {
            visit::visit_item_fn(self, node);
        }
    }

    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if !test_only(&node.attrs) {
            visit::visit_item_mod(self, node);
        }
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(path) = &*call.func {
            let name = path.path.segments.last().unwrap().ident.to_string();
            if matches!(name.as_str(), "tr" | "format_message") {
                match call.args.first() {
                    Some(Expr::Lit(literal)) => match &literal.lit {
                        Lit::Str(key) => {
                            self.literal.insert(key.value());
                        }
                        _ => self.errors.push(format!("{name} requires a string literal key")),
                    },
                    _ => self.errors.push(format!("dynamic {name} call: use a finite labels() registry")),
                }
            } else if name == "labels" {
                match call.args.first().and_then(registry_name) {
                    Some(name) => {
                        self.registries.insert(name);
                    }
                    None => self.errors.push("labels() requires a named finite registry".into()),
                }
            }
        }
        visit::visit_expr_call(self, call);
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn production_keys() -> BTreeSet<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    files.sort();
    let mut calls = Calls::default();
    for file in files {
        // The localisation engine and its tests consume variable keys by design.
        // Generated catalogue files are expressions, not Rust modules.
        if file == root.join("i18n.rs")
            || file.starts_with(root.join("i18n"))
            || Language::ALL.iter().any(|language| file == root.join(format!("{}.rs", language.code())))
        {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let syntax = syn::parse_file(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        calls.visit_file(&syntax);
    }
    assert!(calls.errors.is_empty(), "uncovered translation calls: {:#?}", calls.errors);
    let registries: BTreeMap<_, _> = crate::ui::dynamic_translation_keys().into_iter().collect();
    let declared: BTreeSet<_> = registries.keys().map(|name| name.to_string()).collect();
    assert_eq!(calls.registries, declared, "register all dynamic UI label sources; remove unused registries");
    calls.literal.extend(registries.values().flatten().map(|key| key.to_string()));
    calls.literal
}

fn differences(used: &BTreeSet<String>, translated: &BTreeSet<String>) -> (Vec<String>, Vec<String>) {
    (used.difference(translated).cloned().collect(), translated.difference(used).cloned().collect())
}

#[test]
fn every_catalogue_matches_exactly_the_production_keys() {
    let used = production_keys();
    // English uses the literal source as its catalogue. All registered translated
    // languages must supply exactly the same live keys, including dynamic ones.
    for language in Language::ALL.iter().copied().filter(|language| *language != Language::default()) {
        let table = language.catalogue();
        let keys: BTreeSet<String> = table.iter().map(|(key, _)| key.to_string()).collect();
        assert_eq!(keys.len(), table.len(), "duplicate keys in {}", language.code());
        let (missing, unused) = differences(&used, &keys);
        assert!(missing.is_empty() && unused.is_empty(), "{} missing keys:\n{missing:#?}\n{} unused keys:\n{unused:#?}", language.code(), language.code());
    }
}

#[test]
fn generated_catalogues_match_the_json_sources() {
    for language in Language::ALL.iter().copied().filter(|language| *language != Language::default()) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(format!("{}.json", language.code()));
        let json: BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let compiled: BTreeMap<_, _> = language.catalogue().iter().map(|(en, translated)| (en.to_string(), translated.to_string())).collect();
        assert_eq!(json, compiled, "regenerate the {} catalogue", language.code());
    }
}

#[test]
fn coverage_ignores_comments_but_rejects_unregistered_dynamic_calls() {
    let source = r###"
        fn ui() {
            // tr("not a key");
            tr(r#"Raw label"#);
            format_message("Line\n{n}", &[]);
            labels(COLOURS.map(|(label, _)| label));
            vec![format!("{}", tr("Inside macro"))];
            tr(user_input);
        }
        #[cfg(test)] mod tests { fn example() { tr("test fixture"); } }
    "###;
    let mut calls = Calls::default();
    calls.visit_file(&syn::parse_file(source).unwrap());
    assert_eq!(calls.literal, BTreeSet::from(["Raw label".into(), "Line\n{n}".into(), "Inside macro".into()]));
    assert_eq!(calls.registries, BTreeSet::from(["COLOURS".into()]));
    assert_eq!(calls.errors.len(), 1);
    let used = BTreeSet::from(["Live key".to_string()]);
    assert_eq!(differences(&used, &BTreeSet::new()).0, vec!["Live key"]);
    assert_eq!(differences(&used, &BTreeSet::from(["Live key".into(), "Dead key".into()])).1, vec!["Dead key"]);
}
