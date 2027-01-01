//! What a reader meets on a web page, for `q design render-check`: contrast of the shown text (R04), controls without a
//! name (R05), the way of the Tab key (R06) and text at 150 % (R07). `data/page-look.js` measures in the browser together
//! with `data/deck-look.js`; this file says what the browser is asked for and turns its answer into lines.
//!
//! FAIL only for what is certain: contrast below 3:1 on plain colours, and a control that a screen reader cannot name.

use crate::deck_pdf::{int, strings};
use crate::theme::Mark;
use qlib::obj;
use qlib::pyjson::{self, Value};
use std::collections::BTreeMap;

/// Below this contrast text fails in every size (WCAG 2, criterion 1.4.3); up to the level it needs it is a hint.
const FAIL_CONTRAST: f64 = 3.0;
/// Items that one line names.
const SHOWN: usize = 3;

/// What the probe is asked to do at `width` px; goes into the head of the page.
pub(crate) fn ask(mark: Option<&Mark>, width: i64, full: bool, firefox: bool) -> String {
    let mark = mark.map(|m| obj! {"name" => m.name.as_str(), "dark" => m.dark.as_str(), "idle" => m.idle});
    let v = obj! {"w" => width, "full" => full, "fox" => firefox, "mark" => mark.unwrap_or(Value::Null)};
    // who listens to clicks cannot be asked afterwards
    let clicks = if full {
        "var c=window.__rcClick=new Set(),a=EventTarget.prototype.addEventListener;EventTarget.prototype.addEventListener=\
         function(t){if(/^(click|mousedown|pointerdown)$/.test(t)&&this&&this.nodeType===1){c.add(this);}return \
         a.apply(this,arguments);};"
    } else {
        ""
    };
    format!("<script>window.__rcAsk={};{clicks}</script>", pyjson::dumps(&v, pyjson::Opts::default()))
}

/// The answer of one browser at one width; `data` is the `deep` part of the probe result.
pub(crate) struct Seen {
    pub width: i64,
    pub firefox: bool,
    pub data: Value,
}

pub(crate) type Line = (&'static str, &'static str, String);

fn word<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// The same finding at several widths is one finding. Keeps the order of appearance.
#[derive(Default)]
struct Items(Vec<(String, Vec<i64>)>);

impl Items {
    fn add(&mut self, text: String, width: i64) {
        match self.0.iter_mut().find(|i| i.0 == text) {
            Some(old) if old.1.contains(&width) => {}
            Some(old) => old.1.push(width),
            None => self.0.push((text, vec![width])),
        }
    }

    /// The first ones, with the widths of those that do not show at every width.
    fn say(&self, widths: usize) -> String {
        let one = |(text, at): &(String, Vec<i64>)| {
            if at.len() >= widths {
                return text.clone();
            }
            format!("{text} [{} px]", at.iter().map(i64::to_string).collect::<Vec<_>>().join(", "))
        };
        let mut said = self.0.iter().take(SHOWN).map(one).collect::<Vec<_>>().join("; ");
        if self.0.len() > SHOWN {
            said += &format!("; {} more (--json lists them)", self.0.len() - SHOWN);
        }
        said
    }
}

fn theme_name(dark: bool) -> &'static str {
    if dark { "dark" } else { "light" }
}

fn contrast_lines(seen: &[Seen], out: &mut Vec<Line>) {
    // by theme: certain and unreadable, certain, not certain
    let mut found: BTreeMap<bool, ([Items; 3], Vec<i64>)> = BTreeMap::new();
    // a theme that nothing in the page switches on: a hint for the site that may do it
    let mut idle = Vec::new();
    let mut texts = 0;
    for s in seen {
        for theme in list(&s.data, "themes") {
            texts = texts.max(int(theme, "n"));
            let dark = theme.get("dark").and_then(Value::as_bool).unwrap_or(false);
            if theme.get("idle").and_then(Value::as_bool) == Some(true) {
                idle.push(dark);
            }
            let (kinds, at) = found.entry(dark).or_default();
            at.push(s.width);
            for (key, sure) in [("contrast", true), ("unsure", false)] {
                for c in list(theme, key) {
                    let (r, times) = (c.get("r").and_then(Value::as_f64).unwrap_or(0.0), int(c, "n"));
                    let times = if times > 1 { format!(" x {times}") } else { String::new() };
                    let at = format!("\"{}\" at {}{times}", word(c, "t"), word(c, "e"));
                    let [low, faint, unsure] = &mut *kinds;
                    if !sure {
                        unsure.add(format!("{at} on {}", word(c, "why")), s.width);
                    } else {
                        let text = format!("{at} {r:.2}:1 (needs {}:1)", if int(c, "need") == 3 { "3" } else { "4.5" });
                        (if r < FAIL_CONTRAST { low } else { faint }).add(text, s.width);
                    }
                }
            }
        }
    }
    let (both, before) = (found.len() > 1, out.len());
    for (dark, (kinds, at)) in &found {
        let unused = idle.contains(dark);
        let mut place = if both { format!(" in the {} theme", theme_name(*dark)) } else { String::new() };
        if unused {
            place += ", which no script of the page switches on";
        }
        for ((status, what), items) in
            [("FAIL", "low contrast"), ("CHECK", "contrast below the usual level"), ("CHECK", "contrast not certain, look at a picture")]
                .into_iter()
                .zip(kinds)
        {
            if !items.0.is_empty() {
                out.push((if unused { "CHECK" } else { status }, "R04", format!("{what}{place}: {}", items.say(at.len()))));
            }
        }
    }
    if out.len() == before && !found.is_empty() {
        let themes = if both { "both themes".to_owned() } else { format!("one theme, {}", found.keys().map(|d| theme_name(*d)).collect::<String>()) };
        let said = if texts > 0 { format!("contrast of {texts} text(s) is enough ({themes})") } else { "no text to measure".to_owned() };
        out.push(("OK", "R04", said));
    }
}

fn name_lines(seen: &[Seen], out: &mut Vec<Line>) {
    let mut items = Items::default();
    for s in seen {
        for n in list(&s.data, "names") {
            items.add(word(n, "e").to_owned(), s.width);
        }
    }
    let widths = seen.len();
    out.push(if items.0.is_empty() {
        ("OK", "R05", "every control has a name for a screen reader".to_owned())
    } else {
        let m = format!("{} control(s) without a name for a screen reader: {}; give text, a label or aria-label", items.0.len(), items.say(widths));
        ("FAIL", "R05", m)
    });
}

fn keyboard_lines(seen: &[Seen], out: &mut Vec<Line>) {
    let mut kinds: [Items; 4] = Default::default();
    let (mut widths, mut stops, mut untested) = (0, 0, 0);
    for s in seen {
        let Some(k) = s.data.get("keys") else { continue };
        widths += 1;
        stops = stops.max(int(k, "n"));
        untested = untested.max(int(k, "untested"));
        let [positive, order, passed, faint] = &mut kinds;
        for i in list(k, "positive") {
            positive.add(format!("{} (tabindex {})", word(i, "e"), int(i, "i")), s.width);
        }
        for i in list(k, "order") {
            let way = if word(i, "way") == "above" { "up" } else { "against the reading direction" };
            order.add(format!("from {} {way} to {}", word(i, "a"), word(i, "b")), s.width);
        }
        for i in list(k, "out") {
            passed.add(format!("{} ({})", word(i, "e"), word(i, "why")), s.width);
        }
        for i in list(k, "faint") {
            faint.add(word(i, "e").to_owned(), s.width);
        }
    }
    if widths == 0 {
        return;
    }
    let before = out.len();
    let what = [
        "a positive tabindex goes before the whole page",
        "Tab does not follow the picture",
        "Tab does not reach what the mouse can use",
        "no visible change on keyboard focus",
    ];
    for (items, what) in kinds.iter().zip(what) {
        if !items.0.is_empty() {
            out.push(("CHECK", "R06", format!("{what}: {}", items.say(widths))));
        }
    }
    if untested > 0 {
        out.push(("CHECK", "R06", format!("focus style not measured on {untested} element(s): they do not keep the focus here")));
    }
    if out.len() == before {
        out.push(("OK", "R06", format!("Tab stops at {stops} element(s): order, reach and focus style without a hint")));
    }
}

fn large_text_lines(seen: &[Seen], out: &mut Vec<Line>) {
    let mut widths = Vec::new();
    let before = out.len();
    for s in seen {
        let Some(big) = s.data.get("big") else { continue };
        widths.push(s.width.to_string());
        let mut said = Vec::new();
        if int(big, "wide") > 0 {
            let off = strings(big, "off").join(", ");
            said.push(format!("the page scrolls sideways (content {} px; past the edge: {off})", int(big, "wide")));
        }
        for (how, what) in [("cut", "cut off"), ("spill", "out of its box")] {
            let mut items = Items::default();
            for c in list(big, "cut").iter().filter(|c| word(c, "how") == how) {
                items.add(format!("\"{}\" at {}", word(c, "t"), word(c, "e")), s.width);
            }
            if !items.0.is_empty() {
                said.push(format!("{what}: {}", items.say(1)));
            }
        }
        let mut items = Items::default();
        for o in list(big, "over") {
            items.add(format!("\"{}\" and \"{}\"", word(o, "a"), word(o, "b")), s.width);
        }
        if !items.0.is_empty() {
            said.push(format!("over each other: {}", items.say(1)));
        }
        if !said.is_empty() {
            out.push(("CHECK", "R07", format!("{} px, text at 150 %: {}", s.width, said.join(". "))));
        }
    }
    if out.len() == before && !widths.is_empty() {
        out.push(("OK", "R07", format!("{} px, text at 150 %: nothing cut off, over each other or sideways", widths.join(" and "))));
    }
}

/// The lines of R04-R07 over all widths of one browser.
pub(crate) fn lines(seen: &[Seen]) -> Vec<Line> {
    let mut out = Vec::new();
    let bad = seen.iter().find_map(|s| s.data.get("bad").and_then(Value::as_str));
    if let Some(why) = bad.or_else(|| seen.is_empty().then_some("the page did not finish rendering at any width")) {
        out.push(("CHECK", "R04", format!("contrast and names not measured everywhere ({why})")));
    }
    if !seen.is_empty() {
        contrast_lines(seen, &mut out);
        name_lines(seen, &mut out);
        keyboard_lines(seen, &mut out);
        large_text_lines(seen, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html_to_pdf::find_browser;
    use crate::render_check::measured_with;
    use crate::theme;
    use qlib::err::QErr;
    use std::path::Path;

    #[test]
    fn what_the_probe_is_asked() {
        let script = ask(None, 375, false, false);
        assert!(script.contains("\"w\": 375") && !script.contains("addEventListener"), "{script}");
        assert!(ask(None, 375, true, false).contains("addEventListener"));
    }

    #[test]
    fn one_finding_at_several_widths_is_one() -> Result<(), QErr> {
        let at = |width: i64, themes: &str, names: &str| -> Result<Seen, QErr> {
            let data = pyjson::loads(&format!("{{\"themes\":[{themes}],\"names\":[{names}]}}"))?;
            Ok(Seen { width, firefox: false, data })
        };
        let pale = r#"{"dark":false,"n":9,"contrast":[{"t":"một","e":"p","r":2.5,"need":4.5,"n":3},{"t":"二","e":"b","r":3.2,"need":4.5,"n":1}],"unsure":[]}"#;
        let night = r#"{"dark":true,"n":9,"contrast":[],"unsure":[{"t":"x","e":"h1","r":1,"need":3,"n":1,"why":"a picture"}]}"#;
        let both = format!("{pale},{night}");
        let got = lines(&[at(375, &both, r#"{"e":"a.x"}"#)?, at(768, pale, "")?]);
        let want = [
            ("FAIL", "R04", "low contrast in the light theme: \"một\" at p x 3 2.50:1 (needs 4.5:1)"),
            ("CHECK", "R04", "contrast below the usual level in the light theme: \"二\" at b 3.20:1 (needs 4.5:1)"),
            ("CHECK", "R04", "contrast not certain, look at a picture in the dark theme: \"x\" at h1 on a picture"),
            ("FAIL", "R05", "1 control(s) without a name for a screen reader: a.x [375 px]; give text, a label or aria-label"),
        ];
        assert_eq!(got.iter().map(|l| (l.0, l.1, l.2.as_str())).collect::<Vec<_>>(), want);
        assert_eq!(lines(&[]).first().map(|l| (l.0, l.1)), Some(("CHECK", "R04")));
        // a theme that nothing switches on is a hint only
        let unused = pale.replace("\"dark\":false", "\"dark\":true,\"idle\":true");
        let got = lines(&[at(375, &format!("{{\"dark\":false,\"n\":9}},{unused}"), "")?]);
        let want = ("CHECK", "R04", "low contrast in the dark theme, which no script of the page switches on: \"một\" at p x 3 2.50:1 (needs 4.5:1)");
        assert_eq!(got.first().map(|l| (l.0, l.1, l.2.as_str())), Some(want));
        assert!(got.iter().all(|l| l.0 != "FAIL"));
        Ok(())
    }

    /// The lines of one page at `width` px that are not OK, in the browser of this machine; `None` = none renders here.
    fn seen(css: &str, body: &str, width: i64) -> Result<Option<Vec<Line>>, QErr> {
        let Ok(browser) = find_browser(None) else { return Ok(None) };
        let page = format!("<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><title>t</title><style>{css}</style></head><body>{body}</body></html>");
        let Some(got) = measured_with(&browser, Path::new("x.html"), &page, width, &ask(theme::themes(Path::new("x.html"), &page).mark.as_ref(), width, true, false), 60)? else {
            return Ok(None);
        };
        let data = got.get("deep").cloned().unwrap_or(Value::Null);
        let mut all = lines(&[Seen { width, firefox: false, data }]);
        assert_eq!(all.iter().map(|l| l.1).collect::<std::collections::BTreeSet<_>>().len(), 4, "a part was not measured: {all:?}");
        all.retain(|l| l.0 != "OK");
        Ok(Some(all))
    }

    #[test]
    fn a_good_page_stays_clean() -> Result<(), QErr> {
        let form = "<a class=\"skip\" href=\"#m\">Bỏ qua phần đầu</a><nav><a href=\"#a\">Đơn hàng</a> <a href=\"#b\">在庫</a> <a href=\"#c\">Reports</a>\
                    <button aria-label=\"Mở trình đơn\"><svg width=\"20\" height=\"20\" aria-hidden=\"true\"><rect width=\"9\" height=\"9\"/></svg></button></nav>\
                    <main id=\"m\"><label>Tên khách <input placeholder=\"Nguyễn Văn A\"></label><label><input type=\"checkbox\" class=\"h\"><i class=\"box\"></i>配送する</label>\
                    <label><input type=\"radio\" name=\"r\"> Một</label><label><input type=\"radio\" name=\"r\"> Hai</label>\
                    <div role=\"tablist\"><button role=\"tab\">Ngày</button><button role=\"tab\" tabindex=\"-1\">Tuần</button></div>\
                    <details><summary>Thêm</summary><button>Đặt lại</button></details><div class=\"card\"><h3><a href=\"#x\">Kho A</a></h3>Mở thẻ</div>\
                    <button disabled style=\"color:#ccc;background:#eee\">Gửi</button><p class=\"one\">Một dòng dài bị cắt bằng dấu ba chấm, đúng như người thiết kế muốn, ở mọi cỡ chữ của trang này</p>\
                    <div class=\"frame\"><p class=\"two\">長い説明文です。長い説明文です。長い説明文です。長い説明文です。長い説明文です。長い説明文です。長い説明文です。長い説明文です。長い説明文です。長い説明文です。</p></div></main>\
                    <script>document.querySelector('.card').addEventListener('click',function(){});document.querySelector('nav button').onclick=function(){document.documentElement.dataset.theme='dark'}</script>";
        let css = ":root{--b:#fff;--f:#1b2430}[data-theme=dark]{--b:#12161c;--f:#e8edf3}body{margin:16px;font:16px/1.6 sans-serif;background:var(--b);color:var(--f)}\
                   a{color:inherit}button,input{font:inherit;color:inherit;background:var(--b)}input::placeholder{color:inherit}.skip{position:absolute;top:-60px}.skip:focus{top:0}\
                   .h{position:absolute;opacity:0}.box{display:inline-block;width:16px;height:16px;border:1px solid}.h:focus-visible+.box{box-shadow:0 0 0 3px #38f}\
                   button:focus-visible{outline:none;box-shadow:0 0 0 3px #38f}.card{cursor:pointer}.one{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}\
                   .frame{border:1px solid;width:200px}.two{display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}";
        // light words on a dark veil over a picture, on a box of ::before, on a gradient; words that come when one scrolls
        let hero = "<section class=\"hero\"><h1>港のカフェ</h1><a class=\"btn\" href=\"#\">Đặt bàn</a></section><section class=\"g\">Bread and soup</section>\
                    <div style=\"height:1500px\"></div><p class=\"in\">Mở cửa mỗi ngày</p><div class=\"log\"><p>một</p><p>hai</p><p>ba</p><p>bốn</p></div><p>Dòng cuối trang</p>\
                    <script>new IntersectionObserver(function(l){l.forEach(function(i){if(i.isIntersecting){i.target.className='';}});}).observe(document.querySelector('.in'))</script>";
        let dark = "body{margin:0;background:#101010;color:#f2f2f2;font:17px/1.6 serif}.hero{padding:60px;background:linear-gradient(rgba(0,0,0,.7),rgba(0,0,0,.7)),url(data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7)}\
                    .btn{position:relative;z-index:0;color:#101010;padding:12px 24px}.btn::before{content:'';position:absolute;inset:0;background:#f6c667;z-index:-1}\
                    .g{background:linear-gradient(90deg,#1b2735,#3a4a63);padding:20px}.in{opacity:0}.log{height:60px;overflow:auto}";
        for (css, body) in [(css, form), (dark, hero)] {
            for width in [375, 1280] {
                let Some(got) = seen(css, body, width)? else { return Ok(()) };
                assert_eq!(got, Vec::<Line>::new(), "{width}");
            }
        }
        Ok(())
    }

    /// Components with an open shadow root: `NAME|what its shadow root holds`.
    fn component(parts: &[&str]) -> String {
        let one = |p: &&str| {
            let (name, inner) = p.split_once('|').unwrap_or((p, ""));
            format!("customElements.define('{name}',class extends HTMLElement{{constructor(){{super();this.attachShadow({{mode:'open'}}).innerHTML=`{inner}`}}}});")
        };
        format!("<script>{}</script>", parts.iter().map(one).collect::<String>())
    }

    #[test]
    fn shadow_roots_labels_and_layers_are_seen_as_they_are_painted() -> Result<(), QErr> {
        let plain = "body{margin:16px;font:16px/1.5 sans-serif}p{margin:0}";
        let card = "x-card|<style>div{background:#123;padding:9px}button{background:#eee;color:#111}</style><div><slot></slot><button><slot name=act>Gửi</slot></button></div>";
        let icon = "x-icon|<svg width=20 height=20><rect width=9 height=9></rect></svg>";
        let good: Vec<(&str, String)> = vec![
            // light words of the page on the dark box of the component, a name through a slot, a name inside a shadow root
            ("x-card{color:#fff}", format!("<x-card>Đơn hàng<b slot=act>承認</b></x-card>{}", component(&[card]))),
            ("", format!("<x-a></x-a>{}", component(&["x-a|<span id=n hidden>閉じる</span><button aria-labelledby=n><svg width=9 height=9></svg></button><label for=i>Tên</label><input id=i>"]))),
            ("", "<button><svg role=img aria-labelledby=t1 width=20 height=20></svg></button><span id=t1 hidden>Đóng</span><a href=#><img src=data:, width=9 height=9 aria-labelledby=t2></a><div hidden><p id=t2>Trang chủ</p></div>".into()),
            ("", format!("<button aria-label=Tìm><x-icon></x-icon></button>{}", component(&[icon]))),
            // a closed shadow root says nothing: no verdict
            ("", "<button><x-c></x-c></button><script>customElements.define('x-c',class extends HTMLElement{constructor(){super();this.attachShadow({mode:'closed'}).innerHTML='Lưu'}})</script>".into()),
            // ornaments of ::before, seen through, behind and on hover
            (".h{position:relative;color:#fff;background:#123;padding:9px}.h::before{content:'';position:absolute;inset:0;background:#fff;opacity:0;pointer-events:none}", "<div class=h><p>Rê chuột</p></div>".into()),
            // the browser never names a row, a row group or a column, and it names the table at its caption
            ("thead tr{background:#123}th{color:#fff}tfoot{background:#234;color:#fff}.k{background:#345}td.w{color:#fff}", "<table><colgroup><col><col class=k></colgroup><thead><tr><th>Tên<th>数</tr></thead><tbody><tr><td>An<td class=w>3</tr></tbody><tfoot><tr><td>Cộng<td class=w>3</tr></tfoot></table>".into()),
            ("table{background:#123;color:#fff}caption{color:#222}", "<table><caption>Bảng 1</caption><tr><td>An<td>3</tr></table>".into()),
        ];
        for (css, body) in &good {
            let Some(got) = seen(&format!("{plain}{css}"), body, 1280)? else { return Ok(()) };
            assert_eq!(got, Vec::<Line>::new(), "{body}");
        }
        let pale = "<p style=color:#ddd>Chữ nhạt dưới lớp phủ</p>";
        let closed = ".m{position:fixed;inset:0;opacity:0;pointer-events:none;background:linear-gradient(#000,#111)}.m div{background:#000;height:400px;color:#fff}";
        let bad: Vec<(&str, String, &str, &str)> = vec![
            ("", format!("<x-a></x-a>{}", component(&["x-a|<x-b></x-b>", "x-b|<p style=color:#ddd>Nhạt trong hai lớp</p>"])), "R04", "\"Nhạt trong hai lớp\" at p in x-b"),
            (".c{display:contents;color:#ddd}", "<p><span class=c>Không có khung riêng</span></p>".into(), "R04", "Không có khung riêng"),
            ("x-card{color:#234}", format!("<x-card>Tối trên tối</x-card>{}", component(&[card])), "R04", "Tối trên tối"),
            ("", format!("<x-a></x-a>{}", component(&["x-a|<button></button>"])), "R05", "button in x-a"),
            ("", format!("<button class=t><x-icon></x-icon></button>{}", component(&[icon])), "R05", "button.t"),
            ("thead tr{background:#123}th{color:#234}", "<table><thead><tr><th>Tối trên hàng tối</tr></thead></table>".into(), "R04", "Tối trên hàng tối"),
            // a closed dialog lies over the page, and the page is read all the same
            (closed, format!("{pale}<div class=m><div>Hộp thoại</div></div>"), "R04", "Chữ nhạt dưới lớp phủ"),
            (".m{position:fixed;inset:0;visibility:hidden;background:#000}", format!("{pale}<div class=m>Hộp thoại</div>"), "R04", "Chữ nhạt dưới lớp phủ"),
            ("", format!("{pale}<dialog>Hộp thoại</dialog>"), "R04", "Chữ nhạt dưới lớp phủ"),
            ("body::before{content:'';position:fixed;inset:0;pointer-events:none;background:repeating-linear-gradient(#0000 0 2px,#0001 2px 3px)}", pale.into(), "R04", "Chữ nhạt dưới lớp phủ"),
        ];
        for (css, body, rule, part) in &bad {
            let Some(got) = seen(&format!("{plain}{css}"), body, 1280)? else { return Ok(()) };
            assert!(got.iter().any(|l| l.1 == *rule && l.2.contains(part)), "{body}: {got:?}");
            assert!(got.iter().all(|l| l.1 == *rule), "a second kind of finding, {body}: {got:?}");
        }
        // an open dialog hides the page: only its own words are read
        let open = ".m{position:fixed;inset:0;background:rgba(0,0,0,.8)}.m div{background:#fff;color:#111;margin:200px}";
        for body in [format!("{pale}<div class=m><div>Hộp thoại</div></div>"), format!("{pale}<dialog>Hộp thoại</dialog><script>document.querySelector('dialog').showModal()</script>")] {
            let css = if body.contains("<dialog") { "dialog::backdrop{background:#000d}" } else { open };
            let Some(got) = seen(&format!("{plain}{css}"), &body, 1280)? else { return Ok(()) };
            assert!(got.iter().all(|l| !l.2.contains("Chữ nhạt")), "{body}: {got:?}");
        }
        Ok(())
    }

    #[test]
    fn many_texts_do_not_take_forever() -> Result<(), QErr> {
        // two of 3,000 texts lie over each other, one is pale, far down the page
        let end = "<p style=color:#ccc>Dòng nhạt</p><div style=position:relative;height:30px><p style=position:absolute;top:0>Tên khách</p><p style=position:absolute;top:12px>Địa chỉ</p></div>";
        let timed = |texts: usize| -> Result<Option<std::time::Duration>, QErr> {
            let body: String = (0..texts).map(|i| format!("<p>Dòng số {i}</p>")).chain([end.to_string()]).collect();
            let start = std::time::Instant::now();
            let Some(got) = seen("body{font:16px/1.5 sans-serif}p{margin:0}div p{width:300px}", &body, 1280)? else { return Ok(None) };
            assert!(got.iter().any(|l| l.0 == "FAIL" && l.2.contains("Dòng nhạt")), "{got:?}");
            Ok(Some(start.elapsed()))
        };
        // against a short page right before and after, not against the clock: a busy machine slows all three.
        // Measured: 4 to 5 times as long, 3 to 4 on a busy machine; the old way took 23 times as long
        let (Some(before), Some(long), Some(after)) = (timed(3)?, timed(3000)?, timed(3)?) else { return Ok(()) };
        assert!(long < before.max(after) * 10, "{long:?} for 3,000 texts, {before:?} and {after:?} for 3");
        Ok(())
    }

    #[test]
    fn every_kind_of_fault_is_found() -> Result<(), QErr> {
        let plain = "body{margin:16px;font:16px/1.5 sans-serif}";
        let cases: &[(&str, &str, i64, &str, &str, &str)] = &[
            ("", "<p style=color:#bbb>Chữ quá nhạt</p>", 1280, "FAIL", "R04", "low contrast: \"Chữ quá nhạt\" at p 1.91:1 (needs 4.5:1)"),
            ("", "<p style=color:#808080>文字が薄い</p>", 1280, "CHECK", "R04", "contrast below the usual level: \"文字が薄い\" at p 3.94:1"),
            ("[data-theme=dark]{background:#111;color:#eee}[data-theme=dark] p{color:#444}", "<p>Ghi chú</p><script>window.night=function(){document.documentElement.setAttribute('data-theme','dark')}</script>", 1280, "FAIL", "R04", "low contrast in the dark theme: "),
            (":root[data-theme=dark]{background:#111;color:#eee}:root[data-theme=dark] p{color:#444}", "<p>Ghi chú</p>", 1280, "CHECK", "R04", "in the dark theme, which no script of the page switches on"),
            ("p{background:linear-gradient(90deg,#fff,#024);color:#fff}", "<p>White on both</p>", 1280, "CHECK", "R04", "on a gradient"),
            ("p{background:url(data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7);color:#fff}", "<p>Chữ trên ảnh</p>", 1280, "CHECK", "R04", "on a picture"),
            ("input::placeholder{color:#ccc}", "<label>Tên <input placeholder=\"Nguyễn Văn A\"></label>", 1280, "FAIL", "R04", "Nguyễn Văn A"),
            ("", "<div style=height:3000px></div><p style=color:#ccc>Cuối trang</p>", 1280, "FAIL", "R04", "Cuối trang"),
            ("@media(max-width:400px){p{color:#ccc}}", "<p>Chỉ trên máy nhỏ</p>", 375, "FAIL", "R04", "Chỉ trên"),
            ("i::before{content:'\\e001'}", "<button class=x><i></i></button><a href=#><img src=data:, width=9 height=9></a><input class=q><select class=s></select>", 1280, "FAIL", "R05", "4 control(s) without a name for a screen reader: button.x; a; input.q; 1 more"),
            ("", "<input aria-label=a tabindex=3>", 1280, "CHECK", "R06", "positive tabindex goes before the whole page: input (tabindex 3)"),
            ("div{display:flex;flex-direction:row-reverse}", "<div><button id=a>Lưu</button><button id=b>Hủy</button></div>", 1280, "CHECK", "R06", "from button#a against the reading direction to button#b"),
            ("div{display:flex;flex-direction:column-reverse}", "<div><a href=# id=a>Dưới</a><a href=# id=b>Trên</a></div>", 1280, "CHECK", "R06", "from a#a up to a#b"),
            (".c{cursor:pointer}", "<div class=c>Mở</div><script>document.querySelector('.c').addEventListener('click',function(){})</script>", 1280, "CHECK", "R06", "div.c (a click handler)"),
            ("", "<span role=button class=s>削除</span><button tabindex=-1 class=u>Ẩn</button>", 1280, "CHECK", "R06", "span.s (role=button); button.u (tabindex=-1)"),
            (".l:focus{outline:none}", "<a class=l href=#>Liên kết</a>", 1280, "CHECK", "R06", "no visible change on keyboard focus: a.l"),
            ("p{white-space:nowrap}", "<p>Một dòng dài vừa khít màn hình điện thoại</p>", 375, "CHECK", "R07", "the page scrolls sideways"),
            ("p{height:78px;overflow:hidden;width:320px}", "<p>Khung cao cố định chứa hai dòng chữ, đủ chỗ ở cỡ thường nhưng không đủ khi chữ to</p>", 375, "CHECK", "R07", "cut off"),
            ("a{display:block;height:26px;width:200px;background:#024;color:#fff}", "<a href=#>Đặt hàng ngay hôm nay</a>", 1280, "CHECK", "R07", "out of its box"),
            ("div{position:relative;height:80px}p{position:absolute;margin:0;top:0}p+p{top:26px}", "<div><p>Tên khách hàng dài trong khung</p><p>Địa chỉ giao hàng của khách</p></div>", 375, "CHECK", "R07", "over each other"),
        ];
        for some in cases.chunks(4) {
            let all: Vec<_> = std::thread::scope(|s| {
                let run = |c: &&(&str, &str, i64, &str, &str, &str)| seen(&format!("{plain}{}", c.0), c.1, c.2);
                let started: Vec<_> = some.iter().map(|c| s.spawn(move || run(&c))).collect();
                started.into_iter().map(std::thread::ScopedJoinHandle::join).collect()
            });
            for ((_, body, _, status, rule, part), got) in some.iter().zip(all) {
                let Some(got) = got.map_err(|_| QErr::failed("a render stopped"))?? else { return Ok(()) };
                assert!(got.iter().any(|l| l.0 == *status && l.1 == *rule && l.2.contains(part)), "{body}: {got:?}");
                assert!(got.iter().all(|l| l.1 == *rule), "a second kind of finding, {body}: {got:?}");
            }
        }
        Ok(())
    }
}
