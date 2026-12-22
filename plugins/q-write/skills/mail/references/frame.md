# Mail and chat frames

The order of parts for each kind of message. Labels are given in VI / JA / EN; write only the output language. The language files (`vi.md`, `ja.md`, `en.md`) give the wording of each part.

## 1. Mail: the parts in order

| # | Part | What it holds |
|---:|---|---|
| 1 | Subject | topic + what is asked, in the reader's words; a tag only when the organisation uses tags (`[Request]`, 【ご確認】, `[Cần xác nhận]`) |
| 2 | Addressee | the name and the form the relation needs |
| 3 | Greeting | one short line, or none when the language and relation allow it |
| 4 | Purpose and ask | why the mail is sent and what the reader must do, by when |
| 5 | Facts | status, numbers, reasons; a list when there are three items or more |
| 6 | Details or options | only what the reader needs to decide; the rest in an attachment or a link |
| 7 | Closing | the ask once more when the mail is long; thanks; nothing ceremonial the channel does not need |
| 8 | Signature | name, team, contact as the organisation writes it |

## 2. Kinds of mail

| Kind | Opens with | Must contain |
|---|---|---|
| Request | the ask | who does what, by when, why it matters to the reader |
| Report / status | the result | numbers with their source and comparison point, next step |
| Notice | what changes and when | who is affected, what they must do, contact |
| Apology | what happened, briefly | the effect on the reader, what was done, what will be done; no excuse first |
| Decline | thanks for the request, then the decision | the reason in one sentence, an alternative if there is one |
| Follow-up | the earlier message (date, subject) | what is still open, the new deadline if the user gives one |

## 3. Rules for every mail

- The subject and the first two lines must be enough for a reader who reads nothing else.
- One date format per message, never `12/2` alone: write the month in words or the year in full.
- A number that changed says what it is compared with ("+12% so với tháng 11", 「前月比 +12%」, "+12% vs November").
- A meeting time or deadline that people in Japan and Vietnam both read names the time zone: `14:00 JST (12:00 in Vietnam)`; Japan is UTC+9, Vietnam UTC+7. Convert only when the notes name the zone; otherwise list the zone as a point to confirm.
- No exclamation marks, no hype words, no emoji in a work mail unless the thread already uses them.
- "Attached" / 「添付」 / "đính kèm" only when the file is attached; name the file.

## 4. Reply

1. List every question and ask in the received mail before writing. Each one gets an answer, a date (only one the user gives) or "to confirm".
2. Answer in the order the sender asked.
3. Quote only the line you answer, when the thread is long.
4. Keep the sender's form of address and register; do not raise or lower it.
5. A point you cannot answer yet: say what is being checked and when an answer will come only if the user gives that date.
6. Recipients stay as the user names them. Warn the user when the text holds internal information and people outside the company are in the thread.

## 5. Chat

- Short sentences; one topic per message; the conclusion or the ask in the first line.
- A greeting only where the team uses one (JA chat often opens with the name and お疲れ様です).
- Findings or several points: a short heading per group and a list under it.
- An inference in its own sentence, marked as an inference; a question mark in the notes stays a question or becomes "possible", never a fact.
- After an analysis that is not finished, one sentence says it is the current view, not a confirmed cause.
- Longer than about 15 lines: a mail or a file fits better; ask the user.

## 6. Check of a draft

Change nothing; list: part, passage, problem, proposed fix. Order: missing ask or deadline, facts the notes lack, register and address, dates and numbers, length. Then the result lines of `q write mail-lint`. When the user also asks to fix the draft, the corrected message follows the list.

## 7. Register by relation

A starting point; what the other side writes in the thread wins (Rule 4 of `SKILL.md`).

| Relation | JA | VI | EN |
|---|---|---|---|
| Another company, first contact or formal | 様; 弊社 / 貴社; 〜いただけますでしょうか | Kính gửi; chúng tôi / Quý công ty | Dear Ms / Mr + family name; "Could you please …" |
| Another company, regular contact | 様, or さん when they use it; お世話になっております; 〜をお願いいたします | Chào anh/chị; em or tôi | Hi + first name; "Could you …" |
| Own company, a superior | title (〇〇部長) or さん, as the company does; お疲れ様です; 〜をお願いいたします | Chào anh/chị; em | Hi + first name; "Could you …" |
| Own team | さん; short です・ます | anh / chị / em or the name | first name or none; direct and plain |

Sources of the ideas: see `NOTICES.md` of this skill.
