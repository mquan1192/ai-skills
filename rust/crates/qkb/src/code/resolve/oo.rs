//! Java, Kotlin and PHP. A file of these languages says which package it belongs to and imports classes by their full
//! name, and most values are declared with their type. So a call is followed as a compiler does it: the type of what stands
//! in front, then the class of that name, then the classes above it.

use super::*;
use crate::codemap::objects::is_template;

/// What a type name means at a place.
enum Named {
    /// One type of the project; more than one symbol for its parts.
    Here(Vec<Rc<Symbol>>),
    /// A type of a library or of the language.
    Outside,
    /// The same, and nothing that it gives is of the project: `String`.
    Plain,
    /// What a library type gave: `orders.get(1)` is very often of the project.
    Lent,
    Unknown,
}

/// What a class and the classes above it have under a name.
struct Members {
    hits: Vec<Rc<Symbol>>,
    /// Every class above is known, or certainly not of the project.
    closed: bool,
    /// One of them is of a library.
    library: bool,
}

/// Types of the languages that hold nothing of a project.
const PLAIN_TYPES: [&str; 24] = [
    "String", "CharSequence", "Integer", "Int", "Long", "Double", "Float", "Boolean", "Character", "Char", "Byte", "Short", "Number", "BigDecimal", "BigInteger",
    "StringBuilder", "StringBuffer", "Math", "System", "Pattern", "Duration", "Instant", "LocalDate", "UUID",
];

fn plain_type(named: Named, name: &str) -> Named {
    let last = name.rsplit(['.', '\\']).next().unwrap_or("");
    if matches!(named, Named::Outside) && PLAIN_TYPES.contains(&last) { Named::Plain } else { named }
}

/// The type that the heading of a class or function asks of its type parameter `name`: `T extends Order`, `T : Order`.
/// Empty when it asks for none; nothing when it has no such parameter.
fn parameter_bound<'a>(s: &'a Symbol, name: &str) -> Option<&'a str> {
    let sig = s.sig.as_str();
    let at = if s.is_type() {
        sig.find(&format!("{}<", s.short())).map(|i| i + s.short().len())
    } else {
        sig.find('<').filter(|i| sig.get(..*i).is_some_and(|h| h.split_whitespace().all(|w| w.chars().all(|c| c.is_ascii_lowercase()))))
    }?;
    let (mut depth, mut from) = (0_usize, at + 1);
    for (i, c) in sig.char_indices().skip_while(|x| x.0 < at) {
        match c {
            '<' => depth += 1,
            '>' if sig.get(..i).is_some_and(|h| h.ends_with('-')) => {}
            '>' | ',' if depth == 1 => {
                let one = sig.get(from..i)?.trim();
                let one = ["in ", "out ", "reified "].iter().find_map(|w| one.strip_prefix(w)).unwrap_or(one).trim_start();
                let (own, bound) = one.split_once(" extends ").or_else(|| one.split_once(':')).unwrap_or((one, ""));
                if own.trim() == name {
                    return Some(if bound.contains('&') { "" } else { first_type(bound.split('<').next().unwrap_or("")) });
                }
                if c == '>' {
                    return None;
                }
                from = i + 1;
            }
            '>' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// Are these the full name of the symbol: `a.b` and `C.D`?
fn is_full(s: &Symbol, full: &str) -> bool {
    let package = s.file.package.as_str();
    if package.is_empty() { s.name == full } else { full.strip_prefix(package).and_then(|r| r.strip_prefix('.')) == Some(s.name.as_str()) }
}

/// `String` of `fun String.words(…)`, when it stands outside of a class.
fn extends_type(s: &Symbol) -> Option<&str> {
    if s.file.lang != Lang::Kt || s.container().is_empty() {
        return None;
    }
    let head = s.sig.split_once(&format!("{}(", s.short())).map_or("", |x| x.0);
    head.ends_with('.').then(|| s.container())
}

impl Resolver<'_> {
    /// Does the heading of this class name the class `name` of that file as one above it?
    pub(super) fn extends(&self, class: &Symbol, name: &str, file: i64) -> Res<bool> {
        let site = Site { id: 0, file: class.file.id, source: None, name: String::new(), qual: String::new(), form: Form::Value, line: 0, count: 1 };
        let ask = Ask { r: self, site: &site, from: &class.file, caller: Some(class), list: &[], meant: None };
        for base in bases(&class.sig, class.file.lang) {
            if let Named::Here(found) = ask.type_named(&base)?
                && found.iter().any(|s| s.name == name && s.file.id == file)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl<'a> Ask<'a> {
    /// The answer for these languages. `Sure` is lowered by the caller where nothing was measured.
    pub(super) fn typed(&self) -> Res<Found> {
        let (name, qual) = (self.written(), self.site.qual.as_str());
        // `order.lines()#lines` for a variable `lines` that got its value there
        let qual = qual.split('#').next().unwrap_or("");
        let (of, text) = qual.strip_prefix('<').and_then(|q| q.split_once('>')).unwrap_or(("", qual));
        match self.site.form {
            Form::Free if text == "^" => self.in_unnamed(of),
            Form::Member | Form::Path => self.on_value(of, text),
            Form::MemberValue | Form::PathValue => {
                if self.list.iter().any(|s| s.is_type()) && of.is_empty()
                    && let Named::Here(types) = self.type_named(&format!("{text}.{name}"))?
                {
                    return Ok(Some((Tier::Sure, types.into())));
                }
                self.on_value(of, text)
            }
            Form::Macro => Ok(None),
            form => {
                let types = self.list.iter().any(|s| s.is_type());
                let named = if types { self.type_named(name)? } else { Named::Outside };
                match named {
                    Named::Here(types) => Ok(Some((Tier::Sure, types.into()))),
                    Named::Unknown if form != Form::Free => {
                        let types = self.pick(Symbol::is_type);
                        Ok(if Self::one(&types) { Some((Tier::Likely, types.into())) } else { self.name_only() })
                    }
                    Named::Outside | Named::Plain if form == Form::New => Ok(None),
                    _ => self.bare(),
                }
            }
        }
    }

    /// The name as it stands in the file: `Sale` after `use Shop\\Order as Sale`, where the call is kept as one of `Order`.
    fn written(&self) -> &'a str {
        self.site.qual.strip_prefix('=').unwrap_or(&self.site.name)
    }

    /// `\\Shop\\Tools\\clean()` or `Tools\\clean()` in PHP: the namespace that the function is asked from.
    fn namespace(&self) -> Option<String> {
        let (space, _) = self.written().rsplit_once('\\')?;
        if space.is_empty() || space.starts_with('\\') {
            return Some(space.trim_start_matches('\\').replace('\\', "."));
        }
        let first = space.split('\\').next().unwrap_or("");
        let base = match self.from.imports.iter().find(|i| i.alias == first && !i.name.is_empty()) {
            Some(i) if i.module.is_empty() => i.name.clone(),
            Some(i) => format!("{}.{}", i.module, i.name),
            None if first == "namespace" => self.from.package.clone(),
            None if self.from.package.is_empty() => first.to_owned(),
            None => format!("{}.{first}", self.from.package),
        };
        Some(format!("{base}{}", space.get(first.len()..).unwrap_or("").replace('\\', ".")))
    }

    /// The class around the call.
    fn own_class(&self) -> Res<Named> {
        let home = self.home();
        if home.is_empty() {
            return Ok(Named::Unknown);
        }
        let own: Vec<_> = self.r.named(short(home))?.iter().filter(|s| s.is_type() && s.name == home && s.file.package == self.from.package && s.file.lang.family() == self.from.lang.family()).cloned().collect();
        // `fun Order.total()`: the function is added to a type of another file
        if own.is_empty() { self.type_named(home) } else { Ok(Named::Here(own)) }
    }

    /// `f()` inside `new Panel() { … }`: a function of `Panel`, or one of the class around it.
    fn in_unnamed(&self, of: &str) -> Res<Found> {
        let known = match self.type_of(of, "^")? {
            Named::Here(types) => {
                let found = self.members(&types, false)?;
                if !found.hits.is_empty() {
                    return Ok(Some((Tier::Likely, found.hits.into())));
                }
                found.closed
            }
            Named::Outside | Named::Plain => true,
            Named::Lent | Named::Unknown => false,
        };
        Ok(match self.bare()? {
            Some((Tier::Sure, hits)) if !known => Some((Tier::Likely, hits)),
            found => found,
        })
    }

    /// Java names the functions of the Kotlin file `Orders.kt` by a class `OrdersKt`, or by another name that the file gives.
    fn kotlin_file(&self, class: &str) -> Vec<Rc<Symbol>> {
        let from = self.from;
        if from.lang != Lang::Java {
            return Vec::new();
        }
        let (package, name) = class.rsplit_once('.').unwrap_or(("", class));
        let import = from.imports.iter().find(|i| package.is_empty() && i.alias == name);
        let package = import.map_or(package, |i| i.module.as_str());
        let near = |s: &Symbol| s.file.package == package || package.is_empty() && (s.file.package == from.package || from.imports.iter().any(|i| i.name == "*" && i.module == s.file.package));
        let own = |s: &Symbol| {
            let stem = rx::stem(&s.file.path);
            let mut letters = stem.chars();
            letters.next().is_some_and(|c| name.strip_suffix("Kt").is_some_and(|n| n == format!("{}{}", c.to_uppercase(), letters.as_str())))
        };
        let top = self.pick(|s| s.file.lang == Lang::Kt && !s.is_type() && (s.container().is_empty() || extends_type(s).is_some()) && near(s));
        let named: Vec<_> = top.iter().filter(|s| own(s)).cloned().collect();
        // `@file:JvmName("Orders")`
        if named.is_empty() && !name.ends_with("Kt") && import.is_some() { top } else { named }
    }

    /// `x.f(…)`, `A::f(…)`: `of` is the type that `x` was declared with, `text` is what stands there.
    fn on_value(&self, of: &str, text: &str) -> Res<Found> {
        let above = matches!(text, "super" | "parent");
        match self.type_of(of, text)? {
            Named::Here(types) => {
                let found = self.members(&types, above)?;
                if !found.hits.is_empty() {
                    // an anonymous class can have a function of this name itself
                    let tier = if Self::one(&found.hits) && text != "^" { Tier::Sure } else { Tier::Likely };
                    return Ok(Some((tier, found.hits.into())));
                }
                if let Some(added) = self.added(true) {
                    return Ok(Some(added));
                }
                // Kotlin and PHP take a value as the type that an `is` or `instanceof` in front has tested
                let tested = matches!(self.from.lang, Lang::Kt | Lang::Php) && text != "^";
                Ok(match (found.closed, tested) {
                    (true, false) => None,
                    (true, true) if found.library => self.name_only(),
                    _ => self.guess()?,
                })
            }
            Named::Outside | Named::Plain => {
                let hits = if of.is_empty() { self.kotlin_file(text) } else { Vec::new() };
                if hits.is_empty() {
                    return Ok(self.added(true));
                }
                let tier = if Self::one(&hits) && text.ends_with("Kt") { Tier::Sure } else { Tier::Likely };
                Ok(Some((tier, hits.into())))
            }
            Named::Lent => Ok(self.added(false).or_else(|| self.name_only())),
            Named::Unknown => Ok(match self.added(false) {
                Some(added) => Some(added),
                None => self.guess()?,
            }),
        }
    }

    /// The type of what stands in front of a call: `this`, `Order`, `<Order>order`, `Order.of().lines()`.
    fn type_of(&self, of: &str, text: &str) -> Res<Named> {
        let mut parts: Vec<&str> = text.split('.').collect();
        let mut now = if of.is_empty() {
            let first = parts.first().copied().unwrap_or("");
            let upper = |p: &str| p.starts_with(|c: char| c.is_ascii_uppercase()) && !p.ends_with("()");
            match first {
                "?" | "" => return Ok(Named::Unknown),
                "this" | "self" | "static" | "super" | "parent" => {
                    parts.remove(0);
                    self.own_class()?
                }
                call if call.ends_with("()") => {
                    parts.remove(0);
                    self.given_by(call, None)?
                }
                // `a.b.Order.of()`, `Status.OPEN`
                _ => {
                    let Some(end) = parts.iter().rposition(|p| upper(p)).map(|i| i + 1) else { return Ok(Named::Unknown) };
                    let rest = parts.split_off(end);
                    let text = parts.join(".");
                    let named = plain_type(self.static_type(&text)?, &text);
                    // `Order.this`
                    parts = rest.into_iter().skip_while(|p| *p == "this").collect();
                    named
                }
            }
        } else {
            let own = usize::from(parts.first() == Some(&"this") && parts.len() > 1);
            parts.drain(..=own);
            match of {
                "self" => self.own_class()?,
                _ if of.starts_with(|c: char| c.is_ascii_lowercase()) && !of.contains(['.', '\\']) => Named::Plain,
                _ => plain_type(self.type_named(of)?, of),
            }
        };
        for part in parts {
            now = match now {
                Named::Here(types) if part.ends_with("()") => self.given_by(part, Some(&types))?,
                Named::Plain => Named::Plain,
                // `System.out` is of the library as well
                Named::Outside if self.from.lang == Lang::Java && !part.ends_with("()") => Named::Outside,
                Named::Outside | Named::Lent => Named::Lent,
                _ => Named::Unknown,
            };
        }
        Ok(now)
    }

    /// The type that a function gives back: `find()` of these types, or of the class around the call.
    fn given_by(&self, call: &str, types: Option<&[Rc<Symbol>]>) -> Res<Named> {
        let meant = self.r.meant(call.trim_end_matches("()"), self.from.lang)?;
        let ask = Ask { r: self.r, site: self.site, from: self.from, caller: self.caller, list: &meant.list, meant: Some(&meant) };
        let hits = match types {
            Some(types) => {
                let found = ask.members(types, false)?;
                if found.hits.is_empty() && found.closed {
                    return Ok(Named::Lent);
                }
                found.hits
            }
            None => match self.own_class()? {
                Named::Here(own) => ask.members(&own, false)?.hits,
                _ => Vec::new(),
            },
        };
        let Some(first) = hits.first() else { return Ok(Named::Unknown) };
        let given = gives(first);
        if given.is_empty() || hits.iter().any(|h| gives(h) != given) {
            return Ok(Named::Unknown);
        }
        match (given, types) {
            ("self" | "static" | "$this", Some(types)) => return Ok(Named::Here(types.to_vec())),
            ("self" | "static" | "$this", None) => return self.own_class(),
            _ if is_parameter(given) => return Ok(Named::Unknown),
            _ if given.starts_with(|c: char| c.is_ascii_lowercase()) && !given.contains(['.', '\\']) => return Ok(Named::Plain),
            _ if first.file.lang == Lang::Php && is_template(given) => return Ok(Named::Unknown),
            _ => {}
        }
        // `T find()` of `class Store<T extends Order>`
        let of_file = self.r.of_file(first.file.id)?;
        let class = of_file.iter().find(|s| s.is_type() && s.name == first.container());
        let given = match [Some(first), class].into_iter().flatten().find_map(|s| parameter_bound(s, given)) {
            Some("") => return Ok(Named::Unknown),
            Some(bound) => bound,
            None => given,
        };
        let ask = Ask { r: self.r, site: self.site, from: &first.file, caller: Some(first), list: &[], meant: None };
        Ok(plain_type(ask.type_named(given)?, given))
    }

    /// `Order`, `a.b.Order`, and `Status.OPEN` or `Rules.STRICT`: a constant with its type.
    fn static_type(&self, text: &str) -> Res<Named> {
        if let Some((holder, name)) = text.rsplit_once('.')
            && let Named::Here(types) = self.type_named(holder)?
        {
            let known = self.r.named(name)?;
            let constant = known.iter().find(|s| s.kind == "const" && types.iter().any(|t| t.file.id == s.file.id && t.name == s.container()));
            if let Some(constant) = constant {
                if types.iter().any(|t| t.kind == "enum") && !constant.sig.contains(" static ") {
                    return Ok(Named::Here(types));
                }
                let given = value_type(&constant.sig, name);
                let ask = Ask { r: self.r, site: self.site, from: &constant.file, caller: Some(constant), list: &[], meant: None };
                return if given.is_empty() || is_parameter(given) { Ok(Named::Unknown) } else { ask.type_named(given) };
            }
            // how Java names a Kotlin `object`, and the functions that belong to a Kotlin class itself
            if matches!(name, "INSTANCE" | "Companion") && types.iter().all(|t| t.file.lang == Lang::Kt) {
                return Ok(Named::Here(types));
            }
        }
        self.type_named(text)
    }

    /// The type that a name stands for in this file: a type inside the class around it, an import, the own package, a
    /// package imported as a whole, or the full name.
    fn type_named(&self, name: &str) -> Res<Named> {
        let from = self.from;
        if name.contains('\\') {
            let full = name.replace('\\', ".");
            let Some(full) = full.strip_prefix('.') else { return self.type_named(&full) };
            let last = full.rsplit('.').next().unwrap_or("");
            let hits: Vec<_> = self.r.named(last)?.iter().filter(|s| s.is_type() && s.file.lang == from.lang && is_full(s, full)).cloned().collect();
            return Ok(if hits.is_empty() { Named::Outside } else if Self::one(&hits) { Named::Here(hits) } else { Named::Unknown });
        }
        let (first, last) = (name.split('.').next().unwrap_or(""), name.rsplit('.').next().unwrap_or(""));
        let family = from.lang.family();
        let all = self.r.named(last)?;
        let types: Vec<&Rc<Symbol>> = all.iter().filter(|s| s.is_type() && s.file.lang.family() == family && s.short() == last).collect();
        let these = |keep: &dyn Fn(&Symbol) -> bool| -> Vec<Rc<Symbol>> { types.iter().filter(|s| keep(s)).map(|s| (*s).clone()).collect() };
        let here = |hits: Vec<Rc<Symbol>>| if Self::one(&hits) { Named::Here(hits) } else { Named::Unknown };
        let mut around = self.home();
        while !around.is_empty() {
            let inner = these(&|s| s.file.package == from.package && s.container() == around && s.name.get(around.len() + 1..) == Some(name));
            if !inner.is_empty() {
                return Ok(here(inner));
            }
            around = around.get(..parts_of(around).0).unwrap_or("");
        }
        if let Some(i) = from.imports.iter().find(|i| i.alias == first && !i.name.is_empty()) {
            let base = if i.module.is_empty() { i.name.clone() } else { format!("{}.{}", i.module, i.name) };
            let full = format!("{base}{}", name.get(first.len()..).unwrap_or(""));
            // `use Shop\Order as Sale`: the type is known by its own name
            let own = full.rsplit('.').next().unwrap_or("");
            let all = if own == last { all.clone() } else { self.r.named(own)? };
            let hits: Vec<Rc<Symbol>> = all.iter().filter(|s| s.is_type() && s.file.lang.family() == family && is_full(s, &full)).cloned().collect();
            // another name for a type (`typealias`), or a type of a library
            let alias = all.iter().any(|s| s.kind == "type" && is_full(s, &full));
            return Ok(if !hits.is_empty() { here(hits) } else if alias { Named::Unknown } else { Named::Outside });
        }
        let own = these(&|s| s.file.package == from.package && s.name == name);
        if !own.is_empty() {
            return Ok(here(own));
        }
        for i in from.imports.iter().filter(|i| i.name == "*") {
            let hits = these(&|s| is_full(s, &format!("{}.{name}", i.module)));
            if !hits.is_empty() {
                return Ok(here(hits));
            }
        }
        let full = these(&|s| !s.file.package.is_empty() && is_full(s, name));
        if !full.is_empty() {
            return Ok(here(full));
        }
        let alias = all.iter().any(|s| s.kind == "type" && s.file.lang == from.lang);
        // PHP looks nowhere else; in Java and Kotlin a type of a class above can be meant
        Ok(if types.is_empty() && !alias || from.lang == Lang::Php { Named::Outside } else { Named::Unknown })
    }

    /// The members of this name in the classes, or in the nearest classes above them that have one.
    fn members(&self, types: &[Rc<Symbol>], above: bool) -> Res<Members> {
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let (mut level, mut closed, mut library, mut skip) = (types.to_vec(), true, false, above);
        // the first declaration without a body above the class: a class farther up may hold the body
        let mut declared: List = Vec::new().into();
        for step in 0..MAX_BASES * 2 {
            let holds = |s: &Symbol| level.iter().any(|c| c.name == s.container() && c.file.package == s.file.package && extends_type(s).is_none());
            let mut hits = if skip { Vec::new() } else { self.pick(holds) };
            if hits.is_empty() && !skip {
                hits = self.of_companion(&level)?;
            }
            skip = false;
            // a class above comes before an interface
            if !Self::one(&hits) && hits.iter().any(|s| s.kind != "decl") {
                hits.retain(|s| s.kind != "decl");
            }
            if step > 0 && !hits.is_empty() && hits.iter().all(|s| s.kind == "decl") {
                if declared.is_empty() {
                    declared = hits.into();
                }
            } else if !hits.is_empty() {
                return Ok(Members { hits, closed, library });
            }
            let mut next = Vec::new();
            for class in &level {
                // a trait calls functions of the classes that use it
                if class.sig.ends_with('…') || class.kind == "trait" {
                    closed = false;
                }
                for base in bases(&class.sig, class.file.lang) {
                    let ask = Ask { r: self.r, site: self.site, from: &class.file, caller: Some(class), list: &[], meant: None };
                    match ask.type_named(&base)? {
                        Named::Here(found) => next.extend(found.into_iter().filter(|s| seen.insert((s.file.path.clone(), s.name.clone())))),
                        Named::Outside | Named::Plain => library = true,
                        Named::Lent | Named::Unknown => closed = false,
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        Ok(Members { hits: declared.to_vec(), closed, library })
    }

    /// `Order.made()` for a function of `companion object Factory` in `Order`.
    fn of_companion(&self, classes: &[Rc<Symbol>]) -> Res<Vec<Rc<Symbol>>> {
        let mut out = Vec::new();
        for s in self.list.iter().filter(|s| s.file.lang == Lang::Kt && s.container().contains('.')) {
            let holder = s.container();
            let inside = classes.iter().any(|c| c.file.id == s.file.id && holder.strip_prefix(c.name.as_str()).and_then(|h| h.strip_prefix('.')).is_some_and(|h| !h.contains('.')));
            if inside && self.r.named(short(holder))?.iter().any(|c| c.file.id == s.file.id && c.name == holder && c.sig.contains("companion object")) {
                out.push(s.clone());
            }
        }
        Ok(out)
    }

    /// Can a function outside of a class be named here by its last part?
    fn visible(&self, s: &Symbol) -> bool {
        let package = s.file.package.as_str();
        package == self.from.package || self.from.imports.iter().any(|i| i.module == package && (i.name == "*" || i.name == s.short() && i.alias == self.written()))
    }

    /// Kotlin: `fun Order.total()`, called as `order.total()`. `typed`: the class has no such member.
    fn added(&self, typed: bool) -> Option<(Tier, List)> {
        if self.from.lang != Lang::Kt {
            return None;
        }
        let hits = self.pick(|s| extends_type(s).is_some() && self.visible(s));
        let imported = self.from.imports.iter().any(|i| i.alias == self.written() && !i.name.is_empty());
        (!hits.is_empty() && (typed || imported)).then(|| (if Self::one(&hits) { Tier::Sure } else { Tier::Likely }, hits.into()))
    }

    /// `f(…)`, or a constant: the class around it and the classes above, those around that class, then imports and the package.
    fn bare(&self) -> Res<Found> {
        let from = self.from;
        let sure = |hits: Vec<Rc<Symbol>>| Some((if Self::one(&hits) { Tier::Sure } else { Tier::Likely }, List::from(hits)));
        let top = |s: &Symbol| s.container().is_empty() || extends_type(s).is_some();
        if let Some(space) = self.namespace() {
            let hits = self.pick(|s| s.file.package == space && top(s) && !s.is_type());
            return Ok(if hits.is_empty() { None } else { sure(hits) });
        }
        let mut closed = from.lang != Lang::Kt;
        if from.lang != Lang::Php {
            let mut home = self.own_class()?;
            for _ in 0..MAX_BASES {
                let Named::Here(types) = &home else { break };
                let found = self.members(types, false)?;
                if !found.hits.is_empty() {
                    return Ok(sure(found.hits));
                }
                closed &= found.closed;
                let Some(outer) = types.first().map(|t| (t.container().to_owned(), t.file.clone())).filter(|x| !x.0.is_empty()) else { break };
                let next: Vec<_> = self.r.named(short(&outer.0))?.iter().filter(|s| s.is_type() && s.name == outer.0 && s.file.id == outer.1.id).cloned().collect();
                home = if next.is_empty() { Named::Unknown } else { Named::Here(next) };
            }
        }
        let named = from.imports.iter().filter(|i| i.alias == self.written() && !i.name.is_empty());
        let whole = from.imports.iter().filter(|i| i.name == "*");
        for i in named.chain(whole) {
            let hits = self.pick(|s| s.file.package == i.module && top(s) && !s.is_type());
            if !hits.is_empty() {
                return Ok(sure(hits));
            }
            // `import static a.b.Checks.ensure`: the class is named in full
            let full = i.module.strip_suffix(".Companion").unwrap_or(&i.module);
            let class: Vec<_> = self.r.named(full.rsplit('.').next().unwrap_or(""))?.iter().filter(|s| s.is_type() && is_full(s, full)).cloned().collect();
            let hits = if class.is_empty() { self.kotlin_file(full) } else { Vec::new() };
            if !hits.is_empty() {
                return Ok(sure(hits));
            }
            if Self::one(&class) {
                let found = self.members(&class, false)?;
                if !found.hits.is_empty() {
                    return Ok(sure(found.hits));
                }
            }
            if i.name != "*" {
                return Ok(None);
            }
        }
        if from.lang != Lang::Java {
            let hits = self.pick(|s| s.file.package == from.package && top(s) && !s.is_type());
            if !hits.is_empty() {
                return Ok(sure(hits));
            }
        }
        if from.lang == Lang::Php {
            let hits = self.pick(|s| s.file.package.is_empty() && top(s) && !s.is_type());
            return Ok(if hits.is_empty() { None } else { sure(hits) });
        }
        if closed { Ok(None) } else { self.guess() }
    }

    /// Nothing tells the type: the name of the value may, or there is one function of this name only.
    fn guess(&self) -> Res<Found> {
        let Some(meant) = self.meant else { return Ok(self.name_only()) };
        let methods = &meant.methods;
        if methods.is_empty() {
            return Ok(None);
        }
        let last = self.site.qual.rsplit(['.', '>', '#']).next().unwrap_or("");
        let value = plain(last);
        if value.len() >= NAMED_AFTER_TYPE
            && let Some(named) = meant.by_value.get(&value).filter(|n| Self::one(n))
        {
            return Ok(Some((Tier::Likely, named.clone())));
        }
        Ok(Some((if meant.one && !self.common() { Tier::Likely } else { Tier::Name }, methods.clone())))
    }
}

/// `T`, `K2`: a type parameter, not a type.
fn is_parameter(name: &str) -> bool {
    name.len() <= 2 && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// The last type of `public static <T> Map<K, V>`; empty for an array.
fn last_type(text: &str) -> &str {
    let mut text = text.trim_end();
    if text.ends_with('>') {
        let mut depth = 0_usize;
        for (i, c) in text.char_indices().rev() {
            match c {
                '>' => depth += 1,
                '<' => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth == 0 {
                text = text.get(..i).unwrap_or("").trim_end();
                break;
            }
        }
    }
    let name = text.rsplit(|c: char| c.is_whitespace() || c == '>').next().unwrap_or("");
    if name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.')) { name } else { "" }
}

/// `Order` of `val x: Order? = …`, `): \\a\\Order {`; empty for more than one type.
fn first_type(text: &str) -> &str {
    let text = text.trim_start().trim_start_matches('?');
    let end = text.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '\\'))).unwrap_or(text.len());
    let (name, rest) = text.split_at_checked(end).unwrap_or(("", ""));
    if rest.trim_start().starts_with(['|', '&', '[']) { "" } else { name }
}

/// What a function gives back: its signature says it, or in PHP the comment above.
fn gives(s: &Symbol) -> &str {
    let given = result_type(&s.sig, s.short(), s.file.lang);
    if !given.is_empty() || s.file.lang != Lang::Php {
        return given;
    }
    let text = s.doc.split_once("@return ").map_or("", |d| d.1.trim_start()).split_whitespace().next().unwrap_or("");
    let text = text.strip_prefix("null|").or(text.strip_suffix("|null")).unwrap_or(text).trim_start_matches('?');
    let name = text.split('<').next().unwrap_or("");
    // `$this(Order)`
    let name = if name.starts_with("$this") || name.starts_with("static") { "$this" } else { name };
    if name == "$this" || name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '\\')) { name } else { "" }
}

/// What the function with this signature gives back.
fn result_type<'a>(sig: &'a str, name: &str, lang: Lang) -> &'a str {
    let Some((head, tail)) = sig.split_once(&format!("{name}(")) else { return "" };
    if lang == Lang::Java {
        return last_type(head);
    }
    let mut depth = 1_usize;
    for (i, c) in tail.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return tail.get(i + 1..).and_then(|t| t.trim_start().strip_prefix(':')).map_or("", first_type);
        }
    }
    ""
}

/// The type of a constant: `static final Rules STRICT`, `val STRICT: Rules`.
fn value_type<'a>(sig: &'a str, name: &str) -> &'a str {
    let Some((head, tail)) = sig.split_once(name) else { return "" };
    match tail.trim_start().strip_prefix(':') {
        Some(tail) => first_type(tail),
        None if head.contains("val ") || head.contains("const ") => "",
        None => last_type(head),
    }
}

/// The types that the heading of a class names above it. PHP: the traits it uses as well.
pub(super) fn heading(sig: &str, lang: Lang) -> Vec<String> {
    // without what stands in brackets
    let (mut text, mut depth) = (String::new(), 0_usize);
    for c in sig.chars() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' if text.ends_with('-') => {}
            '>' | ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => text.push(c),
            _ => {}
        }
    }
    let list = if lang == Lang::Kt {
        let after = text.split_once(':').map_or("", |x| x.1);
        after.split(" where ").next().unwrap_or("").to_owned()
    } else {
        let mut on = false;
        let mut out = String::new();
        for word in text.replace(',', " , ").split_whitespace() {
            match word {
                "extends" | "implements" | "use" => {
                    on = true;
                    out.push(',');
                }
                "permits" => on = false,
                _ if on => out.push_str(word),
                _ => {}
            }
        }
        out
    };
    // `Store by files` hands the calls on to a value
    let name = |part: &str| part.split_whitespace().find(|w| !w.starts_with('@')).unwrap_or("").replace('\\', ".").trim_matches('.').to_owned();
    list.split(',').map(name).filter(|n| !n.is_empty() && !n.ends_with('…')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heading_of_a_class_names_the_types_above() {
        for (lang, sig, want) in [
            (Lang::Java, "public class A<T extends B> extends C<T> implements D, e.F<G, H>", vec!["C", "D", "e.F"]),
            (Lang::Java, "sealed interface A extends B permits C, D", vec!["B"]),
            (Lang::Java, "record P(int x, List<A> y) implements Q", vec!["Q"]),
            (Lang::Kt, "class A(val x: Int) : B(x), C<T>, D by d", vec!["B", "C", "D"]),
            (Lang::Kt, "class A<T : B>", vec![]),
            (Lang::Kt, "class A<T>(x: T) : B where T : C", vec!["B"]),
            (Lang::Php, "final class A extends \\N\\B implements C, D use E", vec!["N.B", "C", "D", "E"]),
        ] {
            assert_eq!(heading(sig, lang), want, "{sig}");
        }
    }
}
