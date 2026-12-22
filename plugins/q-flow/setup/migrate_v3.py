"""migrate_v3.py - move a flow config (workflow.config.json) from schema 2 to schema 3 (Q Kit 4.0.0).

Used by install.py (normal install and --migrate-only). Schema 1 keys are first moved by install.map_legacy;
map_v3 then applies the table below. Pure functions on dicts; no file access except migrate_file().

  mode "team"                                   -> "multi"
  team.roles.<ROLE>.writes                      -> write_set_templates.<role> (role name in lower case)
  team.roles.<ROLE>.session_title / session_id / model, team.session_map_file, models.*      dropped
  team.stale.sent_minutes                       dropped
  team.stale.accepted_hours                     -> tasks.lease_minutes = hours x 60
  team.report.max_waiting_items                 -> report.max_waiting_items
  team.report.batch_minute / from / to, team.sprint.*, team.docs.publish_windows            dropped
  team.steplog.*                                -> steplog.*
  team.limits, team.policy_file, team.shared_paths, team.shared_paths_except                -> top level, same name
  donewatch.enabled                             kept
  any other key                                 kept as it is, listed as unknown (WARN unknown key)

A value already at the new place is never overwritten; the old value is then listed as dropped.
Standard library only, Python 3.8+.
"""
import copy
import datetime
import json
import os
import shutil

SCHEMA = 3
MODES = ("solo", "multi")
MODE_ALIASES = {"team": "multi"}
ROLE_DROP = ("session_title", "session_id", "model")
TEAM_UP = ("limits", "policy_file", "shared_paths", "shared_paths_except")
TEAM_DROP = ("session_map_file", "sprint")
REPORT_DROP = ("batch_minute", "from", "to")
# top-level keys of schema 3 (config/workflow.config.example.json); anything else is "unknown"
KNOWN_TOP = (
    "_note", "schema", "mode", "language", "approver", "project_name", "paths", "zones", "solo", "gate", "release",
    "protected_paths", "context", "clearguard", "preload", "usage", "trash", "daily", "outscan", "turnlog",
    "donewatch", "integrations", "environment", "tasks", "tiers", "autonomy", "report", "limits", "policy_file",
    "shared_paths", "shared_paths_except", "write_set_templates", "api", "steplog",
)


def short(value):
    text = json.dumps(value, ensure_ascii=False)
    return text if len(text) <= 40 else text[:39] + "…"


def norm_mode(value):
    """'team' -> 'multi'; solo / multi unchanged; anything else None."""
    value = MODE_ALIASES.get(value, value)
    return value if value in MODES else None


def _obj(data, key):
    """data[key] as a dict, created when missing; None when it holds something else."""
    if key not in data:
        data[key] = {}
    return data[key] if isinstance(data[key], dict) else None


def _put(data, path, value, old, moved, dropped):
    """Set data[a][b]... = value unless a value is already there; record the move or the drop."""
    node = data
    for key in path[:-1]:
        node = _obj(node, key)
        if node is None:
            dropped.append((old, short(value)))
            return
    if path[-1] in node:
        dropped.append((old, short(value)))
    else:
        node[path[-1]] = copy.deepcopy(value)
        moved.append((old, ".".join(path), short(value)))


def map_v3(data):
    """Move schema 2 keys of data (a dict, changed in place) to schema 3.
    Returns (moved [(old, new, value)], dropped [(old, value)], unknown [key])."""
    moved, dropped, unknown = [], [], []
    mode = data.get("mode")
    if mode in MODE_ALIASES:
        data["mode"] = MODE_ALIASES[mode]
        moved.append(("mode", "mode", data["mode"]))
    if "models" in data:
        dropped.append(("models", short(data.pop("models"))))
    team = data.pop("team", None)
    if team is not None and not isinstance(team, dict):
        dropped.append(("team", short(team)))
        team = None
    leftover = {}
    for key, value in (team or {}).items():
        old = "team." + key
        if key == "roles" and isinstance(value, dict):
            rest = {}
            for role, spec in value.items():
                if not isinstance(spec, dict):
                    rest[role] = spec
                    continue
                spec = dict(spec)
                for sub in ROLE_DROP:
                    if sub in spec:
                        dropped.append(("%s.%s.%s" % (old, role, sub), short(spec.pop(sub))))
                if "writes" in spec:
                    _put(data, ("write_set_templates", role.lower()), spec.pop("writes"),
                         "%s.%s.writes" % (old, role), moved, dropped)
                if spec:
                    rest[role] = spec
            if rest:
                leftover["roles"] = rest
        elif key in TEAM_DROP:
            dropped.append((old, short(value)))
        elif key == "stale" and isinstance(value, dict):
            for sub, v in value.items():
                if sub == "accepted_hours" and isinstance(v, (int, float)) and not isinstance(v, bool) and v > 0:
                    _put(data, ("tasks", "lease_minutes"), int(round(v * 60)), old + "." + sub, moved, dropped)
                else:
                    dropped.append((old + "." + sub, short(v)))
        elif key == "report" and isinstance(value, dict):
            for sub, v in value.items():
                if sub == "max_waiting_items":
                    _put(data, ("report", sub), v, old + "." + sub, moved, dropped)
                elif sub in REPORT_DROP:
                    dropped.append((old + "." + sub, short(v)))
                else:
                    leftover.setdefault("report", {})[sub] = v
        elif key == "docs" and isinstance(value, dict):
            for sub, v in value.items():
                if sub == "publish_windows":
                    dropped.append((old + "." + sub, short(v)))
                else:
                    leftover.setdefault("docs", {})[sub] = v
        elif key == "steplog" and isinstance(value, dict):
            for sub, v in value.items():
                _put(data, ("steplog", sub), v, old + "." + sub, moved, dropped)
        elif key in TEAM_UP:
            _put(data, (key,), value, old, moved, dropped)
        else:
            leftover[key] = value
    if leftover:
        data["team"] = leftover
        unknown += ["team." + k for k in sorted(leftover)]
    unknown += [k for k in data if k not in KNOWN_TOP and k != "team"]
    data["schema"] = SCHEMA
    return moved, dropped, unknown


def stamp():
    return datetime.datetime.now().strftime("%Y%m%d-%H%M%S")


def backup_file(path, backup_dir):
    """Copy path byte for byte into backup_dir (created); returns the copy's path."""
    os.makedirs(backup_dir, exist_ok=True)
    dest = os.path.join(backup_dir, os.path.basename(path))
    shutil.copyfile(path, dest)
    return dest


def dump(data):
    """The JSON text the installer writes (2-space indent, UTF-8, final newline)."""
    return json.dumps(data, ensure_ascii=False, indent=2) + "\n"
