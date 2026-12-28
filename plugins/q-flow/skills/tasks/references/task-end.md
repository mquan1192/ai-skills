# Tasks: more commands

Commands that `protocol.md` has no room for. Flags of the other commands, states, lease and stop orders:
`protocol.md`.

## 1. Commands

| Command | Does | Refused when |
|---|---|---|
| `token <ID> --worker <label>` | Prints the `TOKEN` again (read only) | Nobody holds the task; it is `DONE`; the label is not the holder's |

## 2. Notes

- Token: a session that lost its token gets it again with `task token`. The token is stored in `CLAIM.json` in plain
  text, so `--worker` is the name a session gives, not a proof of who it is.
