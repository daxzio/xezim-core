//! Escaped identifiers that spell a hierarchical path (§5.6.1).
//!
//! Elaborated names live in one flat, dot-separated namespace. `\u.q ` is a
//! simple name, but in a module with an instance `u` its flat spelling is also
//! that of the net `q` in `u`, and the two would share storage. Netlists name
//! nets this way (`\inst.port `).
//!
//! Such a name is kept with [`ESCAPED_DOT`] in place of its dots. Only a name
//! that opens with an instance or a labelled block of its own module is; any
//! other keeps its spelling. [`display_name`] restores the source spelling.

use crate::lexer::token::TokenKind as K;
use crate::lexer::{Lexer, TokenStream};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;

/// Stands for a `.` inside an escaped name (U+2024, ONE DOT LEADER).
pub const ESCAPED_DOT: char = '\u{2024}';

thread_local! {
    /// The names, as written, that this thread's compilation respells.
    static RESPELLED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Forget the names of an earlier compilation.
pub fn clear() {
    RESPELLED.with(|r| r.borrow_mut().clear());
}

/// Record the clashing names of a source text ahead of its parse, so that a
/// file read earlier spells a later file's names (a port connection, a
/// hierarchical reference) the same way.
pub fn scan_source(source: &str, path: Option<&str>) {
    let dotted = source.match_indices('\\').any(|(at, _)| {
        source.as_bytes()[at + 1..]
            .iter()
            .take_while(|b| !b.is_ascii_whitespace())
            .any(|&b| b == b'.')
    });
    if dotted {
        record(&Lexer::new_for_file(source, path).tokenize());
    }
}

/// Record the clashing names of one token stream.
pub(crate) fn record(tokens: &TokenStream<'_>) {
    let is_dotted =
        |i: usize| tokens.get(i).is_some_and(|t| t.kind == K::EscapedIdentifier && tokens.text(t).contains('.'));
    if !(0..tokens.len()).any(is_dotted) {
        return;
    }
    let kind = |i: usize| tokens.get(i).map(|t| t.kind);
    let is_name = |i: usize| matches!(kind(i), Some(K::Identifier | K::EscapedIdentifier));
    let mut scopes: HashSet<String> = HashSet::new();
    let mut dotted: HashSet<String> = HashSet::new();
    for i in 0..tokens.len() {
        match kind(i) {
            Some(K::Identifier | K::EscapedIdentifier) => {
                let text = tokens.text_at(i);
                let name = bare(&text);
                if is_dotted(i) {
                    dotted.insert(name.to_string());
                }
                let before = i.checked_sub(1).and_then(kind);
                // `m u (`, `m #(...) u [3:0] (`, `m u (...), v (`.
                let instance = matches!(kind(i + 1), Some(K::LParen | K::LBracket))
                    && (matches!(before, Some(K::RParen | K::Comma))
                        || i.checked_sub(1).is_some_and(is_name));
                // `begin : g`, `g : begin`.
                let label = (before == Some(K::Colon)
                    && i.checked_sub(2).and_then(kind) == Some(K::KwBegin))
                    || (kind(i + 1) == Some(K::Colon) && kind(i + 2) == Some(K::KwBegin));
                if instance || label {
                    scopes.insert(name.to_string());
                }
            }
            Some(K::KwEndmodule | K::KwEndinterface | K::KwEndprogram) => {
                RESPELLED.with(|r| {
                    r.borrow_mut()
                        .extend(dotted.drain().filter(|name| opens_with_scope(name, &scopes)));
                });
                scopes.clear();
            }
            _ => {}
        }
    }
}

/// Whether a leading part of `name` names one of `scopes`: `u` or `g[0]` (of
/// the block `g`) in `u.q` and `g[0].q`.
fn opens_with_scope(name: &str, scopes: &HashSet<String>) -> bool {
    name.match_indices('.').any(|(at, _)| {
        let head = &name[..at];
        scopes.contains(head)
            || (head.ends_with(']')
                && head
                    .find('[')
                    .is_some_and(|open| scopes.contains(&head[..open])))
    })
}

fn bare(text: &str) -> &str {
    text.strip_prefix('\\').unwrap_or(text)
}

/// The name an identifier token's text stands for: without the backslash,
/// and respelled if it clashes.
pub(crate) fn identifier_name(text: &str) -> Cow<'_, str> {
    let name = bare(text);
    if name.contains('.') && RESPELLED.with(|r| r.borrow().contains(name)) {
        return Cow::Owned(name.replace('.', "\u{2024}"));
    }
    Cow::Borrowed(name)
}

/// A name or path with the dots the source has, without backslashes.
pub fn display_name(name: &str) -> Cow<'_, str> {
    if name.contains(ESCAPED_DOT) {
        Cow::Owned(name.replace(ESCAPED_DOT, "."))
    } else {
        Cow::Borrowed(name)
    }
}

/// The flat name of a path that holds escaped parts with dots (`t.\u.q `).
/// `None` when it holds none.
pub fn flat_path(path: &str) -> Option<String> {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    let mut respelled = false;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let part = &rest[at + 1..];
        let end = part.find(char::is_whitespace).unwrap_or(part.len());
        respelled |= part[..end].contains('.');
        out.push_str(&part[..end].replace('.', "\u{2024}"));
        rest = part[end..].trim_start();
    }
    out.push_str(rest);
    respelled.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_after(source: &str, text: &str) -> String {
        clear();
        scan_source(source, None);
        identifier_name(text).into_owned()
    }

    #[test]
    fn only_a_name_that_opens_with_a_scope_is_respelled() {
        let inst = r"module t; wire \u.q , \x.q ; c u (.q(\u.q )); endmodule";
        assert_eq!(name_after(inst, r"\u.q"), "u\u{2024}q");
        assert_eq!(name_after(inst, r"\x.q"), "x.q");
        for source in [
            r"module t; wire \u.q ; c #(.W(1)) u (.q(\u.q )); endmodule",
            r"module t; wire \u.q ; c a (), u [1:0] (); endmodule",
            r"module t; wire \u.q ; if (1) begin : u wire q; end endmodule",
        ] {
            assert_eq!(name_after(source, r"\u.q"), "u\u{2024}q", "{source}");
        }
        let gen_for = r"module t; wire \g[0].q ; for (genvar i=0;i<2;i++) begin : g wire q; end endmodule";
        assert_eq!(name_after(gen_for, r"\g[0].q"), "g[0]\u{2024}q");
    }

    #[test]
    fn a_scope_of_another_module_does_not_clash() {
        let source = r"module a; wire \u.q ; endmodule module b; c u (); endmodule";
        assert_eq!(name_after(source, r"\u.q"), "u.q");
    }

    #[test]
    fn paths_with_escaped_parts() {
        assert_eq!(display_name("u\u{2024}q"), "u.q");
        assert_eq!(flat_path(r"t.\u.q ").as_deref(), Some("t.u\u{2024}q"));
        assert_eq!(flat_path(r"t.\u.q .r").as_deref(), Some("t.u\u{2024}q.r"));
        assert_eq!(flat_path(r"t.\a+b "), None);
        assert_eq!(flat_path("t.u.q"), None);
    }
}
