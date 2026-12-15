"""Pick the command that starts Python, to write into the project's hooks, permissions and config.

Standard library only, no network.

Why: each machine starts Python under another name.
- Windows (python.org build): `python` or `py -3`; `python3` is often a shortcut that opens the Microsoft Store.
- macOS / Linux: usually only `python3`; `python` is missing, or Python 2 on old machines.
A hook command that hard-codes `python` therefore breaks on macOS / Linux. The installer tries each command and
writes the one that works.

Order: the command already used in the project (so machines in a team do not keep switching it) ->
$AI_SKILLS_PYTHON (an absolute path to an existing file, for example the Python of a -portable zip; the same
variable run-hook.sh tries first) -> python -> python3 -> py -3. A command is accepted when it really runs, has the minimum version and, when asked, SQLite FTS5.
The user can name another command with --python (for example the python of a venv); backslashes become slashes.

Messages: pass an ``aiskills.i18n.Strings`` as ``strings`` to get them in the user's language (keys
``launcher.*`` in the core string tables); without it they are in English.
"""
import json
import os
import re
import shutil
import subprocess

CANDIDATES = ("python", "python3", "py -3")
_TOKEN = re.compile(r'"([^"]*)"|(\S+)')
_UNSAFE = re.compile(r"[;|&<>`$\r\n'\"%!]")
_PARENS = re.compile(r"[()]")     # allowed only in an existing file path, which normalize puts in quotes
_PREFIX = re.compile(r"^(.+?)\s+-(?:I -S|E -s -B)(?=\s)")
_PROBE = ("import sys,json\n"
          "fts=False\n"
          "try:\n"
          " import sqlite3\n"
          " c=sqlite3.connect(':memory:');c.execute('CREATE VIRTUAL TABLE t USING fts5(x)');c.close();fts=True\n"
          "except Exception:\n"
          " pass\n"
          "print(json.dumps({'version':list(sys.version_info[:3]),'fts5':fts,'executable':sys.executable}))\n")


# English text of the messages; the same keys are in the core string tables (aiskills/i18n/*.json).
MESSAGES = {
    "launcher.empty": "the Python command is empty",
    "launcher.unsafe": "the Python command has characters that cannot be used in a hook command: {command}",
    "launcher.not_running": "does not run",
    "launcher.too_old": "is Python {found}, needs {need} or later",
    "launcher.no_fts5": "SQLite has no FTS5",
    "launcher.none_to_try": "no command to try",
    "launcher.none_usable": "no usable Python: {tried}",
}


def text(key, strings=None, **fields):
    """Message of key in the language of strings (aiskills.i18n.Strings), else in English."""
    if strings is not None:
        found, code = strings.lookup(key)
        if code is not None:
            try:
                return found.format(**fields)
            except (KeyError, IndexError, ValueError):
                return found
    return MESSAGES[key].format(**fields)


class LauncherError(Exception):
    """Error with a message key; str() is English, message(strings) is in the user's language."""

    def __init__(self, key, strings=None, **fields):
        self.key = key
        self.fields = fields
        Exception.__init__(self, text(key, strings, **fields))

    def message(self, strings=None):
        return text(self.key, strings, **self.fields)


def tokens(command):
    """['py', '-3'] for 'py -3'; a double-quoted part is one token (a path with spaces), on every OS."""
    return [a or b for a, b in _TOKEN.findall(command or "")]


def normalize(command, strings=None):
    """Launcher text as it is written into a hook command: trimmed; an existing file path with spaces or
    parentheses gets quotes ("C:/Program Files (x86)/.../python.exe"). Parentheses outside such a quoted path,
    and the characters of _UNSAFE anywhere, are refused."""
    command = (command or "").strip()
    if not command:
        raise LauncherError("launcher.empty", strings)
    if _UNSAFE.search(command):
        raise LauncherError("launcher.unsafe", strings, command=command)
    quoted = (" " in command or _PARENS.search(command)) and os.path.isfile(command)
    if _PARENS.search(command) and not quoted:
        raise LauncherError("launcher.unsafe", strings, command=command)
    if quoted:
        command = '"%s"' % command
    return command.replace("\\", "/")      # hooks run through sh / Git Bash, where a bare backslash is dropped


def launcher_of(command):
    """Launcher part of a command written by a bundle ('python3' in 'python3 -I -S -c ...'), or None."""
    m = _PREFIX.match(command or "")
    return m.group(1).strip() if m else None


def swap(command, launcher):
    """The same command with its launcher part replaced; unchanged when it has no launcher part."""
    old = _PREFIX.match(command or "")
    return launcher + command[old.end(1):] if old else command


def _on_path(folder):
    """True when folder is one of the PATH folders (the current folder counts only when PATH names it)."""
    want = os.path.normcase(os.path.abspath(folder))
    return any(os.path.normcase(os.path.abspath(d)) == want
               for d in os.environ.get("PATH", "").split(os.pathsep) if d)


def find_exe(name, user_path=False):
    """Absolute path of the program to run, or None.
    An absolute path must be a file. A relative path (it has a folder part) is used only when the user typed it
    (user_path, for example --python), never when it comes from a file of the project. A bare name is looked up in
    PATH only: a program that shutil.which finds in the current folder (Windows) is refused unless PATH has that
    folder."""
    if not name:
        return None
    if os.path.isabs(name):
        return name if os.path.isfile(name) else None
    if "/" in name or "\\" in name:
        return os.path.abspath(name) if user_path and os.path.isfile(name) else None
    found = shutil.which(name)
    if not found:
        return None
    found = os.path.abspath(found)
    return found if _on_path(os.path.dirname(found)) else None


def probe(command, timeout=20, user_path=False):
    """{'version': [3, 14, 0], 'fts5': bool, 'executable': path} when the launcher really runs Python, else None.
    A name that is missing, a Microsoft Store shortcut, Python 2 and a launcher that hangs all give None.
    The program is found with find_exe: a relative path runs only with user_path (a command the user typed)."""
    parts = tokens(command)
    if not parts:
        return None
    exe = find_exe(parts[0], user_path)
    if not exe:
        return None
    try:
        r = subprocess.run([exe] + parts[1:] + ["-I", "-S", "-c", _PROBE], capture_output=True, timeout=timeout,
                           stdin=subprocess.DEVNULL)
        info = json.loads(r.stdout.decode("utf-8", "replace").strip().splitlines()[-1]) if r.returncode == 0 else None
    except (OSError, ValueError, IndexError, subprocess.SubprocessError):
        return None
    ok = isinstance(info, dict) and isinstance(info.get("version"), list) and len(info["version"]) == 3
    return info if ok else None


def reason(info, minimum, need_fts5, strings=None):
    """None when the probed interpreter is usable, else a short reason in the language of strings."""
    if info is None:
        return text("launcher.not_running", strings)
    if tuple(info["version"][:2]) < tuple(minimum):
        return text("launcher.too_old", strings, found="%d.%d" % tuple(info["version"][:2]),
                    need="%d.%d" % tuple(minimum[:2]))
    if need_fts5 and not info.get("fts5"):
        return text("launcher.no_fts5", strings)
    return None


_QUOTED = re.compile(r'^"([^"]+)"$')


def recorded(command):
    """A launcher read back from the project, as choose may try it, or None when it is refused.
    The quoted path that normalize wrote ("C:/Program Files (x86)/.../python.exe") is accepted again when inside
    the quotes is an absolute path of an existing file with no character of _UNSAFE. Any other value is accepted
    only without the characters of _UNSAFE and without parentheses."""
    command = (command or "").strip()
    m = _QUOTED.match(command)
    if m:
        inner = m.group(1)
        if _UNSAFE.search(inner) or not os.path.isabs(inner) or not os.path.isfile(inner):
            return None
        return normalize(inner)
    if not command or _UNSAFE.search(command) or _PARENS.search(command):
        return None
    return command


ENV = "AI_SKILLS_PYTHON"


def from_env():
    """$AI_SKILLS_PYTHON as a launcher, or None: only an absolute path of an existing file is taken."""
    value = (os.environ.get(ENV) or "").strip()
    if not value or not os.path.isabs(value) or not os.path.isfile(value):
        return None
    try:
        return normalize(value)
    except LauncherError:
        return None


def choose(minimum, need_fts5=False, explicit=None, existing=(), candidates=None, probe_fn=None, strings=None):
    """(launcher, info, tried). explicit (from --python) is used alone; otherwise the first usable of
    existing + candidates. tried = [(launcher, reason)] of the ones refused. Raises LauncherError when none works."""
    if probe_fn is None:
        # only the command the user typed (--python) may be a relative path; values read from files may not
        probe_fn = (lambda c: probe(c, user_path=True)) if explicit else probe
    order = [normalize(explicit, strings)] if explicit else []
    env = from_env()
    for c in ([] if explicit else list(existing) + ([env] if env else []) + list(candidates or CANDIDATES)):
        c = recorded(c)
        if c and c not in order:
            order.append(c)
    tried = []
    for c in order:
        info = probe_fn(c)
        why = reason(info, minimum, need_fts5, strings)
        if why is None:
            return c, info, tried
        tried.append((c, why))
    if not tried:
        raise LauncherError("launcher.none_to_try", strings)
    raise LauncherError("launcher.none_usable", strings, tried="; ".join("`%s` %s" % t for t in tried))


def has_modules(command, names, timeout=30):
    """True when the launcher can find every named package (site-packages on, as the engine runs it: -E -s)."""
    parts = tokens(command)
    exe = parts and (shutil.which(parts[0]) or (parts[0] if os.path.isfile(parts[0]) else None))
    if not exe:
        return False
    code = "import importlib.util as u,sys;sys.exit(0 if all(u.find_spec(n) for n in sys.argv[1:]) else 1)"
    try:
        return subprocess.run([exe] + parts[1:] + ["-E", "-s", "-c", code] + list(names), capture_output=True,
                              timeout=timeout, stdin=subprocess.DEVNULL).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


def used_in(settings, scripts):
    """Launchers of the hook commands in a settings dict that name one of scripts, in order, no repeats."""
    found = []
    hooks = settings.get("hooks") if isinstance(settings, dict) else None
    for groups in (hooks.values() if isinstance(hooks, dict) else ()):
        for g in groups if isinstance(groups, list) else ():
            for h in (g.get("hooks") if isinstance(g, dict) else None) or ():
                cmd = str(h.get("command", "")) if isinstance(h, dict) else ""
                if any(s in cmd for s in scripts):
                    name = launcher_of(cmd)
                    if name and name not in found:
                        found.append(name)
    return found
