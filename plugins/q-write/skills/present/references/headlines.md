# Slide headlines in VI, EN, JA

The headline rules in § 1 are adapted from tyroneross/pyramid-principle (Apache-2.0); the language tables are new.

## 1. Rules

1. **A claim, not a label.** The audience could agree or disagree with it. Test: cover the slide body; does the headline still say what the slide proves?
2. **One grammatical form per group of peers**: all full sentences, or all noun phrases that carry a claim. Full sentences are the default.
3. **Length is a symptom**: a long headline usually holds two claims, a hedge, or context that belongs in the notes. Limits the checker uses: EN 15 words, VI 25 words, JA 40 characters.
4. **A verb that says what happened**, with the number when there is one.
5. **Specific, not hedged.** "May potentially improve" → state what the source shows. Keep a hedge only when the uncertainty is itself the finding, and then say how uncertain.
6. **Same terms as the sources**; no new names for known things.

## 2. Weak and strong wording

| Language | Weak (says little) | Stronger (says what happened) |
|---|---|---|
| EN | is, has, shows, provides, covers, regarding, overview of | rose, fell, blocked, cut, doubled, missed, replaced, needs |
| VI | là, có, cho thấy, về việc, tổng quan về, thực hiện | tăng, giảm, chặn, rút ngắn, gấp đôi, chậm, thay, cần |
| JA | について, の概要, を実施, がある, を示す | 増加した, 減少した, 短縮した, 遅延している, 置き換える, 必要である |

These are signals, not bans: "cần" or "必要である" is a claim when it names what is needed and why.

## 3. Label → claim

| Label (topic) | Claim (example shape; numbers come from the user's sources) |
|---|---|
| Test results | Two of five test cases still fail on the new driver |
| Kết quả kiểm thử | 2/5 ca kiểm thử còn lỗi trên driver mới |
| テスト結果 | 新ドライバーで 5 件中 2 件のテストが未合格 |
| Schedule | The release moves one week because review starts late |
| Lịch | Bản phát hành lùi 1 tuần vì việc soát bắt đầu muộn |
| スケジュール | レビュー開始の遅れによりリリースが 1 週間遅れる |

## 4. Register per language

- **VI**: headline is a full sentence without a final period, neutral register, no "chúng ta hãy". Notes address the audience as the meeting does (anh chị, các bạn); keep one form throughout.
- **EN**: sentence case, no final period, active voice when the actor matters.
- **JA**: headlines are 体言止め or である体; notes are です・ます体 (spoken). Do not mix 文体 inside the notes. Half-width digits; one half-width space between Japanese and Latin letters or digits when the house style uses it, the same way everywhere.

## 5. Slides that keep a label

Title, agenda, section divider, appendix and Q&A slides may use a label. Mark them with `Role:` in the storyline file so the checker skips the label test.
