//! "make it structurally impossible, to drop this shit."
//! "i want to prevent entire categories of error dropping and swallowing"
//!
//! 「[Opus 5.6] Reads laye's own source and names each place that loses why something failed. clippy.toml」
//! 「[Opus 5.6] refuses the methods that do; here is what it does not see: a failure that is a text, and a」
//! 「[Opus 5.6] pattern that looks at the success alone.」

use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::{self, Visit};

#[derive(Debug, PartialEq)]
pub struct Lost {
    pub line: usize,
    pub how: &'static str,
}

#[derive(Default)]
struct Reads {
    lost: Vec<Lost>,
}

impl Reads {
    fn lost(&mut self, at: &impl Spanned, how: &'static str) {
        self.lost.push(Lost { line: at.span().start().line, how });
    }
}

/// 「[Opus 5.6] What only the tests build is not laye: a test may look at the success alone.」
fn in_tests(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("test")
            || attr.path().segments.last().is_some_and(|last| last.ident == "test")
            || matches!(&attr.meta, syn::Meta::List(list) if list.path.is_ident("cfg") && list.tokens.to_string() == "test")
    })
}

fn last(path: &syn::Path) -> Option<&syn::PathSegment> {
    path.segments.last()
}

/// 「[Opus 5.6] A type that says why in words alone, or not at all.」
fn is_text(ty: &syn::Type) -> bool {
    match ty {
        syn::Type::Path(path) => last(&path.path).is_some_and(|last| last.ident == "String"),
        syn::Type::Reference(to) => matches!(&*to.elem, syn::Type::Path(path) if path.path.is_ident("str")),
        syn::Type::Tuple(tuple) => tuple.elems.is_empty() || tuple.elems.iter().any(is_text),
        _ => false,
    }
}

fn is_ok(pat: &syn::Pat) -> bool {
    match pat {
        syn::Pat::TupleStruct(it) => last(&it.path).is_some_and(|last| last.ident == "Ok"),
        syn::Pat::Tuple(tuple) => tuple.elems.iter().any(is_ok),
        _ => false,
    }
}

/// 「[Opus 5.6] `_`, and a name that begins with it: either says that it is not looked at.」
fn is_nothing(pat: &syn::Pat) -> bool {
    match pat {
        syn::Pat::Wild(_) | syn::Pat::Rest(_) => true,
        syn::Pat::Ident(named) => named.ident.to_string().starts_with('_'),
        _ => false,
    }
}

/// 「[Opus 5.6] `Err(_)`: that it failed is seen, and why is not.」
fn is_err_of_nothing(pat: &syn::Pat) -> bool {
    match pat {
        syn::Pat::TupleStruct(it) => {
            last(&it.path).is_some_and(|last| last.ident == "Err")
                && it.elems.iter().all(is_nothing)
        }
        syn::Pat::Or(any) => any.cases.iter().any(is_err_of_nothing),
        syn::Pat::Tuple(tuple) => tuple.elems.iter().any(is_err_of_nothing),
        _ => false,
    }
}

/// 「[Opus 5.6] That an Error is told to nobody is decided in one place, laye-said (Words, theirs).」
pub const ANSWERED: &str = "`.answered()` keeps an Error from being told: laye-said decides that";
/// 「[Opus 5.6] That place.」
pub const DECIDES: &str = "crates/laye-said/src/lib.rs";

const TAKES_WHY: [&str; 5] = ["map_err", "unwrap_or_else", "or_else", "map_or_else", "inspect_err"];

impl<'ast> Visit<'ast> for Reads {
    fn visit_item_mod(&mut self, it: &'ast syn::ItemMod) {
        if !in_tests(&it.attrs) {
            visit::visit_item_mod(self, it);
        }
    }

    fn visit_item_fn(&mut self, it: &'ast syn::ItemFn) {
        if !in_tests(&it.attrs) {
            visit::visit_item_fn(self, it);
        }
    }

    fn visit_path_segment(&mut self, it: &'ast syn::PathSegment) {
        if it.ident == "Result"
            && let syn::PathArguments::AngleBracketed(of) = &it.arguments
            && let Some(syn::GenericArgument::Type(why)) = of.args.iter().nth(1)
            && is_text(why)
        {
            self.lost(it, "it fails with a text, and is no Error");
        }
        visit::visit_path_segment(self, it);
    }

    fn visit_expr_let(&mut self, it: &'ast syn::ExprLet) {
        if is_ok(&it.pat) {
            self.lost(it, "`let Ok(..) =` looks at the success alone");
        }
        visit::visit_expr_let(self, it);
    }

    fn visit_local(&mut self, it: &'ast syn::Local) {
        if is_ok(&it.pat) {
            self.lost(it, "`let Ok(..) = .. else` looks at the success alone");
        }
        visit::visit_local(self, it);
    }

    fn visit_arm(&mut self, it: &'ast syn::Arm) {
        if is_err_of_nothing(&it.pat) {
            self.lost(&it.pat, "`Err(_)` does not look at why");
        }
        visit::visit_arm(self, it);
    }

    fn visit_expr_match(&mut self, it: &'ast syn::ExprMatch) {
        if it.arms.iter().any(|arm| is_ok(&arm.pat))
            && let Some(rest) = it.arms.iter().find(|arm| matches!(arm.pat, syn::Pat::Wild(_)))
        {
            self.lost(&rest.pat, "`_ =>` beside `Ok(..)` does not look at why");
        }
        visit::visit_expr_match(self, it);
    }

    fn visit_expr_method_call(&mut self, it: &'ast syn::ExprMethodCall) {
        let first = it.args.first();
        if TAKES_WHY.iter().any(|name| it.method == name)
            && let Some(syn::Expr::Closure(closure)) = first
            && closure.inputs.first().is_some_and(is_nothing)
        {
            self.lost(&it.method, "`|_|` is handed why, and drops it");
        }
        if it.method == "answered" && it.args.is_empty() {
            self.lost(&it.method, ANSWERED);
        }
        visit::visit_expr_method_call(self, it);
    }
}

/// 「[Opus 5.6] Where `source` loses why something failed.」
pub fn lost_in(source: &str) -> Result<Vec<Lost>, syn::Error> {
    let file = syn::parse_file(source)?;
    let mut reads = Reads::default();
    if !in_tests(&file.attrs) {
        reads.visit_file(&file);
    }
    Ok(reads.lost)
}

/// 「[Opus 5.6] Each `.rs` under `at`.」
pub fn sources(at: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for one in std::fs::read_dir(at)? {
        let path = one?.path();
        if path.is_dir() {
            found.extend(sources(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use std::path::Path;

    use super::{ANSWERED, DECIDES, lost_in, sources};

    #[test]
    fn each_way_of_losing_why_is_named_where_it_stands() {
        for (source, lost) in [
            ("fn a() -> Result<u8, String> { Ok(1) }", 1),
            ("fn a() -> Result<u8, &'static str> { Ok(1) }", 1),
            ("fn a() -> Result<u8, ()> { Ok(1) }", 1),
            ("fn a() -> Result<u8, (u16, String)> { Ok(1) }", 1),
            ("fn a() { if let Ok(n) = b() { c(n) } }", 1),
            ("fn a() { let Ok(n) = b() else { return }; c(n) }", 1),
            ("fn a() { match b() { Ok(n) => c(n), Err(_) => {} } }", 1),
            ("fn a() { match b() { Ok(n) => c(n), _ => {} } }", 1),
            ("fn a() -> Result<u8> { b().map_err(|_| broke(\"b\")) }", 1),
            ("fn a() -> Result<u8> { b().map_err(|_e| broke(\"b\")) }", 1),
            ("fn a() { match b() { Ok(n) => c(n), Err(_e) => {} } }", 1),
            ("fn a() { let (Ok(n), Ok(m)) = (b(), b()) else { return }; c(n, m) }", 1),
            ("fn a() { b().answered(); }", 1),
            ("fn a() { b().answered(now()); }", 0),
            ("fn a() -> Result<u8> { b().map_err(|e| broke(e.to_string())) }", 0),
            ("fn a() -> HashMap<String, String> { b() }", 0),
            ("fn a() { match b() { Ok(n) => c(n), Err(why) => why.tell() } }", 0),
            ("fn a() { match b() { Some(n) => c(n), _ => {} } }", 0),
            ("#[cfg(test)] mod tests { fn a() { let Ok(n) = b() else { return }; } }", 0),
        ] {
            assert_eq!(lost_in(source).unwrap().len(), lost, "{source}");
        }
    }

    // "the most serious rule in my codebase keeps getting shafted everywhere."
    #[test]
    fn laye_loses_no_error() {
        let laye = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
        let mut lost = Vec::new();
        for of in ["crates", "cflaye/src"] {
            for file in sources(&laye.join(of)).unwrap() {
                let here = file.strip_prefix(&laye).unwrap().to_path_buf();
                if here.components().any(|part| part.as_os_str() == "tests") {
                    continue;
                }
                let source = std::fs::read_to_string(&file).unwrap();
                let found = lost_in(&source).unwrap_or_else(|e| panic!("{} does not read: {e}", here.display()));
                let decides = here == Path::new(DECIDES);
                let found = found.into_iter().filter(|one| !(decides && one.how == ANSWERED));
                lost.extend(found.map(|one| format!("{}:{}: {}", here.display(), one.line, one.how)));
            }
        }
        assert!(lost.is_empty(), "{} places lose why something failed:\n{}", lost.len(), lost.join("\n"));
    }
}
