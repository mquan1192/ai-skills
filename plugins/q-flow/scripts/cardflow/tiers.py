"""tiers.py - the tier picker of the flow plugin (Q Kit 4.0.0): which model tier and effort a task should run at.

  pick(tier_inputs, label, cfg) -> (tier, effort, reason)

tier_inputs: the five fields of TASK.json "tier_inputs"; a missing field counts as not stated:
  spec_complete   bool  the specification is complete                       (missing = false)
  auto_check      bool  an automatic check proves the result                (missing = false)
  reversible      bool  the change can be undone                            (missing = true: only an explicit false
                                                                              sends the task to rule 3)
  design_open     bool  the design is still open                            (missing = false)
  failed_rounds   int   rounds that already failed, 0 or more               (missing = 0)
label: the task label ("scan", "build" ...), optional; compared without case.
cfg:   the project config (dict, the whole workflow.config.json or None); only tiers.default is read.

Rules, in order; the first rule that matches wins:
  1 failed_rounds >= 2                                          fable  high    (the only way to Fable)
  2 design_open                                                 opus   high
  3 reversible is false                                         opus   high
  4 spec_complete, auto_check and a mechanical label            haiku  low
    (scan, inventory, rename, format)
  5 spec_complete and auto_check                                sonnet medium
  6 anything else                                               tiers.default (opus) medium

check_tier(check_level): a "full" check always runs in a fresh context at opus / high.
The model table (config/models.json, copied to tiers.table = .workflow/models.json) maps a tier alias to a model ID
and the efforts it supports: load_table() reads it, resolve() turns (tier, effort) into (model ID, effort), the
effort lowered to the highest one the model supports. No network: the table is updated with each release.

Bad input raises TierError naming the field (L4). Standard library only, Python 3.8+.
Command line (for a quick look; flow.py task tier <ID> is the entry point of the flow):
  python tiers.py --task <TASK.json> [--config <workflow.config.json>] [--table <models.json>]
"""
import argparse
import datetime
import json
import os
import sys

TIERS = ("fable", "opus", "sonnet", "haiku")
EFFORTS = ("low", "medium", "high", "xhigh", "max")
MECHANICAL_LABELS = ("scan", "inventory", "rename", "format")
BOOL_FIELDS = ("spec_complete", "auto_check", "reversible", "design_open")
FIELDS = BOOL_FIELDS + ("failed_rounds",)
MISSING = {"spec_complete": False, "auto_check": False, "reversible": True, "design_open": False, "failed_rounds": 0}
DEFAULT_TIER = "opus"
FABLE_ROUNDS = 2


class TierError(ValueError):
    """Bad tier input; str() names the field."""


def _inputs(tier_inputs):
    if tier_inputs is None:
        tier_inputs = {}
    if not isinstance(tier_inputs, dict):
        raise TierError("tier_inputs must be an object, got %s" % type(tier_inputs).__name__)
    unknown = sorted(k for k in tier_inputs if k not in FIELDS)
    if unknown:
        raise TierError("tier_inputs.%s is not a field (fields: %s)" % (unknown[0], ", ".join(FIELDS)))
    values = dict(MISSING)
    for key in BOOL_FIELDS:
        if key in tier_inputs and tier_inputs[key] is not None:
            if not isinstance(tier_inputs[key], bool):
                raise TierError("tier_inputs.%s must be true or false, got %r" % (key, tier_inputs[key]))
            values[key] = tier_inputs[key]
    rounds = tier_inputs.get("failed_rounds")
    if rounds is not None:
        if isinstance(rounds, bool) or not isinstance(rounds, int) or rounds < 0:
            raise TierError("tier_inputs.failed_rounds must be a whole number 0 or more, got %r" % (rounds,))
        values["failed_rounds"] = rounds
    return values


def _label(label):
    if label is None:
        return ""
    if not isinstance(label, str):
        raise TierError("label must be text, got %r" % (label,))
    return label.strip().lower()


def default_tier(cfg):
    """tiers.default of the config when it is a known alias, else opus."""
    tiers = cfg.get("tiers") if isinstance(cfg, dict) else None
    value = tiers.get("default") if isinstance(tiers, dict) else None
    if isinstance(value, str) and value.strip().lower() in TIERS:
        return value.strip().lower()
    return DEFAULT_TIER


def pick(tier_inputs, label=None, cfg=None):
    """(tier, effort, reason) for one task; see the module docstring for the rules."""
    v = _inputs(tier_inputs)
    lab = _label(label)
    if v["failed_rounds"] >= FABLE_ROUNDS:
        return "fable", "high", "rule 1: failed %d rounds" % v["failed_rounds"]
    if v["design_open"]:
        return "opus", "high", "rule 2: design still open"
    if not v["reversible"]:
        return "opus", "high", "rule 3: cannot be undone"
    if v["spec_complete"] and v["auto_check"] and lab in MECHANICAL_LABELS:
        return "haiku", "low", "rule 4: complete spec, automatic check, mechanical label '%s'" % lab
    if v["spec_complete"] and v["auto_check"]:
        return "sonnet", "medium", "rule 5: complete spec and automatic check"
    tier = default_tier(cfg)
    missing = [k for k in ("spec_complete", "auto_check") if not v[k]]
    return tier, "medium", "rule 6: default tier (%s)" % ", ".join("no " + k for k in missing)


def check_tier(check_level):
    """Tier and effort of the check step: "full" -> (opus, high) in a fresh context; otherwise None (no rule)."""
    return ("opus", "high") if check_level == "full" else None


# ---------------------------------------------------------------- model table

def load_table(path):
    """{"checked_at": date, "models": {alias: {"id", "efforts"}}} from a models.json; TierError when unusable."""
    try:
        with open(path, "rb") as handle:
            data = json.loads(handle.read().decode("utf-8-sig"))
    except (OSError, ValueError) as exc:
        raise TierError("model table %s: cannot read (%s)" % (os.path.basename(path), exc.__class__.__name__))
    return check_table(data)


def check_table(data):
    if not isinstance(data, dict):
        raise TierError("model table must be a JSON object")
    try:
        checked = datetime.datetime.strptime(str(data.get("checked_at")), "%Y-%m-%d").date()
    except ValueError:
        raise TierError("model table checked_at must be YYYY-MM-DD, got %r" % (data.get("checked_at"),))
    rows = data.get("models")
    if not isinstance(rows, list) or not rows:
        raise TierError("model table models must be a non-empty list")
    models = {}
    for n, row in enumerate(rows):
        where = "models[%d]" % n
        if not isinstance(row, dict):
            raise TierError("model table %s must be an object" % where)
        alias, model_id, efforts = row.get("alias"), row.get("id"), row.get("efforts")
        if alias not in TIERS:
            raise TierError("model table %s.alias must be one of %s, got %r" % (where, ", ".join(TIERS), alias))
        if alias in models:
            raise TierError("model table %s.alias %s is listed twice" % (where, alias))
        if not isinstance(model_id, str) or not model_id.strip():
            raise TierError("model table %s.id must be a model ID" % where)
        if not isinstance(efforts, list) or not efforts or any(e not in EFFORTS for e in efforts):
            raise TierError("model table %s.efforts must list some of %s" % (where, ", ".join(EFFORTS)))
        models[alias] = {"id": model_id.strip(), "efforts": [e for e in EFFORTS if e in efforts]}
    missing = [t for t in TIERS if t not in models]
    if missing:
        raise TierError("model table has no row for %s" % ", ".join(missing))
    return {"checked_at": checked, "models": models}


def resolve(tier, effort, table):
    """(model ID, effort) for a tier: the effort lowered to the highest one the model supports (the lowest supported
    one when none is lower)."""
    row = table["models"].get(tier)
    if row is None:
        raise TierError("model table has no row for %s" % tier)
    if effort not in EFFORTS:
        raise TierError("effort must be one of %s, got %r" % (", ".join(EFFORTS), effort))
    ok = [e for e in row["efforts"] if EFFORTS.index(e) <= EFFORTS.index(effort)]
    return row["id"], (ok[-1] if ok else row["efforts"][0])


def describe(task, cfg=None, table=None):
    """One line for a TASK.json object: tier, effort, model (when a table is given) and the reason."""
    if not isinstance(task, dict):
        raise TierError("TASK.json must be an object")
    tier, effort, reason = pick(task.get("tier_inputs"), task.get("label"), cfg)
    if table is not None:
        model, effort = resolve(tier, effort, table)
        return "tier %s - effort %s - model %s - %s" % (tier, effort, model, reason)
    return "tier %s - effort %s - %s" % (tier, effort, reason)


def _read(path, what):
    try:
        with open(path, "rb") as handle:
            return json.loads(handle.read().decode("utf-8-sig"))
    except (OSError, ValueError) as exc:
        raise TierError("%s %s: cannot read (%s)" % (what, os.path.basename(path), exc.__class__.__name__))


def main(argv=None):
    p = argparse.ArgumentParser(description="tier picker: tier and effort of one task")
    p.add_argument("--task", required=True, help="TASK.json of the task")
    p.add_argument("--config", help="workflow.config.json (tiers.default)")
    p.add_argument("--table", help="models.json (adds the model ID)")
    args = p.parse_args(argv)
    try:
        cfg = _read(args.config, "config") if args.config else None
        table = load_table(args.table) if args.table else None
        print(describe(_read(args.task, "task"), cfg, table))
    except TierError as exc:
        print("tier: REFUSED - %s" % exc)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
