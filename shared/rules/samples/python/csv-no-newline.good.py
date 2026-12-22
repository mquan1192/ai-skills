import csv
from pathlib import Path

# with open(path, "w") as out: csv.writer(out) lacks the newline argument.
HELP = "with open(path) as out: csv.writer(out)"


def export(path: Path, rows: list[list[str]]) -> None:
    with open(path, "w", encoding="utf-8", newline="") as out:
        csv.writer(out).writerows(rows)


def note(path: Path, text: str) -> None:
    with open(path, "w", encoding="utf-8") as out:
        out.write(text)


def count(path: Path, lines: list[str]) -> int:
    with open(path, encoding="utf-8") as source:
        rows = csv.reader(lines)
        return len(list(rows)) + len(source.read())
