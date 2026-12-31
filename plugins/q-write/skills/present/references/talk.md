# A talk without slides

For an oral report, a briefing, the words that go with a handed-out report, and the opening or closing of a talk. The listener has only the voice: no headline to read, no way back to a number that went past. The spoken language itself follows `speaker-notes.md` § 2.

## 1. Time decides the size

| Slot | VI (words) | EN (words) | JA (characters) | Holds |
|---|---|---|---|---|
| 20 s | 50 | 40 | 100 | one message, one action |
| 1 min | 150 | 130 | 300 | the ask or the state, two or three facts, the next step |
| 3 min | 400 | 330 | 800 | the shape of § 2 with two reasons |
| 5 min | 650 | 550 | 1,300 | the shape of § 2 with three reasons |

From three minutes on, these sizes leave about 15% for pauses. Numbers are slow to say: "4.820" takes seven syllables. Measure with `q write length-check` (SKILL.md) and tell the user the measured time. Never write "about 5 minutes" over a script that takes three: say that it takes three, and what the rest is for (questions, a decision).

## 2. Shape

The first sentence of every talk names its subject in the words the listeners use for it: they have no title to read.

**Oral report, 2 minutes or more**
1. What you want from the listener, with amount and date, or the state in one sentence when there is nothing to ask. Join the reason to it at once: "Lý do là …".
2. Two or three reasons, each one fact and what it means. The reason that weighs most comes first.
3. What speaks against it or is not known yet, said by you before someone asks.
4. The ask again, as a question the listener can answer now.

**One minute, standing**: subject and state against the plan in one sentence; what is done, in one clause; what is late, called late, with its reason and the date or estimate the sources give; what comes next, with its date; last the request, put to the person who decides as a request, not as a statement about who decides.

**Opening (20 to 40 s)**: something these listeners know from their own work, taken from the sources, then what will change for them or what they will be able to do. Its last sentence leads into the talk. No table of contents, no feeling the sources do not mention.

**Closing (15 to 30 s)**: the message, the one thing to do, whom to ask. The thing to do is complete: who, where, when, how long, and "everybody" when the source says everybody. No new fact.

**Listeners from several groups**: say which group does what ("tổ bưu phẩm quét mã, lễ tân …"). "You" is right only for what all of them do.

## 3. Choose, do not read out

- Take the numbers the listener needs to decide. The rest goes into the handout or into the answers (`questions.md`), and the hand-over names what was left out.
- One number per sentence is easy to hear, three are the limit. Give a comparison as its result, "gần một nửa", when the sources allow it and the exact value stands in the handout.
- The speaker promises nothing the sources do not hold: no step, date or condition of your own in the script. It goes under the line `---` as a suggestion.
- Say an uncertainty in plain words at the place where the claim is made: "chưa biết có mất hàng thật hay không".

## 4. With a handed-out report

Write the report first (`/q-write:report brief`), then the talk.

| | Report in the hand | Talk |
|---|---|---|
| Carries | every number, table, condition and source the decision rests on | the message, the reasons, the ask |
| Order | the same message first, then the same reasons | the same order |
| Points to the other | – | "Bảng 1", "mục 2", when a number is worth looking at |

- The talk does not read the page aloud. A sentence that stands word for word in both is cut from the talk or said in another way.
- Every number, name and date of the talk stands in the report in the same form or as its plain rounding. Check the talk against the report: `q write fact-check bao-cao.md loi-noi.md --mode summary`.

## 5. Form of the script

- The file or the answer holds the words to say, in sentences: no bullets, no table, no bold inside a sentence. Longer than two minutes: a short heading per part.
- What cannot be said is written as it is said: "34 trên 52 việc", "ngày 15 tháng 1", "từ 9,2 xuống 6,8 giờ". Figures stay figures, not words, so that the eye finds them. No brackets, no slash, no arrow.
- One form of address. A slash such as "anh/chị" is a choice the writer left open: use the role ("thưa giám đốc", "nhờ trưởng phòng") or the form the user uses.
- Directions for the speaker stand in square brackets on their own: `[dừng]`, `[chỉ vào Bảng 1]`. Notes for the user come after a line `---`; neither is counted.
- One script, ready to say. No second version unless asked.
- After the script, for the user: the time in one clause, what was left out if someone will miss it, a fault or a date in the sources that needs a look, and the one or two questions this talk will bring up with an answer from the sources (a sum they allow, such as the saving per month, is often the question). Nothing about commands or how the text was checked, unless a check did not run.
