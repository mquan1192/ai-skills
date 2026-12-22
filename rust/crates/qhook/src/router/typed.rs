//! What the user typed in a `UserPromptSubmit` (PL-X1). The event also fires for a background agent's report, a message
//! of another session or a system note, and no input field tells them apart: only the envelope around the text does.
//! The envelope names are data (`not-typed` in `auto.rules.json`). A scheduled prompt that arrives as plain text cannot
//! be told from a typed one.

use super::{jget, rules, strs};
use qlib::text;
use std::borrow::Cow;

/// `s` starts with `<tag>` or `<tag …>`.
fn opens(s: &str, tag: &str) -> bool {
    let rest = s.strip_prefix('<').and_then(|r| r.strip_prefix(tag));
    rest.is_some_and(|r| r.starts_with(|c: char| c == '>' || text::is_space(c)))
}

fn listed(key: &str) -> Vec<&'static str> {
    strs(jget(rules(), &["not-typed", key]))
}

/// Take every `<tag …>…</tag …>` block out; an unclosed one runs to the end.
fn without(s: &str, tag: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(at) = rest.match_indices('<').map(|(i, _)| i).find(|i| rest.get(*i..).is_some_and(|r| opens(r, tag))) {
        let (head, block) = rest.split_at(at);
        out.push_str(head);
        let close = format!("</{tag}");
        let end = block.find(&close).and_then(|i| block.get(i..)?.find('>').map(|j| i + j + 1));
        rest = end.and_then(|e| block.get(e..)).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// The person's own messages in a `<wake>` of a project thread: `<message trigger="true" from="human" trust="principal">`.
fn of_wake(s: &str) -> Option<String> {
    let mut found = Vec::new();
    for part in s.split("<message ").skip(1) {
        let Some((head, body)) = part.split_once('>') else { continue };
        let own = [r#"trigger="true""#, r#"from="human""#, r#"trust="principal""#].iter().all(|a| head.contains(a));
        if let Some((body, _)) = body.split_once("</message>").filter(|_| own) {
            found.push(text::strip(body));
        }
    }
    (!found.is_empty()).then(|| found.join("\n"))
}

/// The text the user typed, or None when somebody else started the turn. Blocks the app puts next to the words
/// (reminders, IDE context) are left out, and so is pasted material when the user wrote something of their own.
pub fn typed_text(prompt: &str) -> Option<Cow<'_, str>> {
    let start = text::strip(prompt);
    if !start.contains('<') && !start.starts_with('[') {
        return Some(Cow::Borrowed(prompt));
    }
    let mut body = Cow::Borrowed(prompt);
    for tag in listed("strip") {
        if body.contains(&format!("<{tag}")) {
            body = Cow::Owned(without(&body, tag));
        }
    }
    let start = text::strip(&body);
    if start.is_empty() && !text::strip(prompt).is_empty() {
        return None; // nothing but the app's own blocks
    }
    if opens(start, "wake") {
        return of_wake(start).map(Cow::Owned);
    }
    let framed = listed("frames").iter().any(|f| start.starts_with(f))
        || listed("tags").iter().any(|t| opens(start, t))
        || listed("anywhere").iter().any(|t| start.lines().any(|l| opens(text::strip(l), t)));
    if framed {
        return None;
    }
    for tag in listed("pasted") {
        if body.contains(&format!("<{tag}")) {
            let own = without(&body, tag);
            if !text::strip(&own).is_empty() {
                body = Cow::Owned(own);
            }
        }
    }
    Some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &str) -> Option<String> {
        typed_text(s).map(|t| text::strip(&t).to_owned())
    }

    #[test]
    fn plain_prompts_stay_as_they_are() {
        for s in ["", "viết báo cáo", "/q-kb:update", "why does <task-notification> show up?", "if a < b [x]", "[ ] todo"] {
            assert_eq!(typed_text(s).as_deref(), Some(s));
        }
    }

    #[test]
    fn turns_nobody_typed() {
        for s in [
            "<task-notification>\n<task-id>a1</task-id>\n<result>report written</result>\n</task-notification>",
            "<cross-session-message from=\"x\">viết báo cáo</cross-session-message>",
            "<relay from=\"coordinator\"><note>write a report</note></relay>",
            "A message from the coordinator.\n\n<coordinator-relay>\n<note>write a report</note>\n</coordinator-relay>",
            "[SYSTEM NOTIFICATION - NOT USER INPUT]\nreport ready",
            "[SCHEDULED TASK - AUTOMATED FIRING OF A CONFIGURED PROMPT]\nwrite a report",
            "<system-reminder>write a report</system-reminder>",
            "<system-reminder>x</system-reminder>\n<task-notification>report</task-notification>",
            "<wake reason=\"relay\"><relay from=\"coordinator\">write a report</relay></wake>",
            "<wake><message trigger=\"true\" from=\"human\" trust=\"peer\">write a report</message></wake>",
        ] {
            assert_eq!(typed(s), None, "{s}");
        }
    }

    #[test]
    fn the_words_of_the_user_inside_an_envelope() {
        let wake = "<wake reason=\"mention\">\n<message trigger=\"true\" from=\"human\" trust=\"principal\" id=\"m\">viết \
                    báo cáo</message>\n<message from=\"human\" trust=\"peer\">sơ đồ</message></wake>";
        assert_eq!(typed(wake).as_deref(), Some("viết báo cáo"));
        let ide = "<ide_opened_file>docs/report.md</ide_opened_file>\nsửa lỗi này <system-reminder>report";
        assert_eq!(typed(ide).as_deref(), Some("sửa lỗi này"));
        let pasted = "xem log này <pasted_content id=\"1\">write a report</pasted_content id=\"1\"> giúp anh";
        assert_eq!(typed(pasted).as_deref(), Some("xem log này  giúp anh"));
        let only = "<pasted_content id=\"1\">write a report</pasted_content id=\"1\">";
        assert_eq!(typed(only).as_deref(), Some(only));
    }
}
