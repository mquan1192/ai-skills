[Tiếng Việt](README.md) · English

# mail: work mails and chat messages

Plugin `q-write` · since version 3.0.1 · invoked by the model or typed by the user · works the same in `solo` and
`team`

## 1. What the skill does, when to use it

`mail` writes, answers or checks work mails and chat messages in Vietnamese, Japanese and English: a clear subject, the
purpose and the ask first, the address and keigo the relation needs, nothing the notes lack. The skill sends nothing.

**Use it** for a request, report, notice, apology, decline or follow-up mail, a reply to a thread, or a chat message.
Examples (from `evals/mail.triggers.json`):

- "Viết mail nhờ anh Nam duyệt báo cáo kiểm thử trước thứ Sáu, giọng lịch sự nhưng ngắn."
- "Draft a reply to this customer email declining the extra feature for this release, and offer the next one."
- "取引先へ納期延長をお願いするメールを書いてください。"

| Install | Command |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:mail write \| reply \| chat \| check [notes or file] --lang vi\|ja\|en` |

## 2. How it works

1. Fix the reader, the relation, the purpose, the channel (mail or chat), the ask and the deadline.
2. List what must survive: names, dates, numbers, file names, decisions, open points.
3. Write by the frame (`frame.md`) and the language file (`vi.md`, `ja.md`, `en.md`): purpose and ask first.
4. Run `q write mail-lint`, then hand over the message ready to paste with the points to confirm.

Kind `check` lists problems and fixes without rewriting; when you also ask to fix the draft, the corrected message follows
the list. The register for each relation is in `frame.md` § 7; Japanese keigo follows 「敬語の指針」 (2007).

## 3. Machine checks

`q write mail-lint` (local, writes nothing) checks 12 rules M01–M12: no subject,
placeholder left (FAIL); long subject, no greeting or closing, an attachment mentioned, exclamation marks, a change
without a comparison point, です・ます mixed with である, ceremonial Japanese chat, long chat, a date that reads two ways
(CHECK). With `--lang ja` also `JAK001`: common keigo mistakes such as 二重敬語 (CHECK).

## 4. Tests

- `python -I -B tests/test_mail.py`: frontmatter, reference files, rules.
- `cargo test --locked -p qwrite --test mail_lint` (in `rust/`): each rule of the command.
