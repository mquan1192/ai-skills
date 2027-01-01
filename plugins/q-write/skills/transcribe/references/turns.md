# A meeting: speakers first, one text for each turn

## 1. Why, and what was measured

An engine that hears a whole meeting loses one of its languages without a mark. Cut by speaker turns, it hears one voice at a time.

Real voices, 1 January 2027, on Windows: 4:47 minutes, Vietnamese lesson dialogues of the 1960s (southern voices, 510 words, 45 turns) between passages of a Japanese audio book. Words wrong or missing in the Vietnamese part, against the printed text:

| Way | Wrong | Turns in Chinese or Thai letters |
|---|---|---|
| Qwen3-ASR, whole recording | 37 % | 23 of 81 pieces |
| Qwen3-ASR, turn by turn | 30 % | 10 of 45 |
| Qwen3-ASR, neighbouring turns joined up to 20 s | 11 % | 0 of 10 pieces |
| **Vietnamese model, turn by turn** | **6.5 %** | 0 |
| Vietnamese model, neighbouring turns joined | 4 % | 0 |

So the short sentence is the trap, and a model that knows only the language of the voice is the way out. One old tape: choose a way by it, promise no result. The Vietnamese model was scored on the 45 Vietnamese turns alone; in one command with all 83 turns (§ 4) 42 of them came out the same and 3 changed by one word.

## 2. Cut

```bash
sherpa-onnx-offline-speaker-diarization --segmentation.pyannote-model=$S/model.onnx --embedding.model=$E \
  --segmentation.num-threads=4 --embedding.num-threads=4 --clustering.num-clusters=4 "$wav" > SPK.txt 2> SPK.log
i=0; mkdir -p turns
grep -E '^[0-9.]+ -- ' SPK.txt | while read -r a _ b who; do
  i=$((i+1)); ffmpeg -nostdin -loglevel error -y -ss "$a" -to "$b" -i "$wav" -c:a pcm_s16le "$(printf 'turns/%04d.wav' $i)"
done
```

Number of people not known: `--clustering.cluster-threshold=0.9` instead of `num-clusters`. More labels than people: a higher value.

Windows without Git Bash, after the first command (ran in PowerShell 7.7.1; not for Windows PowerShell 5.1, `engines.md`):

```powershell
New-Item -ItemType Directory -Force turns | Out-Null
$i = 0
foreach ($m in Select-String -Path SPK.txt -Pattern '^[0-9.]+ -- ') {
  $f = -split $m.Line; $i++
  ffmpeg -nostdin -loglevel error -y -ss $f[0] -to $f[2] -i $wav -c:a pcm_s16le ('turns/{0:d4}.wav' -f $i)
}
$turns = Get-ChildItem turns -Filter *.wav | Sort-Object Name | ForEach-Object { "turns/$($_.Name)" }
```

## 3. Transcribe, and find who speaks what

```bash
sherpa-onnx-offline MODEL_OPTIONS --num-threads=4 turns/*.wav > NAME.txt 2> NAME.log
q write transcript-check NAME.txt --diar SPK.txt --audio "$wav" --log NAME.log --lang vi,ja,en --speakers 4
```

- `MODEL_OPTIONS`: `engines.md` § 3, without the VAD options. In PowerShell `@turns` instead of `turns/*.wav`.
- The engine writes one line of JSON for each file, without times or names. The command puts line n on turn n of `SPK.txt`, and refuses when the numbers differ.
- The line `VOICES speaker_00 vi 17, unsure 4 · speaker_02 ja 36` shows who speaks which language.
- More than about 1,000 turns: several runs, in order, appended with `>>` (Windows limits the length of a command line).

## 4. Vietnamese voices: the second model

```bash
sherpa-onnx-offline OPTIONS_OF_THE_VIETNAMESE_MODEL --num-threads=4 turns/*.wav > VI.txt 2> VI.log
q write transcript-check NAME.txt --diar SPK.txt --second VI.txt --second-for speaker_00,speaker_01 --audio "$wav" --log NAME.log --lang vi,ja,en --speakers 4
```

- All turns again, also those of the others: line n must stay turn n. It is quick (45 turns, 2 minutes of speech: 17 s).
- `--second-for`: only voices that `VOICES` shows as Vietnamese. A turn in which the first engine surely heard another language stays as it was; the NOTE names it. A short foreign answer of such a voice ("Sure.") can still come out as invented Vietnamese.
- `LISTEN engines differ`: numbers on which the two do not agree. Hear these first ("hai trăm ba" was "hai chấm ba", version 2.3). Same words in both are a hint, no proof.
- Capital letters become small ones, names too. Punctuation and the capitals of names may be added when the text is used; no word changes.
- Without this model: join neighbouring turns of Vietnamese voices up to 20 s before you transcribe; the speaker labels inside the piece are lost.

## 5. Left over

- Two languages inside one turn: run that turn with the VAD command of `engines.md` § 3. It cuts at pauses: on one sample of 24 seconds it kept the French and Spanish that the whole turn had turned into English. Not for all turns: it was the worst way for short Vietnamese (40 % wrong).
- Without q: join turn n of `SPK.txt` and line n of `NAME.txt` with a few lines of Python or shell; compare the counts first. Look for turns in letters that the speaker's language does not have.
