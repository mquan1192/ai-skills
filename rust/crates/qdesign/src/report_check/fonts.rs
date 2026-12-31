//! The fonts of a PDF: their names (INFO line) and the checks that Japanese text got a font with Japanese shapes (P09)
//! and that the text can be read by other programs (P11).
//!
//! Only a font known to be Chinese or Korean is reported. "Not one of the template's Japanese fonts" cannot be: Latin
//! fonts next to a Japanese one are normal, and the name of a font tells nothing when it is not in a list. The INFO
//! line shows every name, so a person can look.

use super::pdf::{
    Objects, after_key, at, catalog, cut, find, from, has_type, key_array, key_ref, ref_at, skip, stream, ws,
};
use std::collections::BTreeMap;

/// Fonts named in one message or INFO line.
const SHOWN: usize = 12;
/// Font names in lower case, letters and digits only: families with Chinese or Korean shapes of the shared kanji.
/// `NotoSansCJKjp`, `SourceHanSans` and `SourceHanSansJP` are Japanese and match none.
const NOT_JAPANESE: &[&str] = &[
    // Chinese
    "wenquanyi",
    "simsun",
    "nsimsun",
    "simhei",
    "simkai",
    "simfang",
    "simli",
    "simyou",
    "fangsong",
    "kaiti",
    "dengxian",
    "microsoftyahei",
    "msyahei",
    "microsoftjhenghei",
    "msjhenghei",
    "mingliu",
    "pmingliu",
    "dfkai",
    "pingfang",
    "stheiti",
    "stsong",
    "stkaiti",
    "stfangsong",
    "stxihei",
    "stzhongsong",
    "heitisc",
    "heititc",
    "songti",
    "hiraginosansgb",
    "hiraginosanscns",
    "arpl",
    "droidsansfallback",
    "harmonyossanssc",
    "harmonyossanstc",
    "misans",
    "alibabapuhui",
    "lxgwwenkai",
    "fandol",
    "fzlt",
    // Korean
    "malgun",
    "nanum",
    "applesdgothicneo",
    "applegothic",
    "applemyungjo",
    "batang",
    "gulim",
    "dotum",
    "gungsuh",
    "unbatang",
    "undotum",
    "baekmuk",
    "pretendard",
];
/// The pan-CJK families: `<family>[mono][cjk]<region>`.
const PAN_CJK: &[&str] = &["notosans", "notoserif", "sourcehansans", "sourcehanserif", "sourcehanmono"];
const REGIONS: &[&str] = &["sc", "tc", "hk", "kr", "cn", "tw", "hc"];

/// Which Japanese text a font draws, from its /ToUnicode map, and whether that map holds private-use codes.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub(super) struct Draws {
    kana: bool,
    han: bool,
    private: bool,
    /// No map: nothing is known.
    unknown: bool,
}

/// `{font name: what it draws}`; one font may stand in the file as several subsets.
pub(super) fn list(objs: &Objects) -> BTreeMap<String, Draws> {
    let mut out: BTreeMap<String, Draws> = BTreeMap::new();
    for (_, b) in objs.iter().filter(|(_, b)| has_type(b, b"/Font", true)) {
        if [&b"/CIDFontType0"[..], b"/CIDFontType2"].iter().any(|t| super::pdf::is_subtype(b, t)) {
            continue; // the descendant of a Type0 font, which stands for both
        }
        let below = descendant(b).map_or(&b""[..], |n| objs.body(n));
        // a Type3 font has no /BaseFont; browsers name it in its descriptor
        let desc = key_ref(b, b"/FontDescriptor").map_or(&b""[..], |n| objs.body(n));
        let name = [(below, &b"/BaseFont"[..]), (b, b"/BaseFont"), (desc, b"/FontName")];
        let name = name.into_iter().find_map(|(b, key)| font_name(b, key)).unwrap_or_else(|| "?".to_owned());
        let map = key_ref(b, b"/ToUnicode").map(|n| stream(objs.body(n))).unwrap_or_default();
        let (found, all) = (draws(&map), out.entry(name).or_default());
        *all = Draws {
            kana: all.kana | found.kana,
            han: all.han | found.han,
            private: all.private | found.private,
            unknown: all.unknown | found.unknown,
        };
    }
    out
}

/// The object of `/DescendantFonts [n g R]`.
fn descendant(b: &[u8]) -> Option<u64> {
    let list = key_array(b, b"/DescendantFonts")?;
    ref_at(list, skip(list, 0, ws)).map(|r| r.0)
}

/// A PDF name as text: `#20` decoded, the subset prefix (`ABCDEF+`) removed.
fn font_name(b: &[u8], key: &[u8]) -> Option<String> {
    let start = after_key(b, key).find(|i| at(b, *i) == Some(b'/'))? + 1;
    let raw = cut(b, start, skip(b, start, |c| !ws(c) && !b"/<>[](){}%".contains(&c)));
    let (mut name, mut i) = (Vec::new(), 0);
    while let Some(c) = at(raw, i) {
        let code = std::str::from_utf8(cut(raw, i + 1, i + 3)).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
        match code.filter(|_| c == b'#' && i + 2 < raw.len()) {
            Some(code) => name.push(code),
            None => name.push(c),
        }
        i += if c == b'#' && code.is_some() && i + 2 < raw.len() { 3 } else { 1 };
    }
    let name: String = String::from_utf8_lossy(&name).chars().filter(|c| !c.is_control()).collect();
    let plain = match name.split_once('+') {
        Some((p, rest)) if p.len() == 6 && p.bytes().all(|c| c.is_ascii_uppercase()) => rest,
        _ => &name,
    };
    (!plain.is_empty()).then(|| plain.to_owned())
}

fn names<'a>(list: impl Iterator<Item = &'a String>) -> String {
    let all: Vec<&str> = list.map(String::as_str).collect();
    let shown = all.iter().take(SHOWN).copied().collect::<Vec<_>>().join(", ");
    if all.len() > SHOWN { format!("{shown} and {} more", all.len() - SHOWN) } else { shown }
}

/// `2 font(s): A, B`
pub(super) fn summary(fonts: &BTreeMap<String, Draws>) -> String {
    let n = fonts.len();
    if n == 0 { "0 font(s)".to_owned() } else { format!("{n} font(s): {}", names(fonts.keys())) }
}

fn not_japanese(name: &str) -> bool {
    let plain: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    let region = |family: &&str| {
        plain.strip_prefix(*family).is_some_and(|r| {
            let r = r.strip_prefix("mono").unwrap_or(r);
            let r = r.strip_prefix("cjk").unwrap_or(r);
            REGIONS.iter().any(|x| r.starts_with(x))
        })
    };
    NOT_JAPANESE.iter().any(|f| plain.starts_with(f)) || PAN_CJK.iter().any(region)
}

/// P09 for a document in Japanese: the text was drawn with a Chinese or Korean font. Such a font next to a Japanese one
/// is fine as long as it draws no kana: it then holds a quoted foreign word.
pub(super) fn wrong_for_japanese(objs: &Objects, fonts: &BTreeMap<String, Draws>) -> Option<String> {
    if !is_japanese(catalog(objs)) {
        return None;
    }
    let kana = |bad: bool| fonts.iter().any(|(n, d)| not_japanese(n) == bad && d.kana);
    let foreign = fonts.iter().filter(|(n, d)| not_japanese(n) && (d.kana || d.han || d.unknown));
    let list = names(foreign.map(|(n, _)| n));
    if list.is_empty() || (!kana(true) && kana(false)) {
        return None;
    }
    Some(format!(
        "the document language is ja, but its Japanese text is drawn with {list}: a Chinese or Korean font, so some \
         kanji get foreign shapes (install a Japanese font such as Noto Sans CJK JP or IPAexGothic, put it in the \
         font stack, print again)"
    ))
}

/// P11: characters whose text is a private-use code (U+E000 to U+F8FF). Browsers write it for the alternate digits and
/// hyphens of some fonts, for example Inter with `tabular-nums`: some readers then copy "SC-001" as nonsense.
pub(super) fn private_codes(fonts: &BTreeMap<String, Draws>) -> Option<String> {
    let list = names(fonts.iter().filter(|(_, d)| d.private).map(|(n, _)| n));
    (!list.is_empty()).then(|| {
        format!(
            "{list}: some characters are stored as private-use codes, so part of the PDF readers cannot copy or search \
             them (digits, hyphens: take font-variant-numeric out of the CSS, set font-variant-ligatures: \
             no-contextual, or put another font first; an icon font: give the icon a word next to it)"
        )
    })
}

/// `/Lang (ja)`, `(ja-JP)` or the same as a UTF-16 or hex string.
fn is_japanese(catalog: &[u8]) -> bool {
    let tag = after_key(catalog, b"/Lang").find_map(|i| match at(catalog, i)? {
        b'(' => {
            let end = find(catalog, b")", i)?;
            // \376\377 of a UTF-16 string and its zero bytes are no part of the tag
            let s = String::from_utf8_lossy(cut(catalog, i + 1, end)).replace("\\376\\377", "").replace("\\000", "");
            Some(s)
        }
        b'<' if at(catalog, i + 1) != Some(b'<') => {
            let end = find(catalog, b">", i)?;
            Some(String::from_utf16_lossy(&units(cut(catalog, i + 1, end), 2)))
        }
        _ => None,
    });
    let tag: String = tag.unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    tag.to_ascii_lowercase().split('-').next() == Some("ja")
}

/// Hex digits as numbers of `digits` digits each.
fn units(hex: &[u8], digits: usize) -> Vec<u16> {
    let hex: Vec<u8> = hex.iter().copied().filter(u8::is_ascii_hexdigit).collect();
    let parts = hex.chunks(digits).filter_map(|c| std::str::from_utf8(c).ok());
    parts.filter_map(|s| u16::from_str_radix(s, 16).ok()).collect()
}

/// What the characters of a ToUnicode CMap are: `beginbfchar <code> <text>`, `beginbfrange <a> <b> <text>` or `[<text>…]`.
fn draws(cmap: &[u8]) -> Draws {
    let mut out = Draws::default();
    let mut add = |first: &[u16], more: u32| {
        for c in String::from_utf16_lossy(first).chars() {
            for code in u32::from(c)..=u32::from(c).saturating_add(more) {
                out.kana |= is_kana(code);
                out.han |= is_han(code);
                out.private |= matches!(code, 0xe000..=0xf8ff);
            }
        }
    };
    let mut seen = false;
    let mut i = 0;
    while let Some(p) = find(cmap, b"beginbf", i) {
        let range = from(cmap, p).starts_with(b"beginbfrange");
        let end = find(cmap, b"endbf", p).unwrap_or(cmap.len());
        i = end;
        let (mut k, mut codes, mut list) = (p, Vec::new(), false);
        while let Some(c) = at(cmap, k).filter(|_| k < end) {
            k += 1;
            match c {
                b'[' => list = true,
                b']' => (list, codes) = (false, Vec::new()),
                b'<' => {
                    let close = skip(cmap, k, |c| c != b'>');
                    let text = units(cut(cmap, k, close), 4);
                    k = close + 1;
                    if codes.len() < if range { 2 } else { 1 } {
                        codes.push(text);
                        continue;
                    }
                    seen = true;
                    let bounds = (codes.first().and_then(|c| c.last()), codes.get(1).and_then(|c| c.last()));
                    let more = match bounds {
                        (Some(a), Some(b)) if range && !list => u32::from(b.saturating_sub(*a)),
                        _ => 0,
                    };
                    add(&text, more);
                    if !list {
                        codes.clear();
                    }
                }
                _ => {}
            }
        }
    }
    out.unknown = !seen;
    out
}

/// Letters only: the middle dot and the long vowel mark also stand in fonts and texts of other languages.
fn is_kana(c: u32) -> bool {
    matches!(c, 0x3041..=0x3096 | 0x30a1..=0x30fa | 0x31f0..=0x31ff | 0xff66..=0xff9d)
}

fn is_han(c: u32) -> bool {
    matches!(c, 0x2e80..=0x2fdf | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x3ffff)
}

#[cfg(test)]
mod tests {
    use super::super::pdf::check;
    use super::*;

    /// A one-page PDF: `lang` as written after /Lang, then `(name, /ToUnicode text)` per font.
    fn pdf(lang: &str, fonts: &[(&str, &str)]) -> Vec<u8> {
        let mut s = format!(
            "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R/Lang {lang}/StructTreeRoot 9 0 R>>endobj 2 0 obj<</Type/Pages\
             /Kids[3 0 R]>>endobj 3 0 obj<</Type/Page/MediaBox[0 0 9 9]>>endobj 4 0 obj<</Title(t)>>endobj "
        );
        for (i, (name, cmap)) in fonts.iter().enumerate() {
            let n = 10 + i * 5;
            let (desc, file, map, below) = (n + 1, n + 2, n + 3, n + 4);
            s += &format!(
                "{n} 0 obj<</Type /Font/Subtype/Type0/BaseFont/{name}/DescendantFonts [{below} 0 R]/ToUnicode {map} 0 R>>\
                 endobj {desc} 0 obj<</FontName/{name}/FontFile2 {file} 0 R>>endobj {below} 0 obj<</Type /Font/Subtype\
                 /CIDFontType2/BaseFont/{name}/FontDescriptor {desc} 0 R>>endobj {map} 0 obj<<>>stream\n{cmap}\nendstream \
                 endobj "
            );
        }
        s.into_bytes()
    }

    fn run(lang: &str, fonts: &[(&str, &str)]) -> (Vec<&'static str>, String) {
        let (found, info) = check(&pdf(lang, fonts), 0, 200.0);
        (found.into_iter().map(|f| f.1).collect(), info.unwrap_or_default())
    }

    const KANA: &str = "1 beginbfchar\n<01> <3057>\nendbfchar";
    const HAN: &str = "1 beginbfrange\n<0001> <0005> <4E00>\nendbfrange";
    const LATIN: &str = "1 beginbfrange\n<0001> <0005> <0041>\nendbfrange";

    #[test]
    fn font_names_in_the_info_line() {
        let (rules, info) =
            run("(vi)", &[("AAAAAA+Segoe#20UI-Bold", LATIN), ("BAAAAA+Arial", LATIN), ("Arial", LATIN)]);
        assert_eq!((rules.len(), info.as_str()), (0, "1 page(s), 2 font(s): Arial, Segoe UI-Bold"));
        let many: Vec<String> = (10..25).map(|i| format!("F{i}")).collect();
        let many: Vec<(&str, &str)> = many.iter().map(|n| (n.as_str(), LATIN)).collect();
        assert!(
            run("(vi)", &many)
                .1
                .ends_with("15 font(s): F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21 and 3 more")
        );
        assert_eq!(font_name(b"/BaseFont /A#4gB#", b"/BaseFont").as_deref(), Some("A#4gB#"));
    }

    #[test]
    fn a_chinese_font_in_a_japanese_document() {
        let wen = ("AAAAAA+WenQuanYiZenHei", KANA);
        for lang in ["(ja)", "(ja-JP)", "<6A61>", "<FEFF006A0061>", r"(\376\377\000j\000a)"] {
            assert_eq!(run(lang, &[wen, ("BAAAAA+Arial", LATIN)]).0, ["P09"], "{lang}");
        }
        assert_eq!(run("(vi)", &[wen]).0, [""; 0]);
        // kanji only, and no kana in a right font: still the text of the document
        assert_eq!(run("(ja)", &[("SimSun", HAN), ("Arial", LATIN)]).0, ["P09"]);
        assert_eq!(run("(ja)", &[("SimSun", "")]).0, ["P09"]);
        let right = ("CAAAAA+NotoSansCJKjp-Regular", KANA);
        // a quoted Chinese name, or Latin letters from a Chinese font
        assert_eq!(run("(ja)", &[right, ("SimSun", HAN)]).0, [""; 0]);
        assert_eq!(run("(ja)", &[("SimSun", LATIN), ("Arial", LATIN)]).0, [""; 0]);
    }

    #[test]
    fn characters_stored_as_private_use_codes() {
        // Inter: "0" as U+E071 in a list, a hyphen as U+E088 in a range
        let tabular = ("AAAAAA+Inter-Regular", "1 beginbfchar\n<01> <E071>\nendbfchar");
        let range = ("BAAAAA+Inter-Bold", "1 beginbfrange\n<0001> <0003> <E086>\nendbfrange");
        for font in [tabular, range] {
            for lang in ["(vi)", "(ja)", "(en)"] {
                assert_eq!(run(lang, &[font, ("Arial", LATIN)]).0, ["P11"], "{font:?}");
            }
        }
        let list = |fonts: &[(&str, &str)]| {
            let found = check(&pdf("(vi)", fonts), 0, 200.0).0;
            found.into_iter().map(|f| (f.0, f.2)).collect::<Vec<_>>()
        };
        let found = list(&[tabular, ("Arial", LATIN)]);
        assert!(!found[0].0 && found[0].1.starts_with("Inter-Regular: some characters"), "{found:?}");
        // the characters next to the area, and a font without a map
        let near = "2 beginbfchar\n<01> <F900>\n<02> <D7FF>\nendbfchar";
        assert_eq!(list(&[("Arial", LATIN), ("NotoSansCJKjp-Regular", near), ("Symbol2", "")]), []);
    }

    #[test]
    fn which_names_are_japanese() {
        for n in [
            "NotoSansCJKsc-Regular",
            "NotoSansSC-Thin",
            "NotoSerifCJKtc-Bold",
            "NotoSansMonoCJKkr-Regular",
            "NotoSerifKR-Light",
            "SourceHanSansSC-VF",
            "SourceHanSerifCN-Regular",
            "MicrosoftYaHeiUI-Bold",
            ".PingFangHK-Regular",
            "Malgun Gothic",
            "HiraginoSansGB-W3",
            "ARPLUMingCN",
        ] {
            assert!(not_japanese(n), "{n}");
        }
        for n in [
            "NotoSansCJKjp-Regular",
            "NotoSansJP-Regular",
            "NotoSans-Regular",
            "NotoSansMono-Regular",
            "SourceHanSans-Bold",
            "SourceHanSansJP-Bold",
            "SourceHanSerif-Regular",
            "YuGothicUI-Regular",
            "Meiryo",
            "HiraginoSans-W3",
            "IPAexGothic",
            "MS-Gothic",
            "BIZUDPGothic",
            "NotoSansSymbols2-Regular",
            "NotoSansThaana",
            "NotoSansKhmer",
            "Simplex",
            "?",
        ] {
            assert!(!not_japanese(n), "{n}");
        }
    }

    #[test]
    fn unicode_maps() {
        let d = |kana, han, unknown| Draws { kana, han, unknown, private: false };
        assert_eq!(draws(KANA.as_bytes()), d(true, false, false));
        assert_eq!(
            draws(b"2 beginbfrange <00> <01> [<0041> <65E5>] <05> <06> <3040> endbfrange"),
            d(true, true, false)
        );
        assert_eq!(
            draws(b"beginbfchar <01> <D840DC0B> endbfchar beginbfchar <02> <30FB> endbfchar"),
            d(false, true, false)
        );
        assert_eq!(draws(b"begincmap endcmap"), d(false, false, true));
        assert_eq!(draws(b"beginbfrange <00> <ffff"), d(false, false, true));
    }
}
