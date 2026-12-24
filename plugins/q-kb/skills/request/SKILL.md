---
name: request
description: "Gửi yêu cầu cập nhật KB cho người quản lý KB thay vì tự sửa KB. Dùng ở chế độ nhóm khi có thông tin mới, trang KB đã cũ hoặc có nguồn mới. | Send a KB update request to the KB manager instead of editing the KB. Use in team mode for new facts, out-of-date pages or new sources. | ナレッジ更新依頼"
argument-hint: "<project>/<part> <what to add or fix> | sync <project>/<part>"
disable-model-invocation: true
allowed-tools: Read, Glob
metadata:
  tier: typed
---

# q-kb:request

For team mode: one KB manager writes the KB; everyone else sends a request file. Never edit KB pages here.

## 0. Config

`kb.config.json` at the project root. Keys: `mode`, `language`, `requests_folder` (default `.qkb/work/requests`),
`request_prefixes`, `policy_file`, `issue_id_patterns`, `source_labels`.

- `mode` is `solo` → there is no manager: say that the `update` skill of the `q-kb` plugin writes the KB directly, and offer to run it; stop.
- This checkout is the manager's (`.qkb/local/kb-manager.json` exists) → say that the `update` skill can handle it right
  away; write the request only if the user still wants one.

## 1. Policy check first

Default rules (`.qkb/engine/templates/kb-policy.default.md`): no credentials (write `[MASKED]`), no personal data, no
content of one project copied into another. Then `policy_file`. A forbidden finding → write no request; tell the user
what and where, without repeating the value.

## 2. Write the request

File `<requests_folder>/<prefix>YYYYMMDD-HHMM-<short-topic>.md`, `<prefix>` = first entry of `request_prefixes`.
Check the folder first so the name is new. Template: `.qkb/engine/templates/request.md`.
Write only this one file (Write is not pre-approved: Claude Code asks the user before it is saved).

- Content = only facts the user stated or you verified, one per line, each with a source label (when `source_labels`
  is true, the default):
  - `[USER]` the user's words, verbatim + date;
  - `[CODE]` `path:line` (root-relative) + version; you read it;
  - `[DOC]` document name + section / page;
  - `[INFER]` basis, confidence high or medium, who must confirm. Low confidence → do not send it.
- Issue IDs: when the content defines, closes or changes an issue, give its ID in the form of `issue_id_patterns`
  (`new` for a new one). One line per issue: `**<ID>** · Status: <…> · Affects: <files> · Source: <ref>`.
- `sync <project>/<part>` = new or changed raw sources → type `sync-sources`, list the paths.
- Type `improvement` = an idea to change how the KB is run: problem, proposal, gain, cost. Never applied directly.

## 3. Tell the user

In `language` (`auto` = the user's language): the request ID and its main content; the KB changes only after the KB
manager publishes a new version. Then go on with the current task using the current KB.
