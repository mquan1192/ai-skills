import urllib.request
from urllib.request import urlopen


def read_rate(url: str) -> bytes:
    with urllib.request.urlopen(url) as reply:  # flagged
        return bytes(reply.read())


def read_page(url: str) -> bytes:
    return bytes(urlopen(url).read())  # flagged
