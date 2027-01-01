# Narrated deck: speech, highlight and a presenter window

For a deck that reads itself: each sentence is spoken, and the point it talks about is highlighted while it is spoken.
Read this file only when the user asks for narration. A deck without narration follows `slide-design.md` unchanged.

A narrated deck is the one case where the HTML file holds a script. Everything else stays: one self-contained file,
no CDN, no network address, audio and fonts embedded. Keep the colour lock of `templates/deck.html` in the built file (no theme switch), also
in the presenter window.

## Contents

1. Content file
2. Sync of speech and highlight
3. Presenter controls
4. Fonts and files
5. Two editions
6. Checklist before the hand-over

## 1. Content file

Keep content apart from layout. One `deck.json` holds the slides and the narration; the HTML is built from it and is
never edited by hand, so a changed sentence means a rebuild.

```json
{
  "title": "Order backlog, week 12",
  "lang": "ja",
  "voice": { "engine": "<engine>", "speaker": "<id>", "speed": 1.0 },
  "slides": [
    {
      "id": "s01",
      "title": "Backlog fell for the third week",
      "items": [
        { "id": "s01-a", "text": "Open orders: 412 -> 371" },
        { "id": "s01-t", "table": [["Region", "Open"], ["North", "120"], ["South", "251"]] }
      ],
      "script": [
        { "text": "Open orders fell to 371.", "hi": ["s01-a"] },
        { "text": "Most of them are in the south.", "hi": ["s01-t:r2"], "note": "pause here" }
      ],
      "note": "Skip the table when short of time."
    }
  ]
}
```

- Every element that can be highlighted has an id that is unique in the deck: `sNN-x` for an item, `sNN-t` for a
  table, `sNN-t:r2` for its second data row, `sNN-t:r2c1` for one cell.
- One entry of `script` is one sentence. `hi` lists what is highlighted while it is spoken; an empty list is allowed.
- Readings that the engine gets wrong go into a small table next to the content file (written form, reading), not
  into the sentence itself: the slide text stays as the audience reads it.
- Translations and speaker notes are extra fields of a sentence or a slide. They are internal: see section 5.

## 2. Sync of speech and highlight

- Make one audio clip per sentence and record its length. The start of sentence n is the sum of the clips before it;
  do not estimate times from the number of characters.
- Drive the highlight from the audio clock (`currentTime` of the playing clip), not from a separate timer: a timer
  drifts when the machine is busy.
- Target: the highlight changes within 0.3 s of the voice. On one Windows machine an HTML deck stayed within about
  25 ms. The same deck as a PowerPoint file, with animations set to the same marks, was 0.2 to 0.26 s late, and the
  first sentence of each slide was the latest. Measure on the machine that will present.
- Cache clips by the text of the sentence and the voice settings, so that a changed sentence is the only one made
  again. Refuse to build when the cached audio does not match the script.
- A slide without a script stays for a fixed time (about 5 s), then the deck moves on.
- Compress the audio; the lossy copy must keep the lengths of the clips, otherwise the marks move.
- A browser plays sound only after a click or a key press: the deck opens with a start screen that offers "with
  narration" and "as plain slides".
- The listener chooses the voice. A model cannot hear: do not judge how natural a voice sounds, and say so.

## 3. Presenter controls

A narrated deck is presented by someone, so it needs controls that a static deck does not have.

| Control | Rule |
|---|---|
| Play / pause, next and previous slide, next and previous sentence | Keys and buttons; four keys are enough to remember (space, arrow, the presenter window, help) |
| Presenter window | A second window with the current slide, the next slide, notes, a clock. Open it before full screen: a new window can end full screen |
| Subtitles | The sentence being spoken, switchable. They carry the content when the sound fails or is not shared in a call |
| Speed | 0.8 to 1.5 times; the highlight follows because it reads the audio clock |
| Pointer and pen | A laser pointer and a pen whose strokes stay with the slide until the file is closed |
| Black screen | Pauses the narration; showing the slide again goes on from the same place |
| Narration off | The deck behaves as plain slides; play still reads the open slide |
| Keys with an input method on | Test the shortcuts with the input method of the presenter's language switched on |

Messages for the presenter appear in the presenter window only; the projected window shows the slide.

## 4. Fonts and files

- Embed a font only when its licence allows it, and only the characters of the deck. Report a character that the
  font lacks instead of embedding silently.
- Text in two scripts needs a font for each: a font made for one script can lack accented letters of another.
  Leave about 5 % of the width of every text box free, so that a replacement font does not break lines.
- When a PowerPoint file is wanted as well, build both from the same content file, the same clips and the same
  marks. PowerPoint embeds only some fonts; check the result on a machine without the font.
- A PowerPoint file that arrives by mail opens in Protected View and stays silent until editing is enabled: say so
  on the first slide or in the mail.

## 5. Two editions

Build an internal edition (translations, speaker notes, labels in the team's language) and an edition for the
audience from the same content file.

- The audience edition is scanned after the build. One internal sentence or note left in the file, in the notes of a
  slide or in the document properties stops the hand-over.
- Remove hidden slides, embedded workbooks of charts and personal names in the file properties.
- The name of the file says which edition it is.

## 6. Checklist before the hand-over

1. Every `hi` names an id that exists on its slide; every id is unique.
2. The number of clips equals the number of sentences; no clip is empty.
3. Highlight within 0.3 s of the voice on the first and the last sentence of three slides, measured, not guessed.
4. The deck plays from the first slide to the last without a click, and also with narration off.
5. Keys work in both windows; full screen is entered after the presenter window is open.
6. No network address in the file; it opens from a folder without a connection.
7. Audience edition: the scan for internal text is clean.
8. A person has listened to the whole deck once. Until then the hand-over note says UNKNOWN for how it sounds.
9. The voice engine's terms allow the use and name the credit line; the credit is on a slide. Unread terms: say so.
10. Not checked unless done: another browser, a projector with two screens, a video call with shared sound.

Present from the HTML file; send the PowerPoint file when a file must be sent.

`q design deck-check` and `deck-pdf` reject a file with a script: run them on a build without narration, and use the
checklist above for the narrated file.
