from pathlib import Path


def load(path: Path) -> str:
    return path.read_text(encoding="shift_jis")  # flagged


def field(text: str) -> bytes:
    return text.encode('Shift-JIS')  # flagged


def parse(data: bytes) -> str:
    return data.decode("sjis", "replace")  # flagged
