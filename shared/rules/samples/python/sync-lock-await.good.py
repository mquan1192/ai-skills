import asyncio
import contextlib
import threading

stock_lock = asyncio.Lock()
count_lock = threading.Lock()
# with count_lock: await asyncio.sleep(0) would block the loop.
HELP = "with count_lock: await"


async def take(stock: dict[str, int], item: str) -> None:
    async with stock_lock:
        if stock[item] > 0:
            await asyncio.sleep(0)
            stock[item] -= 1


async def add(counts: dict[str, int], item: str) -> None:
    with count_lock:
        counts[item] = counts.get(item, 0) + 1
    await asyncio.sleep(0)


async def add_later(counts: dict[str, int], item: str) -> None:
    with count_lock:

        # The word await in a comment is not a finding.
        counts[item] = 0

    await add(counts, item)


async def tick(clock: contextlib.AbstractContextManager[None]) -> None:
    with clock:
        await asyncio.sleep(0)
