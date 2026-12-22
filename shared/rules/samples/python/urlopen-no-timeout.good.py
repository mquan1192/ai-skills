import urllib.request
from typing import Any
from urllib.request import Request, urlopen

# urlopen(url) waits for ever.
HELP = "call urlopen(url) with a timeout"


def read_rate(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=10) as reply:
        return bytes(reply.read())


def send(url: str, body: bytes) -> bytes:
    return bytes(urlopen(Request(url), body, 10).read())


def call(pool: Any, url: str, options: dict[str, Any]) -> Any:
    urlopen(**options)
    return pool.urlopen(url)


def urlopen_all(urls: list[str]) -> int:
    # A definition is not a call.
    def urlopen(url: str) -> int:
        return len(url)

    return sum(map(urlopen, urls))
