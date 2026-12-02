"""String tables for fixed text (hook lines, installer messages, reminders).

Each table is ``<dir>/<code>.json``: a flat JSON object ``{"key": "text with {name} fields"}``.
Lookup order for a key: the chosen language -> ``vi`` -> ``en`` -> ``ja``; a key missing everywhere
returns the key itself, so a missing line never breaks a hook. Several folders can be given
(the plugin's own ``i18n/`` first, then the shared one); the first folder that has the key in the
current language wins before falling back to the next language.

``vi`` and ``en`` must hold every key (``missing_keys`` is used by the tests); ``ja`` is optional.
Standard library only, Python 3.8+.
"""
import json
import os
import re

FALLBACK = ("vi", "en", "ja")
REQUIRED = ("vi", "en")
_CODE = re.compile(r"^[a-z]{2}$")


def _read_table(path):
    try:
        with open(path, "rb") as handle:
            data = json.loads(handle.read().decode("utf-8-sig"))
    except (OSError, ValueError):
        return {}
    if not isinstance(data, dict):
        return {}
    return dict((k, v) for k, v in data.items() if isinstance(k, str) and isinstance(v, str))


def order(language):
    """Languages to try, in order, without repeats."""
    seq = []
    if language and _CODE.match(language):
        seq.append(language)
    for code in FALLBACK:
        if code not in seq:
            seq.append(code)
    return seq


class Strings(object):
    def __init__(self, folders, language):
        if isinstance(folders, str):
            folders = [folders]
        self.folders = [f for f in folders if f]
        self.language = language
        self.order = order(language)
        self._tables = {}

    def table(self, folder, code):
        key = (folder, code)
        if key not in self._tables:
            self._tables[key] = _read_table(os.path.join(folder, code + ".json"))
        return self._tables[key]

    def lookup(self, key):
        """(text, language) of the first table that holds key; (key, None) when none does."""
        for code in self.order:
            for folder in self.folders:
                text = self.table(folder, code).get(key)
                if text is not None:
                    return text, code
        return key, None

    def t(self, key, **fields):
        text = self.lookup(key)[0]
        if not fields:
            return text
        try:
            return text.format(**fields)
        except (KeyError, IndexError, ValueError):
            return text


def missing_keys(folder, required=REQUIRED):
    """{code: sorted list of keys present in some table of folder but absent from <code>.json}."""
    tables = {}
    for name in sorted(os.listdir(folder)):
        if name.endswith(".json") and _CODE.match(name[:-5]):
            tables[name[:-5]] = _read_table(os.path.join(folder, name))
    every = set()
    for data in tables.values():
        every.update(data)
    result = {}
    for code in required:
        result[code] = sorted(every - set(tables.get(code, {})))
    return result


def field_mismatch(folder):
    """[(code, key)] where a table uses other {fields} than the vi table for the same key."""
    pattern = re.compile(r"{(\w+)}")
    base = _read_table(os.path.join(folder, "vi.json"))
    bad = []
    for name in sorted(os.listdir(folder)):
        code = name[:-5]
        if not name.endswith(".json") or code == "vi" or not _CODE.match(code):
            continue
        for key, text in _read_table(os.path.join(folder, name)).items():
            if key in base and set(pattern.findall(text)) != set(pattern.findall(base[key])):
                bad.append((code, key))
    return bad
