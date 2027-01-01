//! `q design shot AFTER --before BEFORE`: what a change did to a page. Two pages are taken whole at the same widths (or two
//! earlier PNG files are read) and compared pixel by pixel: the share that changed, the regions, and one picture with both
//! sides. A page that grew or shrank in one place is compared below that place at its new position, so that one more line
//! at the top does not count as a changed page.

use crate::deck_pdf::URL;
use crate::html_to_pdf::{HEAD, TempDir, base_tag, before_body_end, find_browser, has_ext, insert_after, no_shares, prepare, py_path, screenshot};
use crate::png::{self, Image, Rgb};
use crate::render_check;
use crate::report_check::{is_match, read_html};
use qlib::args::Args;
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{fs, obj, out};
use std::path::Path;

const WIDTHS: [i64; 2] = [375, 1280];
const SCREEN: i64 = 900;
/// Screens of one page in one picture.
const MAX_SCREENS: i64 = 10;
/// The same colour, as a person sees it: per channel, of 255.
const SAME: u8 = 3;
/// Changed parts closer than this are one region.
const CELL: usize = 16;
const REGIONS: usize = 6;
/// Equal rows shown above and below a change.
const AROUND: usize = 40;
const RED: Rgb = [214, 32, 32];

/// Movement ends at once, what waits for the reader to scroll is there at once (whether a frame reports it in time is a
/// matter of luck, and the same page would differ from itself), and what stays in the window while a page scrolls shows on the first screen only.
const STILL: &str = concat!(
    "<style>*,*::before,*::after{transition:none!important;animation-duration:.001s!important;animation-delay:0s!important;",
    "animation-iteration-count:1!important;scroll-behavior:auto!important;caret-color:transparent!important}</style>",
    "<script>(function(){var m=/^q-part-(\\d+)$/.exec(window.name),y=m?Number(m[1]):0;function go(){if(!y){return;}",
    "document.querySelectorAll('body *').forEach(function(e){var p=getComputedStyle(e).position;",
    "if(p==='fixed'){e.style.setProperty('visibility','hidden','important');}",
    "if(p==='sticky'){e.style.setProperty('position','relative','important');e.style.setProperty('inset','auto','important');}});",
    "window.scrollTo(0,y);}function end(){document.getAnimations().forEach(function(a){try{a.finish();}catch(x){a.cancel();}});}",
    "window.IntersectionObserver=function(f){var me=this;me.observe=function(e){setTimeout(function(){var b=e.getBoundingClientRect();",
    "f([{target:e,isIntersecting:true,intersectionRatio:1,time:0,boundingClientRect:b,intersectionRect:b,rootBounds:null}],me);},0);};",
    "me.unobserve=me.disconnect=function(){};me.takeRecords=function(){return[];};};window.addEventListener('load',function(){go();setTimeout(function(){go();end();},300);setTimeout(end,1500);});})();</script>",
);

/// The whole page as one picture, `width` px wide; the text is a remark for the reader. `Err` = why there is none.
pub(crate) fn whole_page(
    browser: &str, source: &Path, page: &str, width: i64, timeout: i64,
) -> Result<Result<(Image, Option<String>), String>, QErr> {
    let Some((height, framed)) = render_check::page_height(browser, source, page, width, timeout)? else {
        return Ok(Err("the page did not finish rendering, or this browser prints nothing headless here".to_owned()));
    };
    let (head, page) = (base_tag(source, page) + STILL, &no_shares(page));
    let copy = insert_after(&HEAD, page, &head).unwrap_or_else(|| format!("{head}{page}"));
    let work = TempDir::new("q-shot-")?;
    let (file, png) = (work.file("page.html"), work.file("page.png"));
    let screens = ((height + SCREEN - 1).div_euclid(SCREEN)).clamp(1, MAX_SCREENS);
    let (open, tall, note) = if screens == 1 || !framed {
        let note = (screens > 1).then(|| "the page behaves differently inside a frame: only its first screen was taken".to_owned());
        (before_body_end(&copy, ""), SCREEN, note)
    } else {
        fs::write_text_native(&work.file("part.html"), &copy)?;
        let whole = height.min(screens * SCREEN);
        let part = |i: i64| {
            let (shown, from) = if i + 1 < screens { (SCREEN, i * SCREEN) } else { (whole - i * SCREEN, whole - SCREEN) };
            format!(
                "<div style=\"height:{shown}px;overflow:hidden\"><iframe name=\"q-part-{from}\" src=\"part.html\" style=\"display:block;border:0;width:{width}px;height:{SCREEN}px;margin-top:{}px\"></iframe></div>",
                shown - SCREEN
            )
        };
        let parts: String = (0..screens).map(part).collect();
        let note = (height > whole).then(|| format!("the page is {height} px long: only the first {whole} px were taken"));
        let doc = format!("<!doctype html><html><head><meta charset=\"utf-8\"><title>parts</title></head><body style=\"margin:0\">{parts}</body></html>");
        (doc, whole, note)
    };
    fs::write_text_native(&file, &open)?;
    if let Err(why) = screenshot(browser, &file, &png, (width, tall), timeout)? {
        return Ok(Err(why));
    }
    Ok(png::read(&std::fs::read(&png)?).map(|img| (img, note)).map_err(|why| format!("the picture {why}")))
}

/// The two pictures row by row: which row of each one lies at a line, and which pixels differ there.
struct Lines {
    rows: Vec<(Option<usize>, Option<usize>, Vec<bool>)>,
    /// The first line of the rows that only one side has.
    from: usize,
}

fn differ(a: &[Rgb], b: &[Rgb]) -> Vec<bool> {
    a.iter().zip(b).map(|(x, y)| x.iter().zip(y).any(|(p, q)| p.abs_diff(*q) > SAME)).collect()
}

/// `differ` for row `i` of `a` and row `j` of `b` below an insertion: a block of 65.6 px moves some boxes by 65 px and
/// some by 66, so a pixel that stands one row higher or lower on the other side did not change.
fn differ_moved(a: &Image, b: &Image, i: usize, j: usize) -> Vec<bool> {
    let row = |img: &Image, at: usize| img.rows.get(at).cloned().unwrap_or_default();
    let (one, two) = (row(a, i), row(b, j));
    let mut marks = differ(&one, &two);
    if count(&marks) == 0 {
        return marks;
    }
    for (near_a, near_b) in [(i.checked_sub(1), Some(j + 1)), (Some(i + 1), j.checked_sub(1))] {
        let (Some(near_a), Some(near_b)) = (near_a, near_b) else { continue };
        let (up, down) = (differ(&one, &row(b, near_b)), differ(&row(a, near_a), &two));
        marks.iter_mut().zip(up.iter().zip(&down)).for_each(|(m, (u, d))| *m &= *u || *d);
    }
    marks
}

fn count(row: &[bool]) -> usize {
    row.iter().filter(|c| **c).count()
}

/// Equal heights: row against row. Otherwise the place where the extra rows stand is the one that leaves the fewest
/// changed pixels: above it the rows are counted from the top, below it from the foot of the page.
fn align(a: &Image, b: &Image) -> Lines {
    let (ha, hb) = (a.height(), b.height());
    let (short, extra) = (ha.min(hb), ha.abs_diff(hb));
    let (da, db) = if hb > ha { (0, extra) } else { (extra, 0) };
    let row = |i: usize, j: usize| match (a.rows.get(i), b.rows.get(j)) {
        (Some(x), Some(y)) => differ(x, y),
        _ => Vec::new(),
    };
    let top: Vec<usize> = (0..short).map(|i| count(&row(i, i))).collect();
    let from = if extra == 0 {
        short
    } else {
        let below: Vec<usize> = (0..short).map(|i| count(&differ_moved(a, b, i + da, i + db))).collect();
        let mut cost: usize = below.iter().sum();
        let mut best = (cost, 0);
        for (i, (t, u)) in top.iter().zip(&below).enumerate() {
            cost = cost + t - u;
            if cost < best.0 {
                best = (cost, i + 1);
            }
        }
        best.1
    };
    let mut rows: Vec<_> = (0..from).map(|i| (Some(i), Some(i), row(i, i))).collect();
    let only = |i: usize| if hb > ha { (None, Some(i), vec![true; b.width]) } else { (Some(i), None, vec![true; a.width]) };
    rows.extend((from..from + extra).map(only));
    rows.extend((from..short).map(|i| (Some(i + da), Some(i + db), differ_moved(a, b, i + da, i + db))));
    Lines { rows, from }
}

/// The share in words: a change that rounds to nothing is still a change.
fn said(share: f64, changed: usize) -> String {
    if share < 0.005 { format!("less than 0.01 % of the pixels changed ({changed} px)") } else { format!("{share:.2} % of the pixels changed") }
}

/// A changed part: `left`, `top`, `right`, `bottom` in px, the last two not included.
type Region = (usize, usize, usize, usize);

fn regions(lines: &Lines, width: usize) -> Vec<Region> {
    let (cols, high) = (width.div_ceil(CELL), lines.rows.len().div_ceil(CELL));
    let mut cells: Vec<Option<Region>> = vec![None; cols * high];
    for (y, (_, _, marks)) in lines.rows.iter().enumerate() {
        for (x, _) in marks.iter().enumerate().filter(|m| *m.1) {
            if let Some(cell) = cells.get_mut(y / CELL * cols + x / CELL) {
                let c = cell.get_or_insert((x, y, x + 1, y + 1));
                *c = (c.0.min(x), c.1.min(y), c.2.max(x + 1), c.3.max(y + 1));
            }
        }
    }
    let mut found = Vec::new();
    for start in 0..cells.len() {
        let Some(first) = cells.get_mut(start).and_then(Option::take) else { continue };
        let (mut all, mut open) = (first, vec![start]);
        while let Some(at) = open.pop() {
            let (cy, cx) = (at / cols, at % cols);
            for y in cy.saturating_sub(2)..(cy + 3).min(high) {
                for x in cx.saturating_sub(2)..(cx + 3).min(cols) {
                    if let Some(c) = cells.get_mut(y * cols + x).and_then(Option::take) {
                        all = (all.0.min(c.0), all.1.min(c.1), all.2.max(c.2), all.3.max(c.3));
                        open.push(y * cols + x);
                    }
                }
            }
        }
        found.push(all);
    }
    found.sort_by_key(|r| (std::cmp::Reverse((r.2 - r.0) * (r.3 - r.1)), r.1));
    found
}

/// Before on the left, after on the right. Equal parts are pale and long equal stretches are left out; a red frame
/// stands around every region.
fn picture(a: &Image, b: &Image, lines: &Lines, regions: &[Region]) -> Image {
    let (width, gap) = (a.width, 16);
    let mut keep = vec![false; lines.rows.len()];
    for r in regions {
        keep.iter_mut().take(r.3 + AROUND).skip(r.1.saturating_sub(AROUND)).for_each(|k| *k = true);
    }
    let pale = |p: &Rgb| p.map(|c| 255 - (255 - c) / 5 * 2);
    let side = |img: &Image, at: Option<usize>, y: usize, marks: &[bool]| -> Vec<Rgb> {
        let mut row: Vec<Rgb> = match at.and_then(|i| img.rows.get(i)) {
            Some(row) => row.iter().zip(marks).map(|(p, changed)| if *changed { *p } else { pale(p) }).collect(),
            None => vec![[222; 3]; width],
        };
        for r in regions {
            // the frame stands outside the region where there is room
            let (left, top, right, foot) = (r.0.saturating_sub(4), r.1.saturating_sub(4), (r.2 + 4).min(width), r.3 + 4);
            if y < top || y >= foot {
                continue;
            }
            let whole = y < top + 2 || y + 2 >= foot;
            let edge = |x: usize| whole || x < left + 2 || x + 2 >= right;
            row.iter_mut().enumerate().take(right).skip(left).filter(|(x, _)| edge(*x)).for_each(|(_, p)| *p = RED);
        }
        row
    };
    let mut rows = Vec::new();
    let mut left_out = false;
    for (y, ((ia, ib, marks), kept)) in lines.rows.iter().zip(&keep).enumerate() {
        if !kept {
            left_out = true;
            continue;
        }
        if left_out && !rows.is_empty() {
            rows.extend(vec![vec![[90; 3]; width * 2 + gap]; 4]);
        }
        left_out = false;
        let mut row = side(a, *ia, y, marks);
        row.extend(vec![[90; 3]; gap]);
        row.extend(side(b, *ib, y, marks));
        rows.push(row);
    }
    Image { width: width * 2 + gap, rows }
}

/// One side of the comparison at one width.
fn load(
    browser: Option<&str>, path: &str, width: i64, timeout: i64,
) -> Result<Result<(Image, Option<String>), String>, QErr> {
    let source = Path::new(path);
    if has_ext(source, &["png"]) {
        return Ok(png::read(&std::fs::read(source)?).map(|i| (i, None)).map_err(|why| format!("{path} {why}")));
    }
    let Some(page) = read_html(source)? else { return Ok(Err(format!("{path} is not UTF-8 text"))) };
    let got = whole_page(browser.unwrap_or(""), source, &page, width, timeout)?;
    Ok(got.map_err(|why| format!("{path} at {width} px: {why}")))
}

/// `q design shot AFTER --before BEFORE …`
pub(crate) fn main(a: &Args) -> Result<i32, QErr> {
    let say = |code: i32, m: &str| {
        out::line(&format!("shot: {m}"));
        Ok(code)
    };
    let (given, timeout) = ([a.value("before").unwrap_or(""), a.pos("file").unwrap_or("")], a.int("timeout").unwrap_or(60));
    let [before, after] = given.map(py_path);
    for (arg, path) in given.iter().zip([&before, &after]) {
        if is_match(&URL, arg) || !has_ext(Path::new(path), &["html", "htm", "png"]) || !Path::new(path).is_file() {
            return say(2, &format!("--before compares existing local .html or .png files (URLs are refused): {arg}"));
        }
    }
    if a.value("page").is_some() || a.value("height").is_some() {
        return say(2, "--before takes whole pages; leave out --page and --height");
    }
    let mut widths = a.int("width").map_or(WIDTHS.to_vec(), |w| vec![w]);
    if widths.iter().any(|w| !(200..=4000).contains(w)) {
        return say(2, "--width must be a number between 200 and 4000");
    }
    let pictures @ [old_is_png, new_is_png] = [&before, &after].map(|p| has_ext(Path::new(p), &["png"]));
    if let Some(p) = [&before, &after].into_iter().zip(pictures).find(|(_, png)| *png).map(|(p, _)| p) {
        // a picture is as wide as it is
        match png::read(&std::fs::read(p)?) {
            Ok(img) => widths = vec![i64::try_from(img.width).unwrap_or(0)],
            Err(why) => return say(1, &format!("{p} {why}")),
        }
    }
    let base = a.value("out").filter(|o| !o.is_empty()).map(|o| Path::new(o).to_path_buf());
    if base.as_ref().is_some_and(|o| !has_ext(o, &["png"])) {
        return say(2, "--out must end with .png");
    }
    let target = |width: i64| {
        let file = base.clone().unwrap_or_else(|| {
            let stem = Path::new(&after).file_stem().unwrap_or_default().to_string_lossy().into_owned();
            Path::new(&after).with_file_name(format!("{stem}-compare.png"))
        });
        if widths.len() < 2 {
            return py_path(&file.to_string_lossy());
        }
        let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        py_path(&file.with_file_name(format!("{stem}-{width}.png")).to_string_lossy())
    };
    if let Some(old) = widths.iter().map(|w| target(*w)).find(|t| Path::new(t).exists() && !a.flag("force") && !a.flag("dry-run")) {
        return say(2, &format!("{old} exists; use another name or --force"));
    }
    let browser = if pictures == [true, true] {
        None
    } else {
        match find_browser(a.value("browser")) {
            Ok(browser) => Some(browser),
            Err(why) => return say(3, &format!("{why} Nothing was compared.")),
        }
    };
    let (mut lines, mut results): (Vec<String>, Vec<Value>) = (Vec::new(), Vec::new());
    for width in &widths {
        let pair = std::thread::scope(|s| {
            let first = s.spawn(|| load(browser.as_deref(), &before, *width, timeout));
            let second = load(browser.as_deref(), &after, *width, timeout);
            (first.join().unwrap_or_else(|_| Err(QErr::failed("a render stopped"))), second)
        });
        let (one, two) = match (pair.0?, pair.1?) {
            (Ok(one), Ok(two)) => (one, two),
            (Err(why), _) | (_, Err(why)) => return say(1, &why),
        };
        let ((mut old, note_a), (mut new, note_b)) = (one, two);
        let mut notes: Vec<String> = [(&before, note_a), (&after, note_b)].into_iter().filter_map(|(p, n)| Some(format!("{p}: {}", n?))).collect();
        if old.width != new.width {
            return say(2, &format!("the pictures are {} and {} px wide; take both at the same width", old.width, new.width));
        }
        let first = usize::try_from(SCREEN).unwrap_or(0);
        let (tall_old, tall_new) = (old.height(), new.height());
        for (is_png, this, other) in [(old_is_png, tall_old, &mut new), (new_is_png, tall_new, &mut old)] {
            // `q design shot` without --page takes the first screen
            if is_png && this == first && other.height() > first {
                other.rows.truncate(first);
                notes.push(format!("one picture shows the first {first} px only, so only these were compared; take it with --page full"));
            }
        }
        let aligned = align(&old, &new);
        let changed: usize = aligned.rows.iter().map(|r| count(&r.2)).sum();
        let (whole, found) = ((aligned.rows.len() * old.width).max(1), regions(&aligned, old.width));
        let share = changed as f64 * 100.0 / whole as f64;
        let mut m = if changed == 0 {
            format!("{width} px: no pixel changed")
        } else {
            format!("{width} px: {}, {} region(s)", said(share, changed), found.len())
        };
        let grown = new.height().abs_diff(old.height());
        if grown > 0 {
            let word = if new.height() > old.height() { "taller" } else { "shorter" };
            m += &format!("; the page is {grown} px {word} at y {}, what follows was compared at its new place", aligned.from);
        }
        lines.push(m);
        for r in found.iter().take(REGIONS) {
            lines.push(format!("  x {}-{}, y {}-{}", r.0, r.2, r.1, r.3));
        }
        if found.len() > REGIONS {
            lines.push(format!("  {} smaller one(s) more (--json lists them)", found.len() - REGIONS));
        }
        lines.extend(notes.iter().map(|n| format!("  CHECK: {n}")));
        let png = target(*width);
        let written = changed > 0 && !a.flag("dry-run");
        if written {
            let bytes = png::write(&picture(&old, &new, &aligned, &found))?;
            fs::write_bytes(&prepare(&png)?, &bytes)?;
            lines.push(format!("  wrote {png} (before | after; what did not change is pale or left out)"));
        }
        let boxes: Vec<Value> = found.iter().map(|r| obj! {"left" => r.0, "top" => r.1, "right" => r.2, "bottom" => r.3}).collect();
        results.push(obj! {
            "width" => *width, "changed_percent" => if share < 0.005 { share } else { (share * 100.0).round() / 100.0 }, "changed_pixels" => changed, "regions" => boxes,
            "height_before" => old.height(), "height_after" => new.height(), "notes" => notes, "picture" => written.then_some(png),
        });
    }
    if a.flag("json") {
        let v = obj! {"result" => "OK", "before" => before, "after" => after, "dry_run" => a.flag("dry-run"), "widths" => results};
        out::line(&pyjson::dumps(&v, pyjson::Opts::utf8()));
        return Ok(0);
    }
    for l in &lines {
        out::line(&if l.starts_with(' ') { l.clone() } else { format!("shot: {l}") });
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: [u8; 3] = [255; 3];
    const K: [u8; 3] = [0; 3];

    /// A white page with black lines of text at the given rows, 200 px wide.
    fn page(height: usize, text: &[usize]) -> Image {
        let row = |y: usize| (0..200).map(|x| if text.contains(&y) && (20..80).contains(&x) && x % 7 != y % 5 { K } else { W }).collect();
        Image { width: 200, rows: (0..height).map(row).collect() }
    }

    #[test]
    fn what_changed_is_found_and_what_moved_is_not() {
        let lines: Vec<usize> = (10..400).step_by(20).collect();
        let old = page(420, &lines);
        assert_eq!(regions(&align(&old, &old), 200), []);
        // one more block of 60 rows at 170: everything below only moved
        let moved: Vec<usize> = lines.iter().map(|y| if *y >= 170 { y + 60 } else { *y }).collect();
        for (a, b) in [(&old, &page(480, &moved)), (&page(480, &moved), &old)] {
            let got = align(a, b);
            assert!((151..=170).contains(&got.from), "{}", got.from);
            let changed: usize = got.rows.iter().map(|r| count(&r.2)).sum();
            assert_eq!(changed, 60 * 200, "only the new rows");
            assert_eq!(regions(&got, 200), [(0, got.from, 200, got.from + 60)]);
        }
        // two far spots are two regions, a shade is seen, noise of 2 is not
        let mut new = page(420, &lines);
        for (y, x, c) in [(30, 5, [250; 3]), (350, 190, K), (351, 191, K), (200, 100, [253; 3])] {
            if let Some(p) = new.rows.get_mut(y).and_then(|r| r.get_mut(x)) {
                *p = c;
            }
        }
        assert_eq!(regions(&align(&old, &new), 200), [(190, 350, 192, 352), (5, 30, 6, 31)]);
    }

    #[test]
    fn a_small_change_is_not_zero() {
        assert_eq!(said(0.0049, 60), "less than 0.01 % of the pixels changed (60 px)");
        assert_eq!(said(0.005, 70), "0.01 % of the pixels changed");
        assert_eq!(said(12.345, 9), "12.35 % of the pixels changed");
    }

    #[test]
    fn the_picture_shows_the_changed_part_only() {
        let (old, mut new) = (page(400, &[]), page(400, &[]));
        if let Some(p) = new.rows.get_mut(200).and_then(|r| r.get_mut(100)) {
            *p = K;
        }
        let lines = align(&old, &new);
        let img = picture(&old, &new, &lines, &regions(&lines, 200));
        assert_eq!((img.width, img.height()), (416, 2 * AROUND + 1));
        assert_eq!(img.rows.get(AROUND).and_then(|r| r.get(316)), Some(&K));
        assert_eq!(img.rows.get(AROUND).and_then(|r| r.get(100)), Some(&W));
        assert!(img.rows.iter().flatten().any(|p| *p == RED));
    }
}
