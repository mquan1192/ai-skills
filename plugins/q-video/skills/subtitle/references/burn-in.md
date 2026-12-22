# Subtitles on the video (subtitle skill)

Check the file with `q video srt-check` first. Show the command, run it only after a yes; `-n` never overwrites. Tried with ffmpeg 6.1.1 on Linux; the Windows path advice was not tried.

## 1. Selectable track (first choice)

`ffmpeg -n -i in.mp4 -i sub.srt -map 0 -map 1 -c copy -c:s mov_text -metadata:s:s:0 language=vie out.mp4`

Language codes: `vie`, `eng`, `jpn`. Nothing is encoded again, the viewer can switch the track off, and a later fix changes only the text. A web player can take the `.vtt` file next to the video instead.

## 2. Burned into the picture

Only when the player or the site cannot show a track. The picture is encoded again and the text cannot be changed afterwards; keep the original.

`ffmpeg -n -i in.mp4 -vf "subtitles=sub.srt:fontsdir=fonts:force_style='FontName=FONT,FontSize=24'" -c:a copy out.mp4`

- `fontsdir` is a folder with the font files, for a font that is not installed. `FontName` is the family name inside the file (`Noto Sans JP`), not the file name.
- Run ffmpeg in the folder of the subtitle file and give a plain relative name. A colon in the path, as in a Windows drive path, ends the file name inside a filter, and ffmpeg stops with an error.

## 3. Is it the right font?

ffmpeg silently uses another font when the named one is missing or lacks a letter. Make one frame, without `-loglevel error`, at a time where a cue is visible:

`ffmpeg -n -ss 4 -copyts -i in.mp4 -vf "subtitles=sub.srt:fontsdir=fonts:force_style='FontName=FONT'" -frames:v 1 check.png`

- Read the `fontselect:` lines. The name after `->` must be the font you asked for. `Glyph 0x... not found, selecting one more font` means that a second font was mixed in.
- Look at the frame. Vietnamese: `ễ ặ ỹ ưở`. Japanese: `骨 直 海`.
- Name a Japanese font for Japanese. A Chinese fallback font has the letters but draws some kanji in another shape: with `Noto Sans CJK JP` asked for and not installed, a Chinese font drew `骨`, `直` and `海`, and ffmpeg reported no error.
- A font has a licence of its own; say which one was used in the hand-over.
