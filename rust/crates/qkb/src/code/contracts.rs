//! Methods that must keep the signature of a method: the interface, trait or base class that asks for it, and the types that
//! fulfil it. A call through an interface names the interface, so the list of users of the method does not show these.

use super::resolve::{Resolver, Symbol, bases};
use crate::codemap::Lang;
use crate::codemap::calls::short;
use crate::core::Res;
use std::collections::HashSet;
use std::rc::Rc;

/// How many values the list holds that starts here, and the text after its closing bracket.
fn counted(list: &str) -> Option<(usize, &str)> {
    let (mut depth, mut commas, mut last) = (0_usize, 0, false);
    for (i, c) in list.char_indices() {
        match c {
            ')' if depth == 0 => return Some((if last { commas + 1 } else { commas }, list.get(i + 1..).unwrap_or(""))),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                commas += 1;
                last = false;
                continue;
            }
            _ => {}
        }
        last |= !c.is_whitespace();
    }
    None
}

/// The number of parameters and of results of a Go method. Names and types are not compared: the same type can be written
/// in more than one way.
fn go_shape(sig: &str, name: &str) -> Option<(usize, usize)> {
    let (_, rest) = sig.split_once(&format!("{name}("))?;
    let (parameters, rest) = counted(rest)?;
    let rest = rest.trim();
    let results = rest.strip_prefix('(').map_or(Some(usize::from(!rest.is_empty())), |list| counted(list).map(|x| x.0))?;
    Some((parameters, results))
}

impl Resolver<'_> {
    /// Go: the names of the methods of a type, or of an interface.
    fn go_methods(&self, of: &Symbol) -> Res<HashSet<String>> {
        let list = self.in_folder(&of.file.dir)?;
        Ok(list.iter().filter(|s| s.container() == of.container() && s.file.test == of.file.test && matches!(s.kind.as_str(), "method" | "decl")).map(|s| s.short().to_owned()).collect())
    }

    /// Go asks for no word in the code: a type fulfils an interface when it has all of its methods.
    fn go_fulfils(&self, method: &Symbol, asked: &Symbol) -> Res<bool> {
        Ok(self.go_methods(asked)?.is_subset(&self.go_methods(method)?))
    }

    /// The types that the class of a method names above itself, or the trait of its `impl` block.
    fn above(&self, method: &Symbol) -> Res<Vec<String>> {
        if method.file.lang == Lang::Rust {
            let around = self.of_file(method.file.id)?;
            let block = around.iter().find(|s| s.kind == "impl" && s.start <= method.start && s.end >= method.end);
            let named = block.and_then(|b| b.sig.split_once(" for ")).map(|(head, _)| head.split(['<', '(']).next().filter(|h| *h != "impl").unwrap_or(head));
            let name = named.and_then(|n| n.split_whitespace().last()).map(|n| short(n.split('<').next().unwrap_or(n)).to_owned());
            return Ok(name.into_iter().collect());
        }
        let classes = self.named(short(method.container()))?;
        let wide = matches!(method.file.lang, Lang::Cpp | Lang::Cs);
        let mut out = Vec::new();
        for class in classes.iter().filter(|c| c.is_type() && c.file.lang == method.file.lang && (wide || c.file.id == method.file.id)) {
            let mut names = bases(&class.sig, class.file.lang);
            if let (Lang::Js, Some((_, list))) = (class.file.lang, class.sig.split_once(" implements ")) {
                names.extend(list.split(',').map(|n| n.split('<').next().unwrap_or(n).trim().to_owned()));
            }
            out.extend(names.iter().map(|n| short(&n.replace('.', "::")).to_owned()));
        }
        Ok(out)
    }

    /// The other methods bound to the signature of this one, code before tests. `sig` is the signature that they agree with:
    /// the one before the change, when it was changed.
    pub fn contracts(&self, target: &Symbol, sig: &str) -> Res<Vec<Rc<Symbol>>> {
        let mut out: Vec<Rc<Symbol>> = Vec::new();
        if target.container().is_empty() || !target.callable() || matches!(target.kind.as_str(), "ctor" | "dtor") || matches!(target.short(), "__init__" | "constructor") {
            return Ok(out);
        }
        let own = self.above(target)?;
        for s in self.named(target.short())?.iter() {
            if s.file.lang.family() != target.file.lang.family() || s.short() != target.short() || s.container().is_empty() || !s.callable() || s.same(target) || out.iter().any(|o| o.same(s)) {
                continue;
            }
            let bound = if target.file.lang == Lang::Go {
                go_shape(sig, target.short()) == go_shape(&s.sig, s.short())
                    && match (target.kind.as_str(), s.kind.as_str()) {
                        ("method", "decl") => self.go_fulfils(target, s)?,
                        ("decl", "method") => self.go_fulfils(s, target)?,
                        _ => false,
                    }
            } else {
                own.iter().any(|a| a == short(s.container())) || self.above(s)?.iter().any(|a| a == short(target.container()))
            };
            if bound {
                out.push(s.clone());
            }
        }
        out.sort_by_key(|s| (s.test || s.file.test, s.file.path.clone(), s.start));
        Ok(out)
    }
}
