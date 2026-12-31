# Meeting minutes

For all minutes, whether the material is a transcript, files or the author's own notes. A company form or a project template wins over the frame in § 3.

## 1. Rules

1. **Read all material**: transcript, notes, slides, chat log.
2. **Write only what was said or recorded.** Never invent an owner or a deadline: write `not stated` (VI `chưa có thông tin`, JA `記載なし`). An owner or deadline that is implied but not said is marked as an inference.
3. **Group by agenda item**, not in the order people spoke. Keep every important topic, also one mentioned only briefly, and keep each side's opinion apart from the conclusion.
4. Keep names, dates, numbers, IDs and terms exactly. A project glossary, when the user has one, decides the terms in another language.
5. Language: the one the user asks for, else the main language of the material. Japanese minutes: である体 or 体言止め, and one way to write the attendees' titles.

## 2. Reading a transcript or rough notes

- **A decision needs words of agreement**, or the words of the person who decides: "let's go with B", "chốt phương án B", 「Bで進めます」. A proposal nobody answered is an open point. "Let me check", "để em xem lại" and 「検討します」 are never decisions.
- **The last statement wins.** A decision, number or date changed later in the meeting: write the final one and add `(changed from …)`. Two sources that disagree are a conflict, reported as in `SKILL.md` rule 4.
- **An action item needs a doer** who accepted it or was given it. "We should …" with no doer: owner `not stated`.
- **Speaker labels can be wrong.** Give a name to an opinion or an action only when the label and the content agree; otherwise write `speaker to confirm`.
- **Automatic transcripts mishear names, numbers and terms.** Keep the wording of the transcript and add a short "to confirm" note; do not guess a correction. A word heard in two forms: keep both in that note.
- **`[? TC05]` in a line** comes from `q write transcript-check`: the text there is doubtful. What rests on such a line goes under "to confirm", with its time.
- **Relative dates** ("next Friday", "thứ Sáu tới", 来週金曜): keep the words. Add the calendar date only when the date of the meeting is known, marked as an inference.

## 3. Frame

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tên họp; ngày, giờ bắt đầu và kết thúc; nơi; chủ trì; thư ký; có mặt; vắng mặt; tài liệu | 会議名・日時（開始〜終了）・場所・進行・記録者・出席者・欠席者・配布資料 | Title; date, start and end time; place; chair; recorder; present; absent; documents |
| 1 | Quyết định | 決定事項 | Decisions |
| 2 | Việc cần làm (việc, người làm, hạn) | 宿題事項（内容・担当・期限） | Action items (action, owner, deadline) |
| 3 | Nội dung theo từng mục | 議事内容（議題ごと） | Discussion by agenda item |
| 4 | Điểm còn mở | 未決事項 | Open points |
| 5 | Họp lần sau | 次回予定 | Next meeting |

- In part 0, a missing date or list of attendees is written as `not stated`; any other line without content is left out.
- A meeting between Japan and Vietnam: the times name the time zone when the material names it; otherwise the zone goes under "to confirm".
- Minutes longer than one screen: a summary of 3 to 7 lines (`Tóm tắt`, 要旨, `Summary`) before part 1.
- Risks raised in the meeting go under open points, marked as risks.
- Formal Vietnamese minutes (`biên bản`, form 1.9 of Nghị định 30/2020/NĐ-CP): the last line of the text is `Cuộc họp kết thúc vào … giờ …, ngày … tháng … năm …`; below it the recorder (`THƯ KÝ`) signs on the left and the chair (`CHỦ TỌA`) on the right.

## 4. Template (use the headings of the output language)

```markdown
# Meeting minutes: <title>
- Date and time: <date, start - end, time zone>
- Place: <place>
- Chair / recorder: <names>
- Present / absent: <names>
- Source: <file list>

## 1. Decisions
- ...

## 2. Action items
| # | Action | Owner | Deadline | Notes |
|---|--------|-------|----------|-------|

## 3. Discussion
### <agenda item>
- ...

## 4. Open points
- ...

## 5. Next meeting
<date, place, topics>
```

Leave out a part that has no content or that the user does not want. `q write report-lint --type minutes` of the `report` skill checks that decisions come before the discussion. Answer in the chat unless the user wants a file (`SKILL.md` rule 7).
