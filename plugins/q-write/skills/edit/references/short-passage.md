# Writing a short passage

For a new text of about 30 to 200 words from notes or data that stands inside something else or on its own: the summary paragraph of a report, its opening or conclusion (まとめ, 所感), a caption or observation under a table, a blurb, a notice of a few lines, a description of a product, a person or a project. It replaces the `craft-*.md` files, which are for longer pieces.

## 1. Three choices before writing

1. **Reader and place.** Who reads it, what stands before and after it, what they do next. A passage inside a document repeats neither the heading above it nor the paragraph below it.
2. **One point.** Finish the sentence "After this the reader knows that …" with a clause. Everything in the passage serves it.
3. **Three or four facts**, no more: the one that states the point, the number that proves it with what it is compared with, the one that limits it (not measured, not decided, only one site), and what happens next. The limit stays even when words are short: a passage without it says more than the source.

## 2. Shape

| Passage | Order |
|---|---|
| Summary paragraph for people who decide | finding, proof with comparison, limit, what is asked of them |
| Opening of a report | why the report exists (one clause), what it covers, its main finding |
| Conclusion, まとめ | what the results amount to, what stays open, the next step and whether it is decided |
| Observation under a table or chart | what to see in it, the one number, what it does not show |
| Blurb, short notice | what the reader can now do or must do and from when, how it differs from before, the exception, where to ask |
| Description of a person, product, project | what it is and for whom, one fact that sets it apart, its present state |

**Does the passage enumerate?** Three or more things of one kind, or two that each carry a number, are a lead-in and one bullet each, also in a summary, an opening and a conclusion; "đoạn" in the request does not mean running text. Reasoning stays in sentences. No list only in a caption, or when the user asks for running text ("viết liền").

> Bạn đọc hài lòng hơn quý trước: 146 người trả lời chấm 4,2 trên 5, quý trước là 3,9. Họ muốn thêm:
> - Sách kỹ thuật: 71 người
> - Sách ngoại ngữ: 44 người
> - Tạp chí: 19 người
>
> ※ Chưa hỏi các chi nhánh.

## 3. Sentences

- Two to five sentences, bullets counted as one. The first says the finding in words, so that a reader who stops there has it: "Đèn LED tiết kiệm điện và sáng hơn đèn cũ." The numbers follow as its proof. A first sentence that is only a figure leaves the reader to draw the conclusion; one that announces the text says nothing ("Báo cáo này trình bày …", "This section describes …", 「本報告では〜について述べる」).
- One relation per sentence, said by one connective. Two "tuy nhiên", "however", 「一方」 in one passage: rebuild it.
- At most one pair of brackets in the whole passage: a sample size or a comparison goes into the sentence ("418 khách trả lời, chấm 4,1 trên 5, quý trước là 4,0") or stays out.
- A number with its unit and both ends of its comparison, once: "từ 5.480 xuống 3.120 kWh" says more than "giảm 43%". A fact on which the reader's decision rests stays in even when it is an estimate; name whose estimate it is. A rate worked out from the source is allowed; round it and keep the base when the base is small ("5 trong 8 người", not "62,5%").
- Say who was measured: "respondents", "bãi B2", 「回答者」, not "staff" or "all sites" when only some answered or only one place was tried.
- An inference is written as a careful sentence ("phần lớn mức giảm có thể đến từ …") or stays out; the label `Suy luận:` does not belong inside a passage to paste.
- Two facts the source only puts side by side stay side by side: no "vì thế", "thanks to", 「により」.
- One line may open with ➞ (what follows from the facts) and one with ※ (a limit, an assumption). Rules: `page-form.md` § 3.
- No heading and no bold unless the place has them.

## 4. Length

The length asked for is a requirement: within a tenth, both ways. "80 chữ" counts words as written with spaces, "150字" counts characters with punctuation, "60 words" counts words; a heading does not count. Nobody counts well by eye; run this as one command, with nothing before or after it, so that it needs no approval:

```
q write length-check - --lang vi --target 80 <<'EOF'
<the passage>
EOF
```

- Too long: drop the fact that serves the point least, then words. Do not squeeze every fact into brackets.
- Too short: add the next fact of the source. None left: hand it over short and say so.
- No length given: 60 to 100 words (JA 150 to 250 characters), a caption one sentence, an observation one or two sentences or a lead-in with its bullets.

## 5. Output

The passage, one version. After it at most two lines, only for something the user must know: a fact left out that changes the picture, two sources that disagree, a rate you worked out. Nothing about commands or checks that ran. No list of variants, no comment on the style.
