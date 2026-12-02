# probe: sample plugin (not released)

Test bed for the plugin mechanics before the real plugins are filled in: the shared hook wrapper
(`hooks/run-hook.sh`), the shared installer core (`setup/install.py` on `lib/aiskills`), a model-invoked skill
(`probe-hello`) and a manual-only skill (`probe-manual`). `lib/aiskills/` and `hooks/run-hook.sh` are copies
made by `tools/sync_shared.py`; edit them in `shared/`.

Try it in a throw-away project folder:

1. `python tools/sample-plugin/setup/install.py --target <folder>` (dry run), then add `--apply` (and `--allow`
   to add the permission line for the engine script).
2. In `<folder>`: `claude --plugin-dir <repo>/tools/sample-plugin`, then `/probe-hello` or `/probe-hello engine`.
3. The SessionStart hook writes `.probe/hook-runs.log` and adds one short line to the context once per session.
