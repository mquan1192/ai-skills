Checked with Python 3.13.18, ruff 0.16.9 and mypy 2.3.1 on Linux, 2026-12-22.

# Python: ten faults with Bad / Good pairs

A code such as `PY-CORE-12` names a rule of the pack: `q code rules python --code PY-CORE-12` prints it. "Found by" names the lint rule that reports the fault; `read` means that only a reader finds it. A project rule wins over this file.

## Contents

1 default argument · 2 lost task · 3 `gather` after an error · 4 blocked event loop · 5 unchecked function body · 6 closure in a loop · 7 time without a zone · 8 money from a float · 9 path from outside · 10 `zip` of unequal lengths

## Pairs

### 1. `PY-CORE-12`: a default argument is made once, not at each call

```python
# Bad: every call without `rows` appends to the same list
def add(row, rows=[]):
    rows.append(row)
    return rows
```

```python
# Good
def add(row, rows=None):
    rows = [] if rows is None else rows
    rows.append(row)
    return rows
```

The same holds for a dataclass field: `field(default_factory=list)`. Found by: ruff `B006`.

### 2. `PY-ASYNC-02`: a task that nobody holds can vanish, and its error is never seen

```python
# Bad
import asyncio

async def save(order, send):
    asyncio.create_task(send(order))
```

```python
# Good: the block ends only when the task has ended, and its error is raised here
import asyncio

async def save(order, send):
    async with asyncio.TaskGroup() as tasks:
        tasks.create_task(send(order))
```

The caller gets an `ExceptionGroup`. Before 3.11, keep the task in a variable and await it. Found by: ruff `RUF006`.

### 3. `PY-ASYNC-03`: after an error, `gather` leaves the other calls running

```python
# Bad: when reserve() fails, charge() still finishes
import asyncio

async def place(reserve, charge):
    await asyncio.gather(reserve(), charge())
```

```python
# Good: the first error cancels the other call and waits for it
import asyncio

async def place(reserve, charge):
    async with asyncio.TaskGroup() as tasks:
        tasks.create_task(reserve())
        tasks.create_task(charge())
```

The caller now catches an `ExceptionGroup` (`except*`). A cancel does not undo work that is already done. Found by: read.

### 4. `PY-ASYNC-01`: one blocking call stops every coroutine

```python
# Bad
import time

async def poll(read):
    while not read():
        time.sleep(1)
```

```python
# Good: the async sleep, and a thread for a call that has no async form
import asyncio

async def poll(read):
    while not await asyncio.to_thread(read):
        await asyncio.sleep(1)
```

Found by: ruff `ASYNC251` (sleep), `ASYNC210` (HTTP); a blocking driver call needs a reader.

### 5. `PY-TYPE-01`: "no issues" from mypy says nothing about a function without annotations

```python
# Bad: mypy passes this file; every call raises TypeError
def size_label(rows):
    return "rows: " + len(rows)
```

```python
# Good: mypy reads the body of an annotated function
def size_label(rows: list[str]) -> str:
    return "rows: " + str(len(rows))
```

To look inside old code without a change of the settings: `mypy --check-untyped-defs`. Found by: mypy `no-untyped-def`, when that check is on.

### 6. `PY-CORE-13`: a function made in a loop sees the last value

```python
# Bad: both functions return the price at 20 percent
def rules():
    return [lambda price: price * (100 + rate) // 100 for rate in (10, 20)]
```

```python
# Good
def rules():
    return [lambda price, rate=rate: price * (100 + rate) // 100 for rate in (10, 20)]
```

Found by: ruff `B023`.

### 7. `PY-CORE-09`: the current time without a zone belongs to the server

```python
# Bad: the date depends on the machine; comparing with a zoned time raises TypeError
from datetime import datetime

def order_date():
    return datetime.now().date()
```

```python
# Good: the business zone is stated
from datetime import datetime
from zoneinfo import ZoneInfo

def order_date():
    return datetime.now(ZoneInfo("Asia/Tokyo")).date()
```

On Windows `ZoneInfo` needs the `tzdata` package: ask first when the project lacks it. Found by: ruff `DTZ005`, `DTZ003`.

### 8. `PY-CORE-11`: a `Decimal` made from a float keeps the error of the float

```python
# Bad: False, because Decimal(0.1) is 0.1000000000000000055…
from decimal import Decimal

def is_ten_percent(rate=0.1):
    return Decimal(rate) == Decimal("0.1")
```

```python
# Good: the text goes straight into Decimal
from decimal import Decimal

def is_ten_percent(rate="0.1"):
    return Decimal(rate) == Decimal("0.1")
```

Found by: ruff `RUF032` for a float literal; a float variable needs a reader.

### 9. `PY-SEC-02`: an absolute path or `..` from outside leaves the folder

```python
# Bad: name "/etc/passwd" replaces base
import os

def report_path(base, name):
    return os.path.join(base, name)
```

```python
# Good
from pathlib import Path

def report_path(base, name):
    root = Path(base).resolve()
    path = (root / name).resolve()
    if not path.is_relative_to(root):
        raise ValueError("path outside the report folder")
    return path
```

Found by: read.

### 10. `PY-CORE-01`: `zip` drops the extra items without a word

```python
# Bad: with three codes and two prices the third code is lost
def price_list(codes, prices):
    return dict(zip(codes, prices))
```

```python
# Good: ValueError when the lengths differ
def price_list(codes, prices):
    return dict(zip(codes, prices, strict=True))
```

`strict` needs 3.10. Found by: ruff `B905`.
