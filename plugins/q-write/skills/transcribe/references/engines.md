# Engines: what is needed, how to find it, commands, traps

Versions and licences read on 31/12/2026 at the source, unless a line says otherwise. **Ran** = run for this skill: on Linux on one machine-made meeting of 4 minutes (4 voices; Vietnamese, Japanese, English), on Windows on 5 minutes of real voices (`turns.md` § 1). **Read** = only read about.

## 1. What is needed and where it comes from

For the user to install; you install and download nothing.

| Part | Take | From | Licence |
|---|---|---|---|
| Engine, first choice (ran) | sherpa-onnx 2.0.4: one archive of command line programs for speech, pauses and speakers; no Python, no account. Windows: `sherpa-onnx-v2.0.4-win-x64-shared-MT-Release.tar.bz2` | github.com/k2-fsa/sherpa-onnx, release `v2.0.4` | Apache-2.0 |
| Speech model, first choice (ran) | `sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25` (0.9 GB packed) | same project, release `asr-models` | Apache-2.0 |
| **Vietnamese voices (ran)**, beside the first choice | `sherpa-onnx-zipformer-vi-int8-2025-04-20` (74 MB): knows only Vietnamese, writes capitals without punctuation | same | Apache-2.0 on the page of its source, `zzasdf/viet_iter3_pseudo_label`; the archive names none |
| Speech model (ran with a self-built engine) | `sherpa-onnx-cohere-transcribe-2.0-nano-int8` (0.5 GB): as good and several times faster, but needs an engine **newer than 2.0.4** | same | Apache-2.0 (from a search result, not read at the source) |
| Speech model (ran) | `sherpa-onnx-whisper-turbo` (0.6 GB): only when nothing else is there, see § 4 | same | MIT |
| Pauses (ran) | `silero_vad.onnx` | same | MIT |
| Speakers (ran) | `sherpa-onnx-pyannote-segmentation-3-0` + `3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx` | releases `speaker-segmentation-models`, `speaker-recongition-models` (spelled so) | MIT; Apache-2.0 |
| Sound | ffmpeg | the user's usual source | LGPL / GPL |
| Other engines (read) | whisper.cpp (`whisper-cli`); faster-whisper 1.2.1; WhisperX 3.8.6; openai-whisper | GitHub, PyPI; their models come from Hugging Face | MIT; WhisperX BSD-2 |

## 2. Find what is installed

```bash
command -v ffmpeg sherpa-onnx-vad-with-offline-asr sherpa-onnx-offline-speaker-diarization whisper-cli whisperx whisper faster-whisper
```

- PowerShell: `Get-Command ffmpeg, sherpa-onnx-vad-with-offline-asr, whisper-cli -ErrorAction SilentlyContinue`.
- Nothing found: ask the user for the folder. The program often lies unpacked in a folder that is not on PATH. Do not search the whole disk.
- A program without its model is not complete. sherpa-onnx needs the model folder and `silero_vad.onnx`; whisper.cpp a `ggml-*.bin`.
- Offline check: give the program local files only. Python engines given a model *name* download it: pass a folder, and set `HF_HUB_OFFLINE=1`.

## 3. Commands (sherpa-onnx, ran)

`M` = the model folder, `wav` = 16 kHz mono PCM16. One voice, one language:

```bash
sherpa-onnx-vad-with-offline-asr --silero-vad-model=silero_vad.onnx --silero-vad-min-silence-duration=0.25 --num-threads=4 \
  --qwen3-asr-conv-frontend=$M/conv_frontend.onnx --qwen3-asr-encoder=$M/encoder.int8.onnx \
  --qwen3-asr-decoder=$M/decoder.int8.onnx --qwen3-asr-tokenizer=$M/tokenizer "$wav" > NAME.txt 2> NAME.log
```

- Only Vietnamese: the Vietnamese model, `V` = its folder: `--encoder=$V/encoder-epoch-12-avg-8.int8.onnx --decoder=$V/decoder-epoch-12-avg-8.onnx --joiner=$V/joiner-epoch-12-avg-8.int8.onnx --tokens=$V/tokens.txt`. The smaller `zipformer-vi-30M` is under CC BY-NC-ND (no commercial use): do not propose it for work.
- Qwen3-ASR finds the language itself, no option sets it: a short Vietnamese sentence can come out in Chinese or Thai. Names of the project: `--qwen3-asr-hotwords="Bình Dương,Sato"`; it also puts such a name where nobody said it (a short "Vâng" became "Bình Dương" here), so hear short turns with a name in them again.
- Cohere Nano: `--cohere-transcribe-encoder=$M/cohere-encoder.int8.onnx --cohere-transcribe-decoder=$M/cohere-decoder.int8.onnx --tokens=$M/tokens.txt --cohere-transcribe-language=vi` (`ja`, `en`, or `auto`).
- Whisper: `--whisper-encoder=$M/turbo-encoder.int8.onnx --whisper-decoder=$M/turbo-decoder.int8.onnx --tokens=$M/turbo-tokens.txt --whisper-language=vi`; leave `--silero-vad-min-silence-duration` out.
- Others (read): `whisper-cli -m ggml-large-v3-turbo.bin -f "$wav" -l vi --vad -vm ggml-silero-v6.2.0.bin -mc 0 -sns -ojf -of NAME` writes `NAME.json`; `-mc 0` keeps an invented sentence from feeding the next one. `whisperx "$wav" --model FOLDER --language vi --output_format json`.

Words or characters that were wrong or missing, one machine-made meeting of 4 minutes. Real meetings are harder: use the table to choose a way, not to promise a result.

| Way | Vietnamese | Japanese | English |
|---|---|---|---|
| Whisper turbo, told "vi" | 9 % | 100 % | 51 % |
| Whisper turbo, language left open | 14 % | 83 % | 28 % |
| Qwen3-ASR, whole recording | 14 % | 38 % | 18 % |
| Cohere Nano `auto`, whole recording | 12 % | 37 % | 28 % |
| **speakers first (`turns.md`)**: Qwen3-ASR | 7 % | 7 % | 6 % |
| speakers first: Cohere Nano `auto` | 5 % | 11 % | 8 % |
| speakers first: Whisper turbo | 9 % | 11 % | 8 % |
| echo and noise added, Qwen3-ASR: whole recording → speakers first | 58 → 8 % | 89 → 27 % | 64 → 6 % |
| echo and noise added, Cohere Nano: whole, told "vi" → speakers first, `auto` | 16 → 11 % | 83 → 20 % | 89 → 7 % |

Time on 4 cores, no graphics card, as a part of the length of the recording: Qwen3-ASR 0.4 on an idle machine and 1 to 2 on a busy one; Cohere Nano 0.15 to 0.5 and speakers 0.3 to 1.2, busy. For hundreds of long videos that decides: measure on the user's machine before you start.

## 4. Traps

- **Exit code 0 is no success.** An engine that did not know the model wrote "Return an empty result" for each segment, an empty text, and exit 0. Always pass the log: `--log NAME.log`.
- **sherpa-onnx cuts Whisper at 6 tokens a second** ("stopped at the token limit") and its programs have no option for it: 3 of 19 long stretches and 14 of 43 short turns lost their end. The check reports each one (TC10) with its time.
- **Cohere and Whisper lose the last word of a short turn** ("trở lại ng"). Silence behind it, as long as the turn and 1 s more, helped: 17 → 10 % and 29 → 20 % wrong.
- **Whisper writes text for silence.** Four silent stretches, clean and noisy, told "vi" and "ja": 16 of 16 came back with text, 15 of them a closing phrase ("Cảm ơn các bạn đã theo dõi", 「ご視聴ありがとうございました」). Never run it without the VAD model or speaker turns; TC02 and TC03 look for this.
- **The text comes only at the end.** An empty file during the run is no failure. A recording of several hours: cut it into parts of 30 to 60 minutes at a pause, so that a stop costs one part; add the start of the part to its times.
- **Windows**: the commands ran as they are in PowerShell 7.7.1 (7.4 or later needed, read). Not in Windows PowerShell 5.1: `>` writes UTF-16 there, and with the usual code page 437 the Vietnamese letters came out broken. `q` reads UTF-16; TC11 reports broken letters. The programs of sherpa-onnx take their arguments in the old code page (seen in the source): give them paths without accents or kana, and do not count on hotwords with accents.
- **A forced language is dangerous in mixed speech** (table in § 3): the other languages do not come out as errors but as nothing, or as invented Vietnamese.
