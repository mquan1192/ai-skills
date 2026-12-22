//! Port of plugins/q-review/skills/doc/scripts/check_report.py @b4d63e5d4071 (RS-12).
//! The table check lives in `design_report`.

use crate::design_report::{run, Flavour};
use qlib::err::QErr;
use qlib::{args, re_static};

re_static!(DOC_ID, r"^DR-(\d+)$", 0);

const VIEWPOINTS: &[&str] = &[
    "purpose and reader", "structure and logic", "facts and numbers", "completeness", "language and style",
    "form and format", "slides", "data and confidentiality",
];

const DOC: Flavour = Flavour {
    prog: "q review doc-check-report",
    rule: "DC",
    id: "DR",
    id_re: &DOC_ID,
    viewpoints: VIEWPOINTS,
    where_words: "line, slide, page, paragraph or section number",
    wording: "language or style finding",
    sections: 4,
    section_names: "summary, findings, questions, not reviewed",
    old_heading: false,
};

const OPTS: &[args::Opt] = &[args::Opt::value("expected")];
const POS: &[args::Pos] = &[args::Pos::one("report")];

/// `q review doc-check-report …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    run(&DOC, &args::Spec::new(DOC.prog, OPTS, POS), argv)
}

#[cfg(test)]
mod tests {
    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&[&super::DOC_ID]).is_empty());
    }
}
