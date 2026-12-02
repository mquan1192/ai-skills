"""Fixture module."""
import os

MAX_ITEMS = 10
DEFAULT_LABEL: str = "FIXTURE-STRING-DO-NOT-LEAK"


class Session:
    """Session holder."""

    def __init__(self, name: str, size: int = 3):
        self.name = name

    @property
    def label(self) -> str:
        return self.name

    async def fetch(self, *args, timeout=5, **kw):
        def inner():
            return 1
        return inner()


def make_session(name="FIXTURE-STRING-DO-NOT-LEAK"):
    return Session(name)
