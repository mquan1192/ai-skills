import csv
from pathlib import Path


def export(path: Path, rows: list[list[str]]) -> None:
    with open(path, "w", encoding="utf-8") as out:  # flagged
        csv.writer(out).writerows(rows)


def load(path: Path) -> list[dict[str, str]]:
    with open(path, encoding="utf-8") as source:  # flagged

        reader = csv.DictReader(source)
        return list(reader)


def save(path: Path, rows: list[list[str]]) -> None:
    with path.open("w", encoding="utf-8") as out:  # flagged
        csv.writer(out).writerows(rows)
