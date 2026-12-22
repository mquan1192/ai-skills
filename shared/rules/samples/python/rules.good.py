# PY-ASYNC-01
import asyncio
import urllib.request


def read_url(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=5) as reply:
        return bytes(reply.read())


async def fetch_rate(url: str, delays: list[float]) -> bytes:
    for delay in delays:
        try:
            return await asyncio.to_thread(read_url, url)
        except OSError:
            await asyncio.sleep(delay)
    raise TimeoutError(url)


# PY-ASYNC-02
import asyncio
from collections.abc import Callable, Coroutine

mail_tasks: set[asyncio.Task[None]] = set()


async def save_order(send_mail: Callable[[], Coroutine[None, None, None]]) -> str:
    task = asyncio.create_task(send_mail())
    mail_tasks.add(task)
    return "saved"


async def finish_mails() -> None:
    while mail_tasks:
        await mail_tasks.pop()


# PY-ASYNC-03
import asyncio
from collections.abc import Coroutine


async def book(
    reserve_stock: Coroutine[None, None, None], charge: Coroutine[None, None, None]
) -> None:
    async with asyncio.TaskGroup() as group:
        group.create_task(reserve_stock)
        group.create_task(charge)


# PY-ASYNC-04
import asyncio

stock_lock = asyncio.Lock()


async def take_stock(stock: dict[str, int], item: str) -> None:
    async with stock_lock:
        left = stock[item]
        await asyncio.sleep(0)
        stock[item] = left - 1


# PY-ASYNC-05
import asyncio
from collections.abc import Awaitable, Callable


async def load_pages(fetch: Callable[[int], Awaitable[str]], count: int) -> list[str]:
    pages: list[str] = []
    for number in range(count):
        try:
            pages.append(await fetch(number))
        except OSError:
            pages.append("")
        except asyncio.CancelledError:
            pages.clear()
            raise
    return pages


# PY-CORE-01
def price_list(codes: list[str], prices: list[int]) -> dict[str, int]:
    return dict(zip(codes, prices, strict=True))


# PY-CORE-02
def discount_percent(agreed: int | None) -> int:
    return 10 if agreed is None else agreed


# PY-CORE-03
def table_name(file_name: str) -> str:
    return file_name.removesuffix(".csv")


def host(url: str) -> str:
    return url.removeprefix("https://")


# PY-CORE-04
import logging
from collections.abc import Callable


def import_rows(rows: list[str], save: Callable[[int], None]) -> int:
    done = 0
    for row in rows:
        try:
            number = int(row)
        except ValueError:
            logging.warning("row skipped, not a number: %r", row)
            continue
        save(number)
        done += 1
    return done


def run_job(job: Callable[[], None]) -> int:
    try:
        job()
    except Exception:
        logging.exception("job failed")
        return 1
    return 0


# PY-CORE-05
import csv
from pathlib import Path


def load_notes(path: Path) -> list[list[str]]:
    with open(path, encoding="utf-8", newline="") as source:
        return list(csv.reader(source))


# PY-CORE-06
from pathlib import Path


def load_export(path: Path) -> str:
    return path.read_text(encoding="cp932")


# PY-CORE-07
import json
import os
import shutil
import tempfile
from pathlib import Path


def save_settings(path: Path, settings: dict[str, object]) -> None:
    handle, name = tempfile.mkstemp(dir=path.parent)
    try:
        with open(handle, "w", encoding="utf-8") as out:
            json.dump(settings, out)
            out.flush()
            os.fsync(out.fileno())
        if path.exists():
            shutil.copymode(path, name)
        os.replace(name, path)
    except BaseException:
        os.unlink(name)
        raise


# PY-CORE-08
import unicodedata


def stored_name(name: str, max_chars: int) -> str:
    stored = unicodedata.normalize("NFC", name)
    if len(stored) > max_chars:
        raise ValueError("the name is too long")
    return stored


def fits_record(name: str, max_bytes: int) -> bool:
    return len(name.encode("cp932")) <= max_bytes


# PY-CORE-09
from datetime import date, datetime, timedelta, timezone

JST = timezone(timedelta(hours=9), "JST")


def business_date() -> date:
    return datetime.now(JST).date()


def expired(deadline: datetime) -> bool:
    return deadline < datetime.now(timezone.utc)


def created_at() -> str:
    return datetime.now(timezone.utc).isoformat()


# PY-CORE-10
import calendar
from datetime import date


def due_date(start: date, months: int) -> date:
    year, month0 = divmod(start.year * 12 + start.month - 1 + months, 12)
    last_day = calendar.monthrange(year, month0 + 1)[1]
    return date(year, month0 + 1, min(start.day, last_day))


def renewal_dates(start: date, times: int) -> list[date]:
    return [due_date(start, count) for count in range(times + 1)]


# PY-CORE-11
from decimal import ROUND_HALF_UP, Decimal


def discount(amount: int) -> Decimal:
    return amount * Decimal("0.3")


def tax(amount: int) -> int:
    exact = amount * Decimal("0.1")
    return int(exact.quantize(Decimal("1"), rounding=ROUND_HALF_UP))


# PY-CORE-12
def add_line(line: str, lines: list[str] | None = None) -> list[str]:
    lines = [] if lines is None else lines
    lines.append(line)
    return lines


# PY-CORE-13
from collections.abc import Callable
from functools import partial


def price_with(rate: int, price: int) -> int:
    return price * rate


def totals(rates: list[int]) -> list[Callable[[int], int]]:
    return [partial(price_with, rate) for rate in rates]


# PY-SEC-01
import sqlite3

ORDER_BY = {"date": "created", "price": "price"}


def find_orders(db: sqlite3.Connection, customer: str) -> list[tuple[int]]:
    query = "SELECT id FROM orders WHERE customer = ?"
    return db.execute(query, (customer,)).fetchall()


def sort_column(choice: str) -> str:
    return ORDER_BY[choice]


# PY-SEC-02
from pathlib import Path


def read_report(base: Path, name: str) -> str:
    root = base.resolve()
    path = (root / name).resolve()
    if not path.is_relative_to(root):
        raise PermissionError(name)
    return path.read_text(encoding="utf-8")


# PY-SEC-03
import json


def load_cart(data: bytes) -> object:
    return json.loads(data)


def load_filter(text: str) -> object:
    return json.loads(text)


# PY-SEC-04
import subprocess


def count_bytes(name: str) -> str:
    done = subprocess.run(
        ["wc", "-c", "--", name], check=True, timeout=10, stdout=subprocess.PIPE
    )
    return done.stdout.decode()


def count_lines(name: str) -> str:
    done = subprocess.run(
        ["wc", "-l", "--", name], check=True, timeout=10, stdout=subprocess.PIPE
    )
    return done.stdout.decode()


# PY-SEC-05
import subprocess
import urllib.request

WAIT_SECONDS = 2


def run_export(command: list[str]) -> str:
    subprocess.run(command, check=True, timeout=WAIT_SECONDS)
    return "exported"


def read_stock(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=WAIT_SECONDS) as reply:
        return bytes(reply.read())


# PY-SEC-06
import tarfile
from pathlib import Path


def unpack(archive: Path, target: Path) -> None:
    with tarfile.open(archive) as tar:
        tar.extractall(target, filter="data")


# PY-TYPE-01
def stock_label(counts: list[int]) -> str:
    total: int = sum(counts)
    return f"in stock: {total}"


# PY-TYPE-02
import json


def line_total(text: str) -> int:
    line = json.loads(text)
    price, quantity = line["price"], line["quantity"]
    if type(price) is not int or type(quantity) is not int:
        raise ValueError("price and quantity must be whole numbers")
    return price * quantity
