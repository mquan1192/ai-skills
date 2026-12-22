from pathlib import Path

# path.read_text(encoding="shift_jis") fails on circled digits.
HEADERS = {"Content-Type": "text/csv; charset=Shift_JIS"}
CODECS = {"shift_jis": "cp932", "utf-8": "utf-8"}


def load(path: Path) -> str:
    return path.read_text(encoding="cp932")


def field(text: str) -> bytes:
    return text.encode("cp932")


def game_text(data: bytes) -> str:
    return data.decode("shift_jis_2004")
