//! P10: pixels per printed inch of the raster images of a PDF, measured where each one is drawn.
//!
//! Images inside tiling patterns and Type3 glyphs (small repeated backgrounds, colour emoji) are not looked at.

use super::pdf::{
    IDENTITY, Matrix, Objects, Tok, after_key, cut, form_matrix, from, is_subtype, key_ref, mul, next_token, number,
    page_content, page_order, skip, stream, xobjects,
};
use std::collections::{HashMap, HashSet};

const MM_PER_INCH: f64 = 25.4;
/// Points. An image whose longer side is below half an inch is an icon.
const ICON: f64 = 36.0;
/// Pixels. A thinner image is a line, a colour patch or a gradient strip that the page stretches on purpose.
const STRIP: f64 = 8.0;
/// Browsers round boxes to whole CSS pixels: 1260 px across 160 mm may come out at 199.9 ppi.
const SLACK: f64 = 0.99;

#[derive(Clone, Copy)]
struct Draw {
    page: usize,
    /// Pixels.
    size: (f64, f64),
    /// Points.
    printed: (f64, f64),
}

impl Draw {
    /// The lower one of the two axes.
    fn ppi(&self) -> f64 {
        let one = |px: f64, pt: f64| if pt > 0.0 { px * 72.0 / pt } else { f64::INFINITY };
        one(self.size.0, self.printed.0).min(one(self.size.1, self.printed.1))
    }
}

fn int(b: &[u8], key: &[u8]) -> Option<f64> {
    let value = |i: usize| number(cut(b, i, skip(b, i, |c| c.is_ascii_digit())));
    after_key(b, key).find_map(value).and_then(|n| u32::try_from(n).ok()).map(f64::from)
}

/// The pixel size of an image; `None` for a stencil (/ImageMask).
fn pixels(obj: &[u8]) -> Option<(f64, f64)> {
    if after_key(obj, b"/ImageMask").any(|i| from(obj, i).starts_with(b"true")) {
        return None;
    }
    Some((int(obj, b"/Width")?, int(obj, b"/Height")?))
}

/// The body that holds the /Resources of a page: the page itself or a node above it.
fn resources(objs: &Objects, mut n: u64) -> &[u8] {
    let mut seen = HashSet::new();
    loop {
        let body = objs.body(n);
        if after_key(body, b"/Resources").next().is_some() {
            return body;
        }
        match key_ref(body, b"/Parent").filter(|p| seen.insert(*p)) {
            Some(parent) => n = parent,
            None => return body,
        }
    }
}

/// `(object number, pixels, printed points)` of every image that `content` draws, forms followed 4 deep.
fn draws(
    objs: &Objects,
    owner: &[u8],
    content: &[u8],
    base: Matrix,
    depth: usize,
    out: &mut Vec<(u64, Draw)>,
    page: usize,
) {
    let table: HashMap<&[u8], u64> = xobjects(objs, owner).into_iter().collect();
    if table.is_empty() {
        return;
    }
    let (mut ctm, mut stack, mut nums, mut name) = (base, Vec::new(), Vec::new(), &b""[..]);
    let mut i = 0;
    while let Some((tok, end)) = next_token(content, i) {
        i = end;
        match tok {
            Tok::Num(n) => nums.push(n),
            Tok::Name(n) => name = n,
            Tok::Other => {}
            Tok::Op(op) => {
                match op {
                    b"q" => stack.push(ctm),
                    b"Q" => ctm = stack.pop().unwrap_or(ctm),
                    b"cm" => ctm = nums.last_chunk::<6>().map_or(ctm, |m| mul(m, &ctm)),
                    b"Do" => {
                        let Some((n, obj)) = table.get(name).map(|n| (*n, objs.body(*n))) else { continue };
                        if is_subtype(obj, b"/Image") {
                            let [a, b, c, d, ..] = ctm;
                            let printed = (a.hypot(b), c.hypot(d));
                            out.extend(pixels(obj).map(|size| (n, Draw { page, size, printed })));
                        } else if is_subtype(obj, b"/Form") && depth < 4 {
                            let inner = mul(&form_matrix(obj), &ctm);
                            draws(objs, obj, &stream(obj), inner, depth + 1, out, page);
                        }
                    }
                    _ => {}
                }
                nums.clear();
            }
        }
    }
}

/// One message per page with an image below `min` pixels per printed inch. An image drawn on several pages (a logo)
/// counts once, where it is printed largest.
pub(super) fn low_resolution(objs: &Objects, min: f64) -> Vec<String> {
    let mut all = Vec::new();
    for (i, n) in page_order(objs).into_iter().enumerate() {
        let content = page_content(objs, objs.body(n));
        draws(objs, resources(objs, n), &content, IDENTITY, 0, &mut all, i + 1);
    }
    let mut worst: Vec<(u64, Draw)> = Vec::new();
    let mut index: HashMap<u64, usize> = HashMap::new();
    for (n, d) in all {
        let photo = d.size.0.min(d.size.1) > STRIP && d.printed.0.max(d.printed.1) >= ICON;
        if !photo || d.ppi() >= min * SLACK {
            continue;
        }
        match index.get(&n).and_then(|i| worst.get_mut(*i)) {
            Some(slot) if slot.1.ppi() <= d.ppi() => {}
            Some(slot) => slot.1 = d,
            None => {
                index.insert(n, worst.len());
                worst.push((n, d));
            }
        }
    }
    let mut pages: Vec<(usize, usize, Draw)> = Vec::new();
    worst.sort_by_key(|(_, d)| d.page);
    for (_, d) in worst {
        match pages.last_mut().filter(|p| p.0 == d.page) {
            Some((_, count, low)) => {
                *count += 1;
                if d.ppi() < low.ppi() {
                    *low = d;
                }
            }
            None => pages.push((d.page, 1, d)),
        }
    }
    pages.into_iter().map(|(page, count, d)| message(page, count, &d, min)).collect()
}

fn message(page: usize, count: usize, d: &Draw, min: f64) -> String {
    let mm = |pt: f64| pt / 72.0 * MM_PER_INCH;
    let ((w, h), (pw, ph)) = (d.size, d.printed);
    format!(
        "page {page}: {count} image(s) printed below {min:.0} pixels per inch, lowest {w} x {h} px across {:.0} x {:.0} \
         mm = {:.0} ppi (use an original at least {:.0} px wide, or print it smaller; enlarging the file does not help)",
        mm(pw),
        mm(ph),
        d.ppi(),
        pw / 72.0 * min
    )
}

#[cfg(test)]
mod tests {
    use super::super::pdf::check;

    /// 160 mm in points.
    const W: f64 = 453.54;

    /// A page with content `draw`; `/I` is an image of `w` x `h` px, `/F` a form that draws it at double size.
    fn run(w: u32, h: u32, extra: &str, draw: &str) -> Vec<String> {
        let form = "2 0 0 2 0 0 cm /I Do";
        let s = format!(
            "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R/Lang(vi)/StructTreeRoot 9 0 R>>endobj 2 0 obj<</Type/Pages\
             /Kids[3 0 R 8 0 R]/MediaBox[0 0 595 842]/Resources<</XObject<</I 5 0 R/F 6 0 R>>>>>>endobj \
             3 0 obj<</Type/Page/Parent 2 0 R/Contents 4 0 R>>endobj 4 0 obj<<>>stream\n{draw}\nendstream endobj \
             5 0 obj<</Type/XObject/Subtype/Image/Width {w}/Height {h}{extra}>>stream\nx\nendstream endobj \
             6 0 obj<</Type/XObject/Subtype/Form/Matrix [.5 0 0 .5 0 0]/Resources<</XObject<</I 5 0 R>>>>>>stream\n{form}\n\
             endstream endobj 7 0 obj<</Title(t)>>endobj 8 0 obj<</Type/Page/Parent 2 0 R/Contents 4 0 R>>endobj"
        );
        let (found, _) = check(s.as_bytes(), 0, 200.0);
        assert!(found.iter().all(|f| !f.0 && f.1 == "P10"), "{found:?}");
        found.into_iter().map(|f| f.2).collect()
    }

    #[test]
    fn a_soft_image_is_reported_once() {
        let half = W / 2.0;
        let direct = format!("q .24 0 0 -.24 0 842 cm q {} 0 0 {} 9 9 cm /I Do Q Q", W / 0.24, -half / 0.24);
        let turned = format!("q 0 {W} {half} 0 9 9 cm /I Do Q");
        let form = format!("q {W} 0 0 {half} 9 9 cm /F Do Q");
        for draw in [direct, turned, form] {
            let got = run(800, 400, "", &draw);
            assert_eq!(got.len(), 1, "{draw}");
            let want = "page 1: 1 image(s) printed below 200 pixels per inch, lowest 800 x 400 px across 160 x 80 mm = 127 ppi \
                        (use an original at least 1260 px wide";
            assert!(got.iter().all(|m| m.starts_with(want)), "{got:?}");
            assert_eq!(run(1260, 630, "", &draw), [""; 0]);
        }
    }

    #[test]
    fn icons_strips_and_stencils_are_left_alone() {
        let wide = format!("{W} 0 0 99 0 0 cm /I Do");
        assert_eq!(run(32, 32, "", "30 0 0 30 0 0 cm /I Do"), [""; 0]);
        assert_eq!(run(1, 1, "", &wide), [""; 0]);
        assert_eq!(run(8, 300, "", &wide), [""; 0]);
        assert_eq!(run(80, 40, "/ImageMask true", &wide), [""; 0]);
        assert_eq!(run(80, 40, "", &wide).len(), 1);
        assert_eq!(run(80, 40, "", "Q Q 1 cm /Nothing Do /I"), [""; 0]);
    }
}
