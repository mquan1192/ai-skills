import json
import pathlib

SETTINGS = {"free_limit": 5000}
_local = pathlib.Path(__file__).with_name("settings.json")
if _local.exists():
    SETTINGS.update(json.loads(_local.read_text(encoding="utf-8")))
