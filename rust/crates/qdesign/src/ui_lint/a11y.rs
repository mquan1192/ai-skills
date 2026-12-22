//! QL26-QL28: a page language, names for form controls, clicks that a keyboard can make. Elements come from `markup`.
//!
//! What cannot be known from the source is not reported: attributes that come from elsewhere (`{...props}`), components
//! (`<Input>`), ids made at run time.

use super::css::Vars;
use super::markup::{Attr, Element};
use super::rules::Hit;
use super::{Ctx, Lang};
use crate::report_check::is_match;
use qlib::re::StaticRe;
use qlib::re::flags::I;
use qlib::{re_static, text};
use std::collections::HashSet;

/// Elements that no keyboard reaches and that have no action of their own.
const PASSIVE: &[&str] = &[
    "div", "span", "p", "li", "ul", "ol", "dl", "dt", "dd", "section", "article", "header", "footer", "main", "nav",
    "aside", "h1", "h2", "h3", "h4", "h5", "h6", "img", "figure", "figcaption", "table", "tbody", "thead", "tr", "td", "th",
    "i", "b", "em", "strong", "small", "code", "pre", "blockquote", "center",
];
/// Input types that need no label: not shown, or named by their own text.
const NAMED_TYPES: &[&str] = &["hidden", "submit", "button", "reset", "image"];

// a component around a control that is likely to name it: <FormLabel>, <Field label="…">, <FormControl>
re_static!(LABEL_PART, r"Label|Field|Slot|Form(?:Item|Control|Group|Row)");
re_static!(HIDDEN_STYLE, r#"display\s*:\s*['"]?none|visibility\s*:\s*['"]?hidden"#, I);
// a handler that only stops the event, or that acts on clicks beside its children (a dialog backdrop, delegation)
re_static!(
    NOT_A_BUTTON,
    concat!(
        r"^(?:(?:async\s*)?\(?\s*\w*(?:\s*:\s*[\w.<>]+)?\s*\)?\s*=>\s*)?\{?\s*",
        r"(?:\w+\.(?:stopPropagation|preventDefault)\(\)\s*;?\s*)+\}?$",
        r"|\.target\s*[!=]=|\.closest\("
    )
);
re_static!(BACKDROP, r"overlay|backdrop|scrim", I);
re_static!(KEYS, r"key(?:down|up|press)|<script\b[^>]*\bsrc\s*=", I);

pub fn statics() -> Vec<&'static StaticRe> {
    vec![&LABEL_PART, &HIDDEN_STYLE, &NOT_A_BUTTON, &BACKDROP, &KEYS]
}

fn text_of<'a>(e: &'a Element, name: &str) -> &'a str {
    e.get(name).map_or("", |a| text::strip(&a.value))
}

/// Not in the accessibility tree, or not shown.
fn hidden(e: &Element) -> bool {
    let on = |a: &Attr| a.dynamic || !text::strip(&a.value).eq_ignore_ascii_case("false");
    let classes = text::split_ws(text_of(e, "class"));
    // Tailwind: `hidden md:block` is shown on some screens
    let by_class = classes.iter().any(|c| matches!(*c, "hidden" | "d-none")) && !classes.iter().any(|c| c.contains(':'));
    e.get("hidden").is_some_and(on)
        || e.get("aria-hidden").is_some_and(|a| a.dynamic || a.value == "true")
        || is_match(&HIDDEN_STYLE, text_of(e, "style"))
        || by_class
}

pub fn ql26(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let bare = c.elements.iter().filter(|e| e.name == "html" && !e.spread && !e.filled("lang"));
    let m = "<html> without `lang`: screen readers, hyphenation and the choice of Japanese or Chinese letter shapes need \
             it; set lang=\"vi\", \"en\" or \"ja\" (WCAG 3.1.1)";
    bare.map(|e| (e.line, m.to_owned())).collect()
}

pub fn ql27(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let key = |a: &Attr| (text::strip(&a.value).to_owned(), a.dynamic);
    let labels = c.elements.iter().filter(|e| e.name != "output").filter_map(|e| e.get("for"));
    let labels: HashSet<(String, bool)> = labels.map(key).collect();
    let mut out = Vec::new();
    for e in c.elements.iter().filter(|e| matches!(e.name.as_str(), "input" | "select" | "textarea")) {
        let kind = e.get("type").filter(|_| e.name == "input");
        // `type={type}` may be "hidden"
        let unknown = kind.is_some_and(|a| a.dynamic && !a.value.contains(['"', '\'']));
        let kind = kind.map_or("", |a| text::strip(&a.value)).to_lowercase();
        let named = ["aria-label", "aria-labelledby", "title"].iter().any(|a| e.filled(a));
        // an id made at run time may have its label anywhere
        let by_id = e.get("id").is_some_and(|a| a.dynamic || labels.contains(&key(a)));
        if e.spread || unknown || NAMED_TYPES.contains(&kind.as_str()) || named || by_id || hidden(e) || in_label(c, e) {
            continue;
        }
        let m = format!(
            "<{}> has no label: use <label for=\"id\"> with the same id, wrap it in <label>, or set aria-label (a \
             placeholder is no label; WCAG 1.3.1, 4.1.2)",
            e.name
        );
        out.push((e.line, m));
    }
    out
}

fn in_label(c: &Ctx, e: &Element) -> bool {
    let up = |e: &Element| e.parent.and_then(|p| c.elements.get(p));
    std::iter::successors(up(e), |e| up(e))
        .any(|e| e.name == "label" || (e.is_component() && (e.filled("label") || is_match(&LABEL_PART, &e.name))))
}

pub fn ql28(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for e in c.elements.iter().filter(|e| PASSIVE.contains(&e.name.as_str()) && !e.spread) {
        let Some(click) = e.get("onclick").filter(|a| !text::strip(&a.value).is_empty()) else { continue };
        let role = text_of(e, "role").to_lowercase();
        // presentation: the author says that the real control is elsewhere; an option is driven from its listbox
        if matches!(role.as_str(), "presentation" | "none" | "option") || hidden(e) {
            continue;
        }
        let names = format!("{} {}", text_of(e, "class"), text_of(e, "id"));
        if is_match(&NOT_A_BUTTON, text::strip(&click.value)) || is_match(&BACKDROP, &names) {
            continue;
        }
        let mut missing = Vec::new();
        if role.is_empty() {
            missing.push("role");
        }
        // the parent moves the focus of its items when it uses aria-activedescendant
        if !e.filled("tabindex") && !c.text.contains("aria-activedescendant") {
            missing.push("tabindex");
        }
        // an HTML page may add the key handler in a script
        let elsewhere = c.lang == Lang::Html && missing.is_empty() && is_match(&KEYS, &c.text);
        if !["onkeydown", "onkeyup", "onkeypress"].iter().any(|k| e.get(k).is_some()) && !elsewhere {
            missing.push("key handler");
        }
        if !missing.is_empty() && !(missing == ["key handler"] && c.text.contains("aria-activedescendant")) {
            let m = format!(
                "click handler on <{}> without {}: a keyboard cannot reach or press it; use <button> (or <a href>), or \
                 role=\"presentation\" when a real control inside does the same (WCAG 2.1.1)",
                e.name,
                missing.join(", ")
            );
            out.push((e.line, m));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::ids;
    use super::*;

    fn hits(lang: Lang, src: &str) -> Vec<&'static str> {
        ids(&[(src, lang)]).into_iter().map(|h| h.0).filter(|r| ["QL26", "QL27", "QL28"].contains(r)).collect()
    }

    fn caught(rule: &str, lang: Lang, list: &[&str]) {
        for src in list {
            assert_eq!(hits(lang, src), [rule], "{src}");
        }
    }

    fn clean(lang: Lang, list: &[&str]) {
        for src in list {
            assert_eq!(hits(lang, src), [""; 0], "{src}");
        }
    }

    #[test]
    fn page_language() {
        caught("QL26", Lang::Html, &["<!doctype html><html><body>", "<HTML lang=\"\">", "<html class=a>"]);
        caught("QL26", Lang::Jsx, &["export default () => <html><body/></html>"]);
        clean(Lang::Html, &[
            "<html lang=vi>", "<div>a fragment</div>", "<!-- <html> --><p>&lt;html&gt;", "<html {{ attrs }}>", "<html :lang=\"l\">",
            "<html lang=\"{{ l }}\">", "<script>x = '<html>'</script>",
        ]);
        clean(Lang::Jsx, &[
            "x = <html lang={locale}></html>", "x = <Html></Html>", "x = '<html><body></body></html>'", "x = `<html>${y}</html>`",
            "x = <html {...a}></html>",
        ]);
    }

    #[test]
    fn control_labels() {
        caught("QL27", Lang::Html, &[
            "<input>", "<input type=email placeholder=Mail>", "<label>Mail</label><input id=m>", "<label for=a>A</label><input id=b>",
            "<select><option>a</select>", "<textarea aria-label=\"\"></textarea>", "<label>A</label><input type=checkbox>",
        ]);
        caught("QL27", Lang::Jsx, &[
            "x = <input value={v} onChange={(e) => set(e.target.value)}/>", "x = <Card><select id='a'></select></Card>",
            "x = <input type={show ? 'text' : 'password'}/>",
        ]);
        clean(Lang::Html, &[
            "<input type=hidden><input type=\"submit\"><input type=BUTTON><input type=reset><input type=image alt=a>",
            "<label>Mail <span><input></span></label>", "<input id=m><p><label for=m>Mail</label>", "<input aria-label=a>",
            "<h2 id=h>a</h2><textarea aria-labelledby=h></textarea>", "<select title=a></select>", "<input type=file hidden>",
            "<input id=\"{{ f.id }}\">", "<input :id=\"id\">", "<input v-bind=\"$attrs\">", "<input style=\"display: none\">",
            "<input class=\"hidden\"><input aria-hidden=true>", "<!-- <input> --><script>'<input>'</script>",
        ]);
        clean(Lang::Jsx, &[
            "x = <><Label htmlFor=\"m\">Mail</Label><input id={'m'}/></>", "x = <><label htmlFor={id}>A</label><input id={id}/></>",
            "x = <input {...props}/>", "x = <Input/>", "x = <Field label='A'><input/></Field>", "x = <FormControl><input/></FormControl>",
            "x = <input type={type}/>", "x = '<input>'", "x = <label onClick={() => { a({b: {c: 1}}) }}><input/></label>",
        ]);
    }

    #[test]
    fn clicks_without_a_keyboard() {
        caught("QL28", Lang::Html, &[
            "<div onclick=\"go()\">a</div>", "<span role=button onclick=go()>a</span>", "<div class=card @click=\"open = true\">a</div>",
            "<li role=button tabindex=0 onclick=go()>a", "<div (click)=\"go()\">a</div>",
        ]);
        caught("QL28", Lang::Jsx, &[
            "x = <div onClick={go}/>", "x = <tr key={r.id} onClick={() => go(r.id)}><td>a</td></tr>",
            "x = <span role='button' tabIndex={0} onClick={go}/>",
        ]);
        clean(Lang::Html, &[
            "<button onclick=go()>a</button><a href=x onclick=go()>a</a><label onclick=go()>a</label>",
            "<div role=button tabindex=0 onclick=go() onkeydown=go()>a</div>",
            "<div role=button tabindex=0 onclick=go()>a</div><script>d.addEventListener('keydown', f)</script>",
            "<div role=button tabindex=0 @click=\"go\" @keydown.enter=\"go\">a</div>", "<div onclick=\"event.stopPropagation()\">a</div>",
            "<div onclick=\"if (event.target === this) close()\">a</div>", "<div class=modal-overlay onclick=close()></div>",
            "<div role=presentation onclick=go()><button>a</button></div>", "<div @click.outside=\"open = false\">a</div>",
            "<x-card onclick=go()></x-card><div onclick=\"\">a</div>", "<div aria-hidden=true onclick=go()></div>",
        ]);
        clean(Lang::Jsx, &[
            "x = <Card onClick={go}/>", "x = <motion.div onClick={go}/>", "x = <div {...getRootProps()} onClick={go}/>",
            "x = <div onClick={(e) => e.stopPropagation()}/>", "x = <div onClick={(e: React.MouseEvent) => { e.stopPropagation(); }}/>",
            "x = <div onClick={(e) => e.target === e.currentTarget && close()}/>", "x = <li role=\"option\" onClick={pick}/>",
            "x = <div role={r} tabIndex={0} onClick={go} onKeyDown={key}/>", "x = \"<div onclick='a()'>\"",
        ]);
    }

    #[test]
    fn an_ignore_comment_covers_the_next_line() {
        assert_eq!(hits(Lang::Html, "<!-- ui-lint-ignore QL28 -->\n<div onclick=go()>a</div>"), [""; 0]);
        assert_eq!(hits(Lang::Jsx, "// ui-lint-ignore QL27\nx = <input/>"), [""; 0]);
    }
}
