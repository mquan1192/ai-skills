# name.rstrip(".csv") would also eat the letters of the name.
HELP = 'write name.removesuffix(".csv")'


def stem(name: str) -> str:
    return name.removesuffix(".csv")


def clean(value: str) -> str:
    return value.strip().strip("<> '\"").rstrip("/").lstrip("0").rstrip(".")


def cells(line: str) -> list[str]:
    return [cell.strip(" \t.") for cell in line.rstrip("\r\n").split(",")]


def drop_vowels(word: str) -> str:
    return word.strip("aeiou")
