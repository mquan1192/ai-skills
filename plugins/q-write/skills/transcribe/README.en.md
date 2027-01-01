[Tiếng Việt](README.md) · English

# transcribe: from a recording to a checked transcript

Plugin `q-write` · skill you type; the router points to it when a request speaks of transcribing

## 1. What the skill does, when to use it

`transcribe` turns a recording or a video (Vietnamese, Japanese, English, also mixed) into text with a speech engine that is installed on the machine, and checks the transcript before it hands it over. The sound does not leave the machine.

Speech engines write fluent sentences where nobody spoke, and leave out what they did not understand without saying so. So the skill finds the doubtful places with a command, hears only those again, and gives you the list you must hear for yourself: numbers, dates, money, names.

**Use it** for a recorded meeting, interview or lecture, or for a folder of videos that need a transcript.

**Do not use it** when a transcript exists: minutes and summaries are the job of `digest`, subtitles of `q-video:subtitle`.

| You type | You get |
|---|---|
| `/q-write:transcribe meeting.m4a --lang vi,ja --speakers 4` | A transcript turn by turn, `[mm:ss] Name: text`, the result of the check, the places to hear again |
| `/q-write:transcribe lessons/` | Transcripts of the whole folder; after a stop the next run goes on |

## 2. What it needs

- An engine and a model on the machine, and `ffmpeg`. The skill installs and downloads nothing: it says what is missing, where it comes from and under which licence, and stops.
- The `q` command for the check. Without it Claude checks by eye, following the "Without q" lines, and says which checks did not run.

Engines, models, commands: `references/engines.md`. A meeting: `references/turns.md`. Whole folders: `references/batch.md`.

## 3. How it works

1. Ask for the languages, the number of people, the names, and what the transcript is for.
2. Find the installed engine; turn the sound into a 16 kHz mono WAV in a work folder.
3. Try 2 or 3 minutes from the middle, and say how long the whole will take.
4. Transcribe; with several languages, split by speaker turns first and transcribe turn by turn. Vietnamese voices go to a model that knows only Vietnamese, the others stay with the general model.
5. Check with `q write transcript-check` and hear the marked places again.
6. Ask you which label is who, and only then write the names.

## 4. Limits

- No program knows whether a sentence was said. The check does not see an invented sentence that is in the right language and at the right pace.
- Run for real with sherpa-onnx: on Linux on one machine-made meeting of 4 minutes; on Windows on 5 minutes of real voices (Vietnamese lesson dialogues of the 1960s between passages of a Japanese audio book). On the real clip the Vietnamese part had 30 % wrong words with the general model and 6.5 % with the Vietnamese one. Not tried on a real meeting.
- The Vietnamese model writes no punctuation and no capitals in names.
- On the noisy test meeting Claude's transcripts were equally right with and without the skill (3 runs and 2 runs, engine named in the request). The skill adds the check by command, the rule not to guess words, and the work on whole folders.
- Speakers can be mixed up when people talk at the same time.

## 5. Tests

- `cargo test --locked -p qwrite --test transcript_check` (in `rust/`): each rule of the command.
- `evals/transcribe.triggers.json`: requests that call the skill and requests that only look like it, in three languages.
