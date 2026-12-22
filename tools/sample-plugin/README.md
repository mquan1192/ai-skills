# probe: sample plugin (not released)

Test bed for the plugin mechanics: a SessionStart hook in plain sh (`hooks/probe.sh`), a model-invoked skill
(`probe-hello`) and a manual-only skill (`probe-manual`). The tests of `qdev evals` measure and install it; it has no
installer of its own (the tests give `qdev evals smoke-run` a small stand-in for `q`).

Try it in a throw-away project folder:

1. Make the folder `.probe` in it: without that folder the hook stays silent.
2. In the project: `claude --plugin-dir <repo>/tools/sample-plugin`, then `/probe-hello`.
3. The SessionStart hook writes `.probe/hook-runs.log` and adds one short line to the context once per session.
