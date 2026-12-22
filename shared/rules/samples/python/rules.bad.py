# PY-ASYNC-01
import time
import urllib.request


async def fetch_rate(url: str, delays: list[float]) -> bytes:
    for delay in delays:
        try:
            with urllib.request.urlopen(url, timeout=5) as reply:
                return bytes(reply.read())
        except OSError:
            time.sleep(delay)
    raise TimeoutError(url)


# PY-ASYNC-02
import asyncio
from collections.abc import Callable, Coroutine


async def save_order(send_mail: Callable[[], Coroutine[None, None, None]]) -> str:
    asyncio.create_task(send_mail())
    return "saved"


# PY-ASYNC-03
import asyncio
from collections.abc import Awaitable


async def book(reserve_stock: Awaitable[None], charge: Awaitable[None]) -> None:
    await asyncio.gather(reserve_stock, charge)


# PY-ASYNC-04
import asyncio
import threading

stock_lock = threading.Lock()


async def take_stock(stock: dict[str, int], item: str) -> None:
    with stock_lock:
        left = stock[item]
        await asyncio.sleep(0)
        stock[item] = left - 1


# PY-ASYNC-05
import asyncio
from collections.abc import Awaitable, Callable


async def load_pages(fetch: Callable[[int], Awaitable[str]], count: int) -> list[str]:
    pages = []
    for number in range(count):
        try:
            pages.append(await fetch(number))
        except (OSError, asyncio.CancelledError):
            pages.append("")
    return pages


# PY-CORE-01
def price_list(codes: list[str], prices: list[int]) -> dict[str, int]:
    return dict(zip(codes, prices))


# PY-CORE-02
def discount_percent(agreed: int | None) -> int:
    return agreed or 10


# PY-CORE-03
def table_name(file_name: str) -> str:
    return file_name.rstrip(".csv")


def host(url: str) -> str:
    return url.lstrip("https://")


# PY-CORE-04
from collections.abc import Callable


def import_rows(rows: list[str], save: Callable[[int], None]) -> int:
    done = 0
    for row in rows:
        try:
            save(int(row))
            done += 1
        except Exception:
            pass
    return done


def read_count(text: str) -> int:
    try:
        return int(text)
    except:
        return 0


# PY-CORE-05
import csv
from pathlib import Path


def load_notes(path: Path) -> list[list[str]]:
    with open(path) as source:
        return list(csv.reader(source))


# PY-CORE-06
from pathlib import Path


def load_export(path: Path) -> str:
    return path.read_text(encoding="shift_jis")


# PY-CORE-07
import json
from pathlib import Path


def save_settings(path: Path, settings: dict[str, object]) -> None:
    with open(path, "w", encoding="utf-8") as out:
        json.dump(settings, out)


# PY-CORE-08
import unicodedata


def stored_name(name: str, max_chars: int) -> str:
    if len(unicodedata.normalize("NFC", name)) > max_chars:
        raise ValueError("the name is too long")
    return name


def fits_record(name: str, max_bytes: int) -> bool:
    return len(name) <= max_bytes


# PY-CORE-09
from datetime import date, datetime


def business_date() -> date:
    return date.today()


def expired(deadline: datetime) -> bool:
    return deadline < datetime.now()


def created_at() -> str:
    return datetime.utcnow().isoformat()


# PY-CORE-10
from datetime import date, timedelta


def due_date(start: date, months: int) -> date:
    return start + timedelta(days=30 * months)


def renewal_dates(start: date, times: int) -> list[date]:
    dates = [start]
    for _ in range(times):
        dates.append(due_date(dates[-1], 1))
    return dates


# PY-CORE-11
from decimal import Decimal


def discount(amount: int) -> Decimal:
    return amount * Decimal(0.3)


def tax(amount: int) -> int:
    return round(amount * Decimal("0.1"))


# PY-CORE-12
def add_line(line: str, lines: list[str] = []) -> list[str]:
    lines.append(line)
    return lines


# PY-CORE-13
from collections.abc import Callable


def totals(rates: list[int]) -> list[Callable[[int], int]]:
    jobs = []
    for rate in rates:
        jobs.append(lambda price: price * rate)
    return jobs


# PY-SEC-01
import sqlite3


def find_orders(db: sqlite3.Connection, customer: str) -> list[tuple[int]]:
    return db.execute(f"SELECT id FROM orders WHERE customer = '{customer}'").fetchall()


# PY-SEC-02
from pathlib import Path


def read_report(base: Path, name: str) -> str:
    return (base / name).read_text(encoding="utf-8")


# PY-SEC-03
import pickle


def load_cart(data: bytes) -> object:
    return pickle.loads(data)


def load_filter(text: str) -> object:
    return eval(text)


# PY-SEC-04
import subprocess


def count_bytes(name: str) -> str:
    done = subprocess.run(
        f"wc -c {name}", shell=True, check=True, timeout=10, stdout=subprocess.PIPE
    )
    return done.stdout.decode()


def count_lines(name: str) -> str:
    done = subprocess.run(
        ["wc", "-l", name], check=True, timeout=10, stdout=subprocess.PIPE
    )
    return done.stdout.decode()


# PY-SEC-05
import subprocess
import urllib.request


def run_export(command: list[str]) -> str:
    subprocess.run(command)
    return "exported"


def read_stock(url: str) -> bytes:
    with urllib.request.urlopen(url) as reply:
        return bytes(reply.read())


# PY-SEC-06
import tarfile
from pathlib import Path


def unpack(archive: Path, target: Path) -> None:
    with tarfile.open(archive) as tar:
        tar.extractall(target)


# PY-TYPE-01
def stock_label(counts):
    total: int = sum(counts)
    return "in stock: " + total


# PY-TYPE-02
import json
from typing import TypedDict, cast


class OrderLine(TypedDict):
    price: int
    quantity: int


def line_total(text: str) -> int:
    line = cast(OrderLine, json.loads(text))
    return line["price"] * line["quantity"]
