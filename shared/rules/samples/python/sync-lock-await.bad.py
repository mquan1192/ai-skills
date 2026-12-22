import asyncio
import threading

stock_lock = threading.Lock()


class Counter:
    def __init__(self) -> None:
        self._lock = threading.Lock()
        self.value = 0

    async def add(self) -> None:
        with self._lock:  # flagged
            old = self.value

            await asyncio.sleep(0)
            self.value = old + 1


async def take(stock: dict[str, int], item: str) -> None:
    with stock_lock:  # flagged
        if stock[item] > 0:
            await asyncio.sleep(0)
            stock[item] -= 1
