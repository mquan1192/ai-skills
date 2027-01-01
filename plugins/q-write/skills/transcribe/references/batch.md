# A folder of recordings, and a run that stopped

One slow, long job on the user's machine: it will be interrupted. The state is in the files, not in the conversation, so any later session can go on.

## 1. Before the run

1. Ask for the languages, and whether speakers matter (lessons and videos with one voice: no speaker step).
2. Choose a work folder **outside** the folder of recordings, with only plain letters in its path. The texts go to `WORK/text`; one WAV at a time lies in `WORK/now.wav` (115 MB for an hour).
3. Transcribe one recording from start to end and let the user read a page of it. A wrong setting costs one file now, all of them later.
4. Tell the time: hours of sound × the real-time factor measured on this machine. It runs in the background; the laptop must stay awake.

## 2. What is left to do

`q write transcript-check batch MEDIA WORK/text --todo WORK/todo.txt --force`

It writes nothing but the list, and never over a recording or a transcript. The line `NOTE left out` names what it did not look at: files that are no recording by their name, linked folders. Tell the user when one of them should have been in. States:

| State | Meaning | Do |
|---|---|---|
| missing, empty, unreadable | no text, or half a file | run it (again) |
| short | the text ends more than 60 s and more than a tenth before the recording does | hear the end: silence or music is fine, else run it again |
| duplicate | same text, or the same file, as another recording | is it the same recording twice, or a file written to the wrong name? Two recordings `talk.mp3` and `talk.ogg` need `talk.mp3.txt` and `talk.ogg.txt` |
| fail | a FAIL of the check: loop, cut segment, impossible times | not the same settings again: take the file out of the list and look at it alone |

The length is read from WAV, MP4 / M4A / MOV and MKV / WebM. For MP3 and others "short" is not checked: compare with `ffprobe`.

- Without q: list the recordings that have no text file of more than 0 bytes, and compare the last time in each text with the length `ffprobe` gives.

## 3. The loop

Save it as `WORK/run.sh` and put the engine line of `engines.md` § 3 into `transcribe`. Git Bash on Windows, any bash elsewhere.

```bash
#!/usr/bin/env bash
# run.sh MEDIA WORK : works through WORK/todo.txt; stop it whenever you like
MEDIA=$1 WORK=$2 wav=$2/now.wav
transcribe() { ENGINE_AND_OPTIONS "$1"; }
while IFS= read -r m; do
  rel=${m#"$MEDIA"/} out="$WORK/text/$rel"
  mkdir -p "${out%/*}"
  if ffmpeg -nostdin -loglevel error -y -i "$m" -vn -ac 1 -ar 16000 -c:a pcm_s16le "$wav" 2> "$out.log" &&
    transcribe "$wav" > "$out.part" 2>> "$out.log" < /dev/null && [ -s "$out.part" ]; then
    mv "$out.part" "$out.txt" && echo "ok $m"
  else
    echo "FAILED $m"
  fi
done < "$WORK/todo.txt" >> "$WORK/progress.txt"
```

- `MEDIA` must be written as in `todo.txt` (forward slashes, no slash at the end).
- The text gets its name only when the engine has finished, so a stop never leaves half a transcript that looks whole.
- One failure does not stop the others. The reason is in `NAME.log`; `transcript-check batch` reads that file too.
- One recording at a time: two engines on one CPU are not faster.

## 4. Go on after a stop

Run the command of § 2 again: it rebuilds `todo.txt` from what is on the disk. Then start the loop again. Report from the command: how many are done, how many are left and why.

## 5. After the run

1. § 2 once more; the user gets the list of `short`, `duplicate` and `fail` with a proposal for each.
2. `q write transcript-check WORK/text/NAME.txt --lang vi --out …` for the files that will be read or quoted. For a sample of the others hear 2 minutes against the text; do not write "checked" about a file nobody heard.
3. Quotes taken from these transcripts later: `q write transcript-check quotes TEXT.md WORK/text/A.txt …` finds a quote that is not there, or stands at another time. A time of the day ("the meeting at 14:00") does not count as the time of a quote.
