Tiếng Việt · [English](UPGRADING.en.md)

# Nâng cấp Q Kit (trước là ai-skills)

Trang này chỉ cách lên bản mới nhất từ bản đang dùng, sao cho mỗi skill và mỗi hook chỉ còn một bản trong dự án. Đang dùng 2.1.0 đến 2.4.0, 3.0.1 hoặc 3.1.0: chỉ cần mục "Lên 4.0.0" ngay dưới đây. Bản cũ hơn: tìm dòng của bạn ở bảng 1, làm theo mục mà dòng đó chỉ, rồi làm mục 6 "Sau khi nâng".

Từ 2.2.0, cả bộ có một số phiên bản chung: mọi gói mang cùng số với bộ (ví dụ `kb` 2.2.1, `flow` 2.2.1). Số này ghi ở `metadata.version` của `.claude-plugin/marketplace.json` và trên tên zip của bản phát hành.

## Lên 4.0.0

Nâng thẳng lên 4.0.0 được từ ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 và từ Q Kit 3.0.1, 3.1.0; dự án chưa có gì thì cài mới. Bản 1, 2.0.x và 3.0.0 bị từ chối (mã thoát 1, chưa ghi gì): lên 3.0.1 trước bằng bộ cài của bản 3.0.1.

Bộ cài 4.0.0 là một chương trình Python, `tools/install/qkit_setup.py`, cùng một lệnh trên Windows và Linux (Python 3.8 trở lên, chỉ thư viện chuẩn, không gọi mạng). Bốn script PowerShell của 3.1.0 (`upgrade.ps1`, `install-i3.ps1`, `rollback-i3.ps1`, `i3-lib.ps1`) đã bỏ. Chi tiết từng lệnh và từng kiểu cài: `tools/install/README.md`.

Thay đổi lớn nhất cho người dùng `q-flow`: skill `team` và `lead` được thay bằng một skill `tasks`, chế độ `team` đổi tên thành `multi`, và cấu hình lên lược đồ 3. Bộ cài chuyển cấu hình giúp (mục "Chuyển cấu hình `q-flow` lên lược đồ 3"). Ai chỉ dùng `q-write`, `q-design`: tên skill không đổi, chỉ cần chạy bộ cài rồi mở phiên mới.

### Trước khi bắt đầu

- Giải nén `qkit-v4.0.0.zip` vào một thư mục **mới**; không đè lên thư mục bản cũ.
- Đóng mọi phiên Claude Code đang mở trong dự án.
- Dự án có KB: chạy `qkb backup` trước (mục "Dữ liệu KB khi nâng cấp" của 3.1.0 vẫn đúng).
- Không cần tự sao lưu: bộ cài lưu mọi file trước khi ghi vào `<dự án>/.qkit-backup/<mốc>/` và thêm dòng `.qkit-backup/` vào `.gitignore` khi dự án có `.git`. Bản sao lưu có thể chứa khóa hay token nằm trong `settings.json`: không chia sẻ thư mục này.

### Các bước

Chạy trong thư mục Q Kit 4.0.0. Trên Windows thay `python3` bằng `python` hoặc `py -3`.

1. Chạy thử, không ghi gì:

   ```bash
   python3 tools/install/qkit_setup.py plan --target <dự án> --env local
   ```

   Dòng cuối có dạng `qkit_setup: PLAN OK - <n> thay doi - <k> khoa bo - digest <12 ký tự> - log <file>`. Bảng chi tiết (file đổi, khóa cấu hình bị bỏ) nằm trong file log.
2. Nâng, kèm digest vừa in ra:

   ```bash
   python3 tools/install/qkit_setup.py apply --target <dự án> --env local --expect <digest>
   ```

   Đĩa hoặc tham số khác lúc `plan` thì bộ cài từ chối (mã 3) và không ghi gì. Lỗi giữa chừng thì bộ cài tự trả lại rồi thoát 1.
3. Mở lại Claude Code trong dự án, làm mục "Kiểm sau khi nâng" ở dưới.

**`--env local|cloud`** cho biết dự án chạy trên máy của bạn hay trong cloud project; giá trị ghi vào `environment.kind` của `.workflow/workflow.config.json`. Không có `--env`: cấu hình đã có giá trị thì giữ; chưa có thì bộ cài in câu hỏi một lần (`CANH BAO QUESTION env: …`) và ghi `local`. Lần chạy sau không hỏi lại.

**Hai cách cài trùng nhau.** Dự án vừa có skill / hook chép thư mục vừa bật plugin `q-core` thì mỗi câu nhắc ra hai lần. `plan` in `HAI CACH CAI TRUNG NHAU` và `apply` từ chối cho tới khi có `--way plugin` (giữ plugin, gỡ dòng hook chép thư mục) hoặc `--way folder` (giữ bản chép thư mục, tắt khóa plugin trùng). Máy của mình nên chọn `plugin`; cloud project chọn `folder`.

| Mã thoát | Nghĩa | Việc cần làm |
|---|---|---|
| 0 | Xong, chạy thử đạt, hoặc đã ở 4.0.0 | Sang bước tiếp |
| 1 | Từ chối, chưa ghi gì; hoặc lỗi giữa chừng đã tự trả lại | Đọc dòng `DUNG: …` |
| 2 | Tham số sai | Dòng lỗi nêu tên tham số |
| 3 | Đĩa đổi sau `plan` | Chạy lại `plan` |
| 5 | Quay lại không khớp SHA-256 bản trước | Giữ nguyên thư mục sao lưu, xem `setup.log` trong đó |

### Cài bằng lệnh `claude plugin`

Gói cài bằng `claude plugin marketplace add` và `claude plugin install` không nâng bằng `qkit_setup.py` (lệnh này thoát 1 và chỉ đường). Trên Windows:

1. Đóng Claude Code.
2. Chạy thử (cần PowerShell 7.2 trở lên): `pwsh -NoProfile -File tools\install\install-cli.ps1`. Phải thấy `KET QUA: DRYRUN OK`.
3. Nâng: chạy lại lệnh trên, thêm `-Apply`.
4. Chạy thử phần chuyển cấu hình `q-flow` lên lược đồ 3: `python tools\install\qkit_setup.py config --target <dự án>`. Lệnh này cũng nhận `--env`.
5. Chuyển cấu hình: chạy lại lệnh trên, thêm `--apply`.
6. Mở lại Claude Code, gõ `/q-core:doctor`.

`install-cli.ps1` chưa chạy thật với 4.0.0 (mục "Chưa kiểm").

### Cài kiểu thư mục và cloud project

- `--env cloud` dùng cách chép thư mục: repo Q Kit phải nằm trong dự án, marketplace `qkit` trỏ đường dẫn tương đối (ví dụ `./qkit`), không ghi đường dẫn tuyệt đối của máy vào `settings.json`. `--env cloud --way plugin` bị từ chối, vì chưa kiểm skill của plugin có hiện trong phiên cloud hay không.
- Bộ cài gọi `setup/install.py` của `q-kb`, `q-flow` (`--folder`), `q-design`. `kb.config.json` ghi `qkb_command` là `python3` khi cài trên Linux hoặc `--env cloud`; trên Windows giữ tên trình chạy tìm được.
- ❓ Nâng một bản chép thư mục đã có (`.qkb`, `.workflow` từ bản cũ): đang sửa ở bản dựng (lỗi L-1: sau `rollback --apply` còn dư `.qkb/backup/<mốc>/`, `.workflow/backup/<mốc>/`). Phần này sẽ ghi lại khi có kết quả.

### Chuyển cấu hình `q-flow` lên lược đồ 3

Có `.workflow/workflow.config.json` thì bộ cài gọi `plugins/q-flow/setup/install.py --migrate-only`: lược đồ 1 → 2 (như các bản trước), rồi 2 → 3. Khóa bị bỏ được ghi vào log kèm giá trị rút gọn (`dropped …`); giá trị cũ nằm nguyên trong bản sao lưu. Khóa lạ được giữ và báo `WARN unknown key …`.

| Khóa cũ | Có ở bản | Lược đồ 3 |
|---|---|---|
| `approval_name`, `owner_name` | 2.2.x (lược đồ 1) | → `approver` |
| `writing_style_skill` | 2.2.x | → `integrations.writing_style_skill` |
| Khóa team ở cấp trên (lược đồ 1) | 2.2.x | → `team.*`, rồi đi tiếp các dòng dưới |
| `mode: team` | 2.2.0–3.1.0 | → `mode: multi` |
| `team.roles.<VAI>.writes` | 2.3.0–3.1.0 | → `write_set_templates.<vai>` (tên vai viết thường) |
| `team.roles.<VAI>.session_title`, `session_id`; `team.session_map_file` | 2.3.0–3.1.0 | Bỏ |
| `team.roles.<VAI>.model`; `models.*` | 2.3.0–3.1.0 | Bỏ; thay bằng `tiers.*` |
| `team.stale.sent_minutes` | 2.3.0–3.1.0 | Bỏ (`card` vẫn dùng giá trị mặc định trong mã) |
| `team.stale.accepted_hours` | 2.3.0–3.1.0 | → `tasks.lease_minutes` = số giờ × 60; giá trị không phải số dương thì bỏ |
| `team.report.max_waiting_items` | 2.3.0–3.1.0 | → `report.max_waiting_items` |
| `team.report.batch_minute`, `from`, `to`; `team.sprint.*`; `team.docs.publish_windows` | 2.3.0–3.1.0 | Bỏ |
| `team.steplog.*` | 3.0.1–3.1.0 | → `steplog.*` |
| `team.limits.*`, `team.policy_file`, `team.shared_paths`, `team.shared_paths_except` | 2.3.0–3.1.0 | Lên cấp trên, cùng tên |
| `donewatch.enabled` | 3.1.0 | Giữ |
| Khóa lạ | mọi bản | Giữ, báo `WARN unknown key` |

Khóa mới của lược đồ 3 (giá trị mặc định): `schema` 3, `environment.kind` `local`, `tasks.dir` `.workflow/tasks`, `tasks.lease_minutes` 120, `tasks.max_active_per_worker` 1, `tasks.max_active_total` 0 (không giới hạn), `tiers.default` `opus`, `tiers.table` `.workflow/models.json`, `tiers.max_age_days` 30, `autonomy.level` `standard`, `api.enabled` `false`, `api.key_env` `ANTHROPIC_API_KEY` (tên biến, không bao giờ là giá trị), `api.max_sessions` 1, `api.max_session_hours` 1. `context.warn_tokens` (200.000) là mốc clear duy nhất: skill, lệnh `task claim` và hook cùng đọc khóa này.

Hai điều cần biết:

- Giá trị đã có ở chỗ mới thì được giữ; giá trị cũ vào danh sách bỏ.
- `flow.py` 4.0.0 vẫn đọc cấu hình lược đồ 2 (coi `team` như `multi`) và in một dòng `NOTE` nhắc chạy bộ cài. Phần đọc ngược này sẽ gỡ ở bản MAJOR sau.

### `team` và `lead` thay bằng `tasks`

| 3.1.0 | 4.0.0 |
|---|---|
| `/q-flow:team`, `/q-flow:lead` (cài thư mục: `flow-team`, `flow-lead`) | `/q-flow:tasks` (cài thư mục: `flow-tasks`) |
| `mode: team`, các phiên chia vai LEAD, DOCS, BUILD, REVIEW, OPS | `mode: multi`, các phiên không chia vai; mỗi việc một thư mục `.workflow/tasks/<ID>/` |
| Giao việc bằng vé và tin nhắn | `python .workflow/scripts/flow.py task new`, `claim`, `renew`, `note`, `done`, `release`, `stop`, `cancel`, `takeover`, `status`, `decide`, `tier` |

- Mỗi file của một việc có đúng một người ghi: `TASK.json` (người tạo việc), `CLAIM.json` (người nhận), `RESULT.json` (người giữ việc), `STOP.json` (lệnh dừng). Nhận việc là nguyên tử; hai việc có tập file chồng nhau thì việc sau bị từ chối. Việc hết hạn giữ chỉ nhận lại được bằng `takeover`.
- **Mức tự chủ** `autonomy.level`: `standard` (mặc định) cho phiên làm việc trong `write_set` mà không hỏi; `cautious` hỏi trước mọi lệnh ghi của script. Ở cả hai mức, phiên luôn dừng hỏi khi việc không hoàn tác được, đụng dữ liệu nhạy cảm, ảnh hưởng ngoài vùng làm, hoặc kế hoạch đã hỏng. Lệnh kiểm: `python .workflow/scripts/flow.py autonomy level|write|command|merge|env` (mã thoát 0 `GO`, 1 `ASK`, 2 tham số sai; lệnh này không ghi gì).
- **Bảng quyết định**: phiên làm xong ghi lựa chọn tự quyết (`CHOICE-n`) vào `RESULT.json`. Phiên điều phối xem bằng `flow.py task decide <ID>`, rồi ghi nhận hay từ chối bằng `flow.py task decide <ID> CHOICE-n accept|reject`.
- Luồng `card` (vé, gate, đóng băng, phát hành) không đổi. Ở chế độ `multi`, LEAD, BUILD, REVIEW… là nhãn bước của script card, không phải vai của phiên.
- Hook `--donewatch` (tùy chọn): lược đồ 3 không còn tên phiên điều phối, nên hook chỉ nhận báo cáo gửi tới vai `LEAD` ("→ LEAD"); báo cáo gửi tới một tên phiên (ví dụ "→ Lead") không được nhận ra.
- Bản cài thư mục: lần nâng gỡ thư mục skill `flow-team`, `flow-lead` như mọi file gói không còn trong bản mới (có sao lưu; bản đã sửa thì giữ lại). Doctor báo nhóm `team-old` khi còn sót.

### Thay đổi khác cần biết

- **Hook ít tiến trình hơn.** Lúc mở phiên chỉ còn 2 tiến trình (router của `q-core`, `kb_session.py`), thay cho 8: router tự đọc gói đang bật từ `enabledPlugins` và bản ghi cài. `PostToolUse` chỉ chạy với `Skill`, `Read`, `Bash`, `PowerShell`, `Write`, `Edit`, `MultiEdit`, `NotebookEdit`. `PostToolUseFailure` nhận thêm `PowerShell`. Bộ cài thư mục không ghi `kb_route.py`, `flow_context.py` khi `q-core` đang bật. Chi tiết: [`docs/guide/auto.md`](docs/guide/auto.md).
- **Dòng nhắc không lặp** (K-7): mỗi lần ghi file chỉ nhắc một lần, không nhắc lại ở lượt kế.
- **Cấu hình văn phong của dự án có tác dụng** (K-9): router đọc `.writing-style/style.config.json` (`enabled`, `skill_name`, `prompt_reminder.*`, `file_reminder.*`). Bảng tra: [`docs/guide/auto.md`](docs/guide/auto.md), mục "Cấu hình văn phong của dự án".
- **Router Go `q.exe` 4.0.0**: Go 1.27.5 windows/amd64, 3.617.280 byte, SHA-256 `ff48678178bbe3f9d54aac997d93b97089d995d4aeb4738bf619c7bbd4ad9ad4`. `q.exe` của 3.1.0 không còn được nhận: nếu còn bản cũ, router đánh dấu `.bad` và Python trả lời thay (vẫn đúng, chậm hơn). Linux dùng Python như 3.1.0.
- **`q-kb`**: chạy lại bộ cài không còn xóa `.qkb/local/kb-manager.json` (K-1; tham số mới `--no-manager` để bỏ dấu). Chế độ nhiều phiên chỉ chép `kb-update` vào thư mục của người quản lý KB (K-4, tham số `--manager-folder`) và chỉ nhắc phiên đó gõ `/kb-update` (K-5).
- **Bộ cài `q-flow`** chép thêm bảng model `.workflow/models.json`, bảng giá `.workflow/prices.json` và mẫu agent `.workflow/agents/agent.json`. Bản người dùng đã sửa được giữ, bản mới vào `.workflow/pending/`. Lỗi cũ đã sửa: trước đây thông báo nói bản mới đã ở `pending/` nhưng không file nào được ghi.
- **`q-design:print`, `q-design:deck`** (L4): rule mới P08 đo chữ tràn ngay trên PDF; 5 script nêu tên tham số còn thiếu trên cả stdout và stderr. Giới hạn: P08 đo điểm bắt đầu của mỗi đoạn chữ, nên đoạn bắt đầu bên trong rồi tràn qua mép phải thì không thấy; Edge không ghi vào PDF dòng bị ẩn hẳn, nên hộp cắt vừa đúng ranh giới dòng thì không thấy. Kiểm D20 (đo trên HTML) vẫn giữ để bù.
- **`q-review:design`, `q-review:doc`** (L2): checklist thêm mục "Checked against the source"; `check_report.py` báo R11 / DC11 khi lỗi câu chữ không kèm câu thay.
- **Doctor** thêm 9 nhóm kiểm (`team-old`, `schema`, `env`, `models`, `tasks`, `runtime`, `bash`, `mkt-path`, `qkb-cmd`); dòng D6 khuyên `qkit_setup.py plan --way plugin|folder`. Bảng: [`docs/guide/install.md`](docs/guide/install.md).
- **Mới, tùy chọn**: chạy một việc qua API Managed Agents (trả phí, bạn tự đặt khóa): [`docs/guide/api-managed-agents.md`](docs/guide/api-managed-agents.md). Mẫu CI và lệnh `flow.py ci-check`, `flow.py repo-check`: [`docs/guide/ci.md`](docs/guide/ci.md).

### Ngoại lệ có chủ ý của 4.0.0

- **`q-design` có 6 file đổi** trong `skills/`, dù kế hoạch cam kết `skills/` của `q-write` và `q-design` giữ nguyên: 5 script kiểm (`print/scripts/report_check.py`, `html_to_pdf.py`, `svg_chart.py`, `deck/scripts/deck_check.py`, `deck_pdf.py`) và một dòng P08 trong `print/references/quality-gates.md`. `SKILL.md` không đổi. `skills/` của `q-write` giữ nguyên từng byte.
- **Matcher `PostToolUse` có `Read`.** Thiết kế ban đầu chỉ gồm công cụ ghi, shell và `Skill`. `Read` được thêm vì chuỗi thiết kế 10 bước dùng lần đọc để đánh dấu bước đã làm; cái giá là một tiến trình mỗi lần `Read`.
- **Lược đồ 3 chỉ nhận vai `LEAD`** cho hook `--donewatch` (mục trên).
- **`--env cloud --way plugin` bị từ chối**: cloud chỉ dùng cách chép thư mục cho tới khi kiểm được skill của plugin trong phiên cloud.

### Quay lại bản cũ

```bash
python3 tools/install/qkit_setup.py backups --target <dự án>
python3 tools/install/qkit_setup.py rollback --target <dự án>
python3 tools/install/qkit_setup.py rollback --target <dự án> --apply
```

`backups` liệt kê các mốc trong `.qkit-backup/`. `rollback` không có `--apply` chỉ in việc sẽ làm; mặc định là lần cài mới nhất chưa trả lại, `--backup <mốc>` để chọn mốc khác. `rollback --apply` trả `settings.json`, file trạng thái, `workflow.config.json` và skill `team`, `lead` cũ về đúng từng byte; thư mục bản mới được chuyển vào bản sao lưu, không xóa; `.workflow/tasks/` được giữ trong bản sao lưu. Sau đó mở lại Claude Code.

- Cài bằng plugin (`--env local`): đã chạy thử từ 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0, 3.0.1, 3.1.0 trên Windows; dự án trở về đúng từng byte.
- ❓ Cài kiểu thư mục (`--env cloud`): lỗi L-1 (mục "Cài kiểu thư mục và cloud project") đang sửa; kết quả sẽ ghi ở đây.
- Cài bằng `claude plugin`: `pwsh -NoProfile -File tools\install\install-cli.ps1 -Rollback -Apply`.

### Kiểm sau khi nâng

- Gõ `/q-core:doctor`: không có dòng `FAIL`. Dòng `router` cho biết Go hay Python đang trả lời.
- ❓ Sau khi nâng theo cách plugin, doctor có thể báo `WARN models … .workflow/models.json not found` và, từ 3.0.1 / 3.1.0, `WARN install …` / `WARN copies …` (script đã chép vào `.qkb/`, `.workflow/` còn ở bản cũ). Lỗi L-2 này đang sửa để `apply` tự làm mới các file đó; kết quả sẽ ghi ở đây.
- `.workflow/workflow.config.json` có `"schema": 3` và `"mode"` là `solo` hoặc `multi`.
- Gõ một câu bất kỳ: mỗi dòng nhắc chỉ in một lần, mở đầu bằng `[qkit]`.

### Chưa kiểm

| Điều | Hiện trạng | Nếu có vấn đề |
|---|---|---|
| Phiên cloud gọi được sub-agent Haiku (A-08) | Chưa kiểm | Bộ chọn tầng vẫn trả `haiku`; phiên cloud chạy việc đó bằng model của phiên chính và ghi `tier_used` khác `tier_wanted` vào `.workflow/log/models.jsonl` |
| Skill của plugin hiện trong phiên cloud (A-11) | Chưa kiểm | Cloud dùng cách chép thư mục (`--env cloud`); `--way plugin` bị từ chối |
| Go trên Linux nhanh hơn Python | Chưa đo | 4.0.0 không có `q.exe` cho Linux; Linux dùng Python |
| Chạy trên Linux | Bộ cài và test mới chạy trên Windows 10, Python 3.12 | Lệnh giống nhau ở hai hệ điều hành; báo lỗi kèm `setup.log` |
| `install-cli.ps1` chạy thật | Chỉ kiểm cú pháp | Dùng `-Rollback -Apply` |
| Bộ chạy API Managed Agents chạy thật | Chỉ test offline; `scripts/agents/api.json` cần đối chiếu tài liệu trước lần chạy đầu | [`docs/guide/api-managed-agents.md`](docs/guide/api-managed-agents.md) |
| Mười nhận định về GitHub (G1–G10) | Chưa kiểm trên repo thật | [`docs/guide/ci.md`](docs/guide/ci.md) |
| Bản 2.0.1 | Không có bản phát hành để thử | Bộ cài từ chối như 2.0.0 |

## Lên 3.1.0 (bản cũ)

Đường lên 3.1.0 dùng các script PowerShell đã bỏ ở 4.0.0; muốn lên đúng 3.1.0 thì dùng `UPGRADING.md` trong zip 3.1.0. Từ 2.1.0–3.0.1, nên lên thẳng 4.0.0 (mục trên). Ba phần dưới vẫn đúng với 4.0.0 và giữ ở đây.

### Tên cũ và tên mới

Tên 2.x không còn gọi được sau khi nâng, và không có skill chuyển hướng. Marketplace `ai-skills` thành `qkit`; mỗi gói thêm tiền tố `q-`; lệnh gọi skill đổi theo tên gói.

| Gói cũ | Gói mới | Lệnh mới | Ghi chú |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | Tên skill giữ nguyên |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | Tên skill giữ nguyên |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` đổi thành **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` đổi thành **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | Tên skill giữ nguyên |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | Tên skill giữ nguyên |

Dự án đang ở 2.1.0 đến 2.2.1 còn dùng tên dài hơn:

| Tên 2.1–2.2 | Tên 2.3–2.4 | Tên 3.1.0 |
|---|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | `/q-kb:search`, `/q-kb:update`, `/q-kb:request` |
| `kb:kb-engine` | `kb:index` | `/q-kb:index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | `/q-flow:card`, `/q-flow:lead`, `/q-flow:team` |
| `writing-style:writing-style` | `writing-style:check` | `/q-write:edit` |
| `code:tool` | `code:script` | `/q-code:script` |

Ba điểm dễ nhầm:

1. `/q-write:report` là skill viết lời và khung báo cáo. Skill in báo cáo ra PDF trước đây tên `design:report`, nay là `/q-design:print`.
2. Lệnh `/writing-style:check translate` không còn. Việc dịch dùng `/q-write:translate`.
3. Khóa bật gói trong file settings đổi từ `<gói>@ai-skills` sang `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`). Script cài đổi giúp.

Cài kiểu chép thư mục: thư mục skill giữ tên 2.x (`kb-search`, `flow-card`, `design-web`, `writing-style-check`); chỉ `design-report` thành `design-print`.

### Dữ liệu KB khi nâng cấp

Nâng lên 3.1.0 hoặc 4.0.0 từ 2.1.0–2.4.0, 3.0.1 hay 3.1.0 không sửa trang KB nào và không đổi lược đồ chỉ mục (lược đồ là 2 ở mọi bản từ 2.1.0; 4.0.0 chỉ đổi bộ cài và hook của `q-kb`, không đổi engine). Không cần chạy `qkb migrate` hay `qkb build`.

| Dữ liệu | Khi nâng hoặc lùi |
|---|---|
| Trang trong `kb/`, `.qkb/config.json` | Giữ nguyên |
| `kb.config.json` | Nâng: giá trị của bạn giữ nguyên; kiểu chép thư mục có thể ghi lại file. Lùi: nếu lần nâng đã ghi lại file thì file trở về bản trước khi nâng, phần bạn sửa sau đó có bản sao (mục "Quay lại bản cũ") |
| Đề xuất quan hệ, quyết định duyệt, lịch sử (trong `.qkb/cache/index.sqlite3`) | Giữ nguyên |
| Phần còn lại của chỉ mục | Dùng tiếp được ngay; dựng lại được từ trang KB |
| `.qkb/backups/`, `.qkb/proposals/` | Giữ nguyên |

1. Trước khi nâng, sao lưu chỉ mục: `qkb backup`. Bản sao nằm trong `.qkb/backups/`. Đề xuất và quyết định duyệt chỉ có trong chỉ mục, nên đừng xóa file `index.sqlite3`.
2. Nâng theo mục "Lên 4.0.0".
3. Chạy `qkb status`: kết quả phải là `CURRENT` nếu trước khi nâng cũng là `CURRENT`.

**Quay lại bản cũ:** trang KB và chỉ mục giữ nguyên, kể cả đề xuất có điểm tin cậy; bản cũ chỉ không hiện điểm đó. Nếu đã thêm khóa `page_frontmatter` vào `.qkb/config.json` thì xóa khóa này trước khi lùi, vì 3.0.1 không nhận khóa lạ và sẽ dừng với lỗi.

**Chỉ mục rất cũ (engine 2.0.0):** lệnh `qkb` dừng và nhắc chạy `qkb migrate`. Lệnh này sao lưu trước, giữ đề xuất, quyết định duyệt và lịch sử, rồi dựng lại phần còn lại. Nếu hỏng giữa chừng, chỉ mục cũ được trả lại.

**Gỡ cài:** `setup/install.py --uninstall` chỉ gỡ file của gói. Trang KB, hai file cấu hình, chỉ mục và bản sao lưu ở lại.

### Thay đổi phá vỡ

- `[BREAKING]` **Bỏ tên 2.x.** Marketplace bí danh `ai-skills`, các skill bí danh dưới tên 2.x và khóa `<gói>@ai-skills` không còn. Tên mới: mục "Tên cũ và tên mới". Cài kiểu thư mục giữ tên thư mục (`kb-search`, `flow-card` …).
- `[BREAKING]` **Tên zip mới.** `qkit-v3.1.0.zip`, `qkit-v3.1.0-portable.zip`; gói con `q-<gói>-v3.1.0.zip`. Script hay tài liệu riêng dùng tên `ai-skills-v….zip` phải đổi.
- `[BREAKING]` **Tên trạng thái mới.** Bảng ngay dưới danh sách này. Script cài đổi tên file trong dự án và rollback đổi lại. File trong thư mục người dùng không bị đổi tên: 3.1.0 đọc tên cũ khi chưa có file mới. Công cụ riêng đọc các tên cũ phải đổi.
- `[BREAKING]` **Mã thoát mới của `q-kb`** cho `related`, `path`, `impact`, `read`, `export --node`: 3 = tên trùng nhiều mục (kèm tối đa 10 ứng viên), 4 = không thấy; trước đây cả hai là 2. Script nào so đúng số 2 ở các trường hợp này thì nhận thêm 3 và 4; script chỉ kiểm "khác 0" không phải đổi.

| Tên cũ | Tên mới |
|---|---|
| `.claude/ai-skills.auto.json` (dự án và thư mục người dùng) | `.claude/qkit.auto.json` |
| `.ai-skills.json` (dự án) | `.qkit.json` |
| `~/.claude/ai-skills/state/` | `~/.claude/qkit/state/` |
| Dấu khối `<!-- BEGIN ai-skills:<gói> -->` trong `CLAUDE.md` | `<!-- BEGIN qkit:<gói> -->` |
| Tiền tố dòng nhắc `[ai-skills]` | `[qkit]` |

Router Go `q.exe` được build lại để đọc tên trạng thái mới; SHA-256 ghi trong `SHA256SUMS.txt`.

## Lên 3.0.1

3.0.1 là bản phát hành đầu tiên của Q Kit; 3.0.0 không phát hành. Các mục "Từ 2.3.1 hoặc 2.4.0 lên 3.0.0" bên dưới dùng cho 3.0.1 (tên mới giống hệt). Ba cách lên bằng script, chạy thử trước rồi mới `-Apply`, có rollback trả đúng byte: `tools/install/install-i3.ps1` trong zip `ai-skills-v3.0.1.zip`, hướng dẫn `tools/install/README.md`.

| Máy đang có | Lệnh (chạy thử; thêm `-Apply` để cài) |
|---|---|
| Chưa có ai-skills | `pwsh -NoProfile -File tools\install\install-i3.ps1 -Target <dự án> -From fresh` |
| ai-skills 2.4.0 giải nén từ zip, khai trong `.claude/settings.json` của dự án | `... -From 2.4.0` |
| ai-skills 2.3.1 trong `.claude/ai-skills/v2.3.1` | `... -From 2.3.1` |

2.4.0 cài bằng `claude plugin marketplace add` (không có trong `settings.json`): script dừng ở exit 1, làm tay theo mục "Các bước" bên dưới.

**Router Go chạy trước (thử nghiệm; red proof 24/24), Python dự phòng.** Zip `q-core` kèm `go/bin/q.exe` (Go 1.27.5; SHA-256 `642f40b649e144996be157204ca658294c76791c7bbdae2002b656e9c44cc957` trong `SHA256SUMS.txt`). Trên Windows, hook đầu tiên kiểm SHA-256 và `q.exe --selftest`, đạt thì `q.exe` trả lời các hook sau; thiếu `q.exe`, SHA-256 lạ, selftest hỏng hay `q.exe` lỗi khi chạy thì Python trả lời, không chặn gì. Tắt Go: `QKIT_ROUTER=python` hoặc file `go/bin/q.exe.off`. `hooks/hooks.json` không cần sửa tay.

## Từ 2.3.1 hoặc 2.4.0 lên 3.0.0

Bản 3.0.0 đổi tên cả bộ thành **Q Kit** (trước là ai-skills). Nội dung 18 skill cũ giữ nguyên; việc nâng cấp chủ yếu là đổi tên và cài thêm gói `q-core`. Cách làm giống nhau cho 2.3.1 và 2.4.0. Các mục "Đường lên 2.3" trở xuống giữ tên của thời đó.

### Tên cũ và tên mới

Marketplace đổi từ `ai-skills` sang `qkit`. Mỗi gói thêm tiền tố `q-`; lệnh gọi skill đổi theo tên gói. Bảng lấy từ các dòng `"since": "3.0.0"` của `shared/rename-map.json`.

| Gói cũ | Gói mới | Lệnh mới | Ghi chú |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | Tên skill giữ nguyên |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | Tên skill giữ nguyên |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` đổi thành **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` đổi thành **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | Tên skill giữ nguyên |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | Tên skill giữ nguyên |

Ba điểm dễ nhầm:

1. `/q-write:report` là skill **mới** (viết lời và khung báo cáo). Skill in báo cáo ra PDF trước đây tên `design:report`, nay là `/q-design:print`.
2. Lệnh `/writing-style:check translate` không còn. Việc dịch dùng skill riêng `/q-write:translate`.
3. Khóa bật gói trong file settings đổi từ `<gói>@ai-skills` sang `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`).

Tên cũ được ghi trong `rename-map.json` đến 3.1.0. Cài bằng plugin: chỉ còn tên mới ngay sau khi nâng, vì tên cũ thuộc gói đã gỡ; hãy chuyển sang tên mới ngay. Cài bằng chép thư mục: thư mục giữ tên 2.x (`kb-search`, `flow-card`, `design-web`, `writing-style-check`), chỉ `design-report` thành `design-print`; bảng tên ghi thư mục thật ở khóa `folder`, không có skill chuyển hướng.

### Các bước

1. Đóng các phiên Claude Code đang mở trong dự án.
2. Giải nén zip 3.0.0 vào một thư mục **mới**. Không giải nén đè lên thư mục của bản cũ: thư mục đó còn cần nếu phải quay lại.
3. Gỡ các gói cũ, rồi gỡ marketplace cũ: `claude plugin uninstall <gói>@ai-skills` cho từng gói đang dùng, sau đó `claude plugin marketplace remove ai-skills`. Chỉ chạy lệnh thứ hai khi đã gỡ hết gói `@ai-skills`: lệnh đó xóa cả tùy chọn và dữ liệu của gói còn lại. Không để `ai-skills` và `qkit` cùng bật: mỗi lệnh sẽ có hai bản (ví dụ `/kb:search` và `/q-kb:search`), và các dòng nhắc in hai lần.
4. Thêm marketplace mới và cài gói: `claude plugin marketplace add <thư mục 3.0.0>`, rồi `claude plugin install q-core@qkit` và `claude plugin install q-<gói>@qkit` cho từng gói cần dùng.
5. Dự án bật gói trong `.claude/settings.json` dùng chung: đổi mỗi khóa `<gói>@ai-skills` thành `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`).
6. Mở phiên mới, gõ `/q-core:doctor` (chỉ đọc). Kết quả không có dòng `FAIL` là xong.
7. Giữ thư mục của bản cũ đến khi đã dùng 3.0.0 vài ngày mà không cần quay lại, sau đó mới xóa.

Từ 3.0.1, cài mới và nâng từ 2.4.0 cũng làm được bằng script (mục "Lên 3.0.1"); cả ba đường và rollback đã kiểm trên thư mục thử.

### Skill và gói mới

| Nhóm | Có gì | Mặc định |
|---|---|---|
| Tài liệu, slide | `/q-design:deck` (slide 16:9 HTML → PDF), `/q-write:present`, `/q-write:report`, `/q-review:doc` | Bật |
| Viết | `/q-write:translate`, `/q-write:mail`, `/q-write:glossary` | Bật |
| Lõi | `q-core`: `help`, `setup`, `doctor`, `status` | Bật, chỉ gõ tay |
| Skill cần công cụ ngoài | `/q-code:perf`, `:rust`, `:go`, `:port`; `/q-design:extract` | Có trong gói đang bật, chỉ gõ tay |
| Gói tùy chọn | `q-lab` (`new`, `lint`, `eval`, `import`, `pack`), `q-motion` (`gsap`), `q-video` (`script`, `cut`, `subtitle`, `render`), `q-research` (`docs`, `web`, `compare`, `brief`) | **Tắt**, chỉ gõ tay |

Skill chỉ gõ tay không tự chạy và không tốn phần mô tả luôn nạp. Ở 3.0 bộ có 11 gói, giới hạn 12 gói và 50 skill; từ 4.0.0 là 13 gói, giới hạn 14 gói và 70 skill.

### Bật gói tùy chọn

Bốn gói `q-lab`, `q-motion`, `q-video`, `q-research` mang thẻ `optional` trong `marketplace.json`: chỉ chạy khi bạn tự cài.

1. Cài công cụ mà gói hoặc skill cần:

   | Gói / skill | Công cụ |
   |---|---|
   | `q-video` | ffmpeg; Edge hoặc Chrome |
   | `q-motion` | Node.js |
   | `/q-design:extract` | Node.js và playwright-cli |
   | `/q-code:rust`, `/q-code:go`, `/q-code:port` | Rust hoặc Go |

2. Bật gói: `claude plugin install q-video@qkit` (tương tự cho ba gói còn lại), rồi mở phiên mới.
3. PATH không bị sửa. Skill hỏi đường dẫn công cụ khi không tìm thấy.

### Router Go và model e5 (tùy chọn)

- **Router Go.** Từ 3.0.1 router Go chạy trước, Python dự phòng (mục "Lên 3.0.1"); không đổi `hooks/hooks.json` sang lệnh `q.exe` trực tiếp, vì lệnh đó bỏ mất đường dự phòng. Máy có Go dựng lại `q.exe` bằng `go/build.ps1 -Go <go.exe>`; bản dựng có SHA-256 khác bản phát hành thì Python trả lời. Số đo trên một máy đang quá tải (20 lần, trung vị): bản Go trả lời sớm hơn Python gọi thẳng 1,3–2,1 giây mỗi sự kiện; số này chỉ để so tương đối. Bước `router` của doctor có thêm một dòng cho biết router nào đang trả lời.
- **Model e5.** Gói `q-kb` tìm theo từ khóa như cũ. Model multilingual-e5-small (268 MB) không đi kèm và tắt mặc định; cách đặt model, bật, tắt nằm ở `docs/semantic-model.md` của gói. `python setup/model_check.py --root <dự án>` in một dòng trạng thái `OFF`, `ABSENT`, `READY` hoặc `BROKEN` (chỉ `BROKEN` thoát 1). Model thiếu hoặc không chạy được thì kết quả vẫn là tìm theo từ khóa.

### Xuất PDF và ảnh: dùng Edge / Chrome cài sẵn

- `deck`, `print` và `q-video` dùng trình duyệt Edge hoặc Chrome đã cài trên máy, tìm theo đường dẫn chuẩn. Bản 3.0.0 không kèm trình duyệt riêng.
- Máy không có trình duyệt, hoặc trình duyệt không in được ở chế độ không cửa sổ: lệnh dừng với mã thoát 3 và một dòng hướng dẫn. Đây không phải lỗi của tài liệu.
- Trường hợp đó: mở file HTML bằng trình duyệt và in ra PDF bằng tay.

### Quay lại bản cũ

1. Gỡ các gói mới: `claude plugin uninstall q-<gói>@qkit` cho từng gói (cả `q-core`). Marketplace `qkit` không còn gói thì để lại cũng không ảnh hưởng.
2. Thêm lại thư mục đã giải nén của bản cũ (2.3.1 hoặc 2.4.0): `claude plugin marketplace add <thư mục cũ>`, rồi `claude plugin install <gói>@ai-skills` cho từng gói. Thư mục cũ đã bị xóa thì giải nén lại zip của bản cũ.
3. Đã đổi khóa trong `.claude/settings.json` ở bước 5: đổi ngược lại thành `<gói>@ai-skills`.
4. Mở phiên mới. File do skill tạo ra (báo cáo, slide, glossary) không bị đụng tới.

## Từ 2.3.x lên 2.4.0

Không đổi tên skill nào. Cài bằng plugin: `claude plugin marketplace add <thư mục đã giải nén ai-skills-v2.4.0.zip>` (lệnh này đổi đường dẫn của tên `ai-skills`), rồi `claude plugin update <gói>@ai-skills` cho từng gói đang dùng, và mở phiên mới. Phải chạy `marketplace add` trước: nếu không, CLI còn nhớ đường dẫn cũ và gói vẫn ở bản cũ. Cài bằng chép thư mục (`kb`, `flow`, `design`): chạy lại `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi. Sau đó làm mục 6. Quay lại: cài lại zip 2.3.1 theo cùng cách.

Kết quả kiểm có thể khác bản cũ:

| Chỗ | Thay đổi | Cách xử lý |
|---|---|---|
| `design:report`, `report_check.py` | Luật mới H13–H17: phần bắt buộc theo loại báo cáo, ký hiệu không kèm chữ, class ngoài bộ class, `style` viết tay, lý do miễn trừ quá ngắn. Báo cáo HTML làm bằng 2.3.1 có thể ra `FAIL` | Sửa theo bảng của `quality-gates.md`; luật tầng 2 được miễn trừ có lý do (ít nhất 10 ký tự) trong `<meta name="report-check-waive">`; tầng 1 không miễn trừ được. Thiếu khối meta chỉ là `CHECK` |
| `design:web` | Cổng kiểm có mã và tầng: W1–W8, E1–E6, L1–L6; tên cũ "Effects gate n" / "Landing gate n" vẫn dùng được đến 2.5.0 | Báo cáo bàn giao ghi mã cổng và dòng `Waived: <mã>: <lý do>` |
| `review:design`, `review:code`, `code:debug` | Mục "Not reviewed, with reason"; phát hiện không trích nguồn bị bỏ | Tiêu đề cũ "NOT CHECKED" vẫn nhận, kèm `CHECK`, đến bản sau |
| `writing-style`, `fact_check.py --mode summary` | Kiểm thêm tên file và trích dẫn | Dòng `ADDED` mới: sửa hoặc ghi vào phần cần xác nhận |

## Đường lên 2.3

Mỗi bản cũ có một đường riêng; mọi đường đều kết thúc bằng doctor. Từng bước, cách quay lại và ý nghĩa các dòng doctor nằm ở các mục dưới.

<!-- diagram made by diagram.py from h3-upgrade.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Từ bản đang dùng lên 2.3"
---
flowchart TD
    q{"Đang dùng bản nào?"}
    v1["Bản 1 (tên q-…)<br/>• migrate.py, chạy thử<br/>• --apply, --drop-redirects"]
    vdir["2.0 / 2.1 / 2.2.0 chép thư mục<br/>• install.py --apply"]
    vplug["Cài bằng plugin<br/>• /plugin marketplace update<br/>• /plugin update"]
    doc["doctor.py --root ."]
    ok{"doctor: OK?"}
    done(["Xong"])
    warn["Đọc dòng WARN, xem mục 6"]
    q --> v1
    q --> vdir
    q --> vplug
    v1 --> doc
    vdir --> doc
    vplug --> doc
    doc --> ok
    ok -->|"có"| done
    ok -->|"không"| warn
```

Bảng tên cũ → mới của bản 1 nằm ở `shared/rename-map.json`.

**Tên skill đổi ở 2.3.** Từ 2.3, tên skill ngắn hơn và đồng dạng `<gói>:<skill>`. Tên cũ không còn gọi được và không có skill chuyển hướng; doctor (dòng `rename`) liệt kê tên cũ còn dùng trong dự án. Bảng tên cũ → mới ở mục "Luật tương thích" (cuối trang) lấy từ các dòng `"since": "2.3.0"` của `shared/rename-map.json`; thư mục là tên khi cài kiểu chép thư mục.

## 1. Bạn đang dùng bản nào

Cách nhanh nhất là chạy doctor của bản mới (mục 6): các dòng `dup` và `install` nói dự án đang có gì. Hoặc xem bảng sau.

| Dấu hiệu trong dự án | Bản đang dùng | Làm theo |
|---|---|---|
| `.claude/skills/` có thư mục tên `q-…` (ví dụ `q-wf-card`, `q-kb-search`); `.claude/hooks/` có `stylewatch.py`, `turnlog.py` hoặc `kbwatch.py` | Bản 1 (các bundle `…-skill-bundle`) | Mục 2 |
| `<thư mục trạng thái>/install-record.json` ghi `"version": "2.0.…"`, `"2.1.…"` hoặc `"2.2.0"` | 2.0, 2.1, 2.2.0 cài bằng chép thư mục | Mục 3 |
| `/plugin` liệt kê `kb@ai-skills`, `flow@ai-skills`… | 2.0, 2.1, 2.2.0 cài bằng plugin | Mục 4 |
| Cùng một gói vừa có thư mục skill trong `.claude/skills/` vừa được bật dạng plugin | Lẫn hai đường | Mục 5 |

| Gói | Thư mục trạng thái |
|---|---|
| `kb` | `.qkb/` |
| `flow` | `.workflow/` |
| `design` | `.design/` (bản 1: `.webdesign/`, `migrate.py` chuyển giúp) |
| `writing-style`, `review`, `code` | không có (không cài bằng bộ cài thư mục) |

## 2. Từ bản 1

1. Giải nén zip bản mới.
2. Với từng gói `kb`, `flow`, `writing-style`, `design`, trong thư mục gói đó chạy `python setup/migrate.py --target <thư mục dự án>`. Lệnh này chỉ in kế hoạch. Đọc kế hoạch, rồi chạy lại với `--apply`.
   - `migrate.py` gỡ thư mục skill cũ, file hook cũ trong `.claude/hooks/`, dòng hook và quyền cũ trong `.claude/settings.json`, đổi dấu khối trong `CLAUDE.md` và chuyển `.webdesign/` sang `.design/`. File bạn đã sửa được giữ nguyên và ghi vào mục "For you to do" của `<thư mục trạng thái>/MIGRATE-REPORT.md`.
   - `kb`, `flow`, `design`: `migrate.py` tự cài bản mới bằng `setup/install.py`.
   - `writing-style`: gói chưa có bộ cài thư mục, nên sau bước này dự án chưa có skill `writing-style`. Cài plugin `/plugin install writing-style@ai-skills` (báo cáo migrate nhắc bước này), hoặc chép hai thư mục `skills/check/` và `skills/digest/` của gói vào `.claude/skills/`.
3. Bỏ skill chuyển hướng. Bước 2 để lại một skill chuyển hướng dưới mỗi tên cũ (ví dụ `/q-wf-card` chỉ sang `/flow-card`), giữ đến bản 3.0.0. Muốn dự án chỉ còn tên mới, chạy cho từng gói `python setup/migrate.py --target <thư mục dự án> --drop-redirects`, rồi thêm `--apply`.
4. Cài `review` và `code`: hai gói này chỉ có dạng plugin, `/plugin install review@ai-skills` và `/plugin install code@ai-skills`.

Hoàn tác: `python setup/migrate.py --target <thư mục dự án> --rollback <mốc>`. Mốc được in ở cuối mỗi lần chạy `--apply` và ghi trong `MIGRATE-REPORT.md`.

## 3. Từ 2.0, 2.1, 2.2.0 cài bằng chép thư mục

1. Giải nén zip bản mới. Không cần gỡ bản cũ trước.
2. Với `kb`, `flow`, `design`, trong thư mục gói chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), rồi thêm `--apply`. Bộ cài so từng file với bản ghi cài `<thư mục trạng thái>/install-record.json`:
   - file chưa sửa được thay bằng bản mới;
   - file mà bản mới không còn dùng, nếu bạn chưa sửa, thì bị gỡ (ví dụ các script `.ps1` của `flow` 2.0);
   - file bạn đã sửa được giữ nguyên, bản mới của nó nằm ở `<thư mục trạng thái>/pending/` để bạn tự gộp.
3. `writing-style`: xóa hai thư mục cũ `.claude/skills/writing-style/` và `.claude/skills/digest/`, rồi chép `skills/check/` của gói mới thành `.claude/skills/writing-style-check/` (sửa dòng `name:` trong `SKILL.md` thành `writing-style-check`) và `skills/digest/` thành `.claude/skills/digest/`; `install-all.cmd` của gói portable làm đúng việc này. Chép đè mà không xóa trước thì file bản cũ có thể còn sót.
4. `review`, `code`: cài bằng plugin như bước 4 của mục 2.

Trước khi ghi, bộ cài sao lưu vào `<thư mục trạng thái>/backup/<mốc>/`. Hoàn tác bằng `--rollback <mốc>`; `--list-backups` liệt kê các mốc. Máy Windows không có Python: dùng `install-all.cmd --target <thư mục dự án>` của gói portable, chạy thử trước, thêm `--apply` để ghi. Với bản cài kiểu chép thư mục: file bạn đã sửa sau khi nâng cũng được trả về bản cũ, nhưng bản đã sửa được giữ trong `<thư mục trạng thái>/backup/<mốc>/changed-after/` và script in ra từng đường dẫn. Cần lại phần đã sửa thì tự chép từ đó.

## 4. Từ 2.0, 2.1, 2.2.0 cài bằng plugin

1. Lấy bản mới cho marketplace. Marketplace từ GitHub: `claude plugin marketplace update ai-skills`. Marketplace là thư mục trên máy: giải nén zip mới đè lên thư mục đó, rồi chạy cùng lệnh.
2. Cập nhật từng gói: `claude plugin update <gói>@ai-skills` (ví dụ `claude plugin update kb@ai-skills`), rồi mở phiên mới. Lệnh in "restart required": gói mới chỉ có hiệu lực ở phiên mở sau đó.
3. Thiếu `review` hoặc `code` thì cài thêm: `/plugin install review@ai-skills`, `/plugin install code@ai-skills`.

Hai lệnh ở bước 1 và 2 lấy từ `claude plugin --help` của Claude Code; chưa thử trên bản Claude Code của nhóm, nhất là trường hợp marketplace là thư mục trên máy bị chép đè. Nếu gói không lên bản mới, gỡ rồi cài lại gói: `claude plugin uninstall <gói>@ai-skills`, rồi `claude plugin install <gói>@ai-skills`.

Từ 2.2.1, plugin `writing-style` tự đăng ký hook nhắc sau khi ghi file (README của gói, mục Hook). Nếu `.claude/settings.json` của dự án vẫn còn dòng chạy `stylewatch.py` (bản 1) hoặc `style_remind.py` thì lời nhắc hiện hai lần; doctor báo trường hợp này ở dòng `dup` D3 hoặc D4.

## 5. Lẫn hai đường

Một gói vừa cài bằng chép thư mục vừa bật dạng plugin thì mỗi skill của gói được nạp hai lần. Giữ một đường:

- Giữ plugin: trong thư mục gói chạy `python setup/install.py --target <thư mục dự án> --uninstall` (chạy thử), rồi thêm `--apply`. Với `writing-style`: xóa `.claude/skills/writing-style-check/` (trước 2.3: `.claude/skills/writing-style/`) và `.claude/skills/digest/`.
- Giữ thư mục: `/plugin uninstall <gói>@ai-skills`.

## 6. Sau khi nâng

1. Chạy doctor ở gốc dự án: `python -I -B <thư mục gói>/lib/aiskills/doctor.py --root .`. Doctor có trong 4 gói có thư mục `lib/` (`kb`, `flow`, `writing-style`, `design`); `review` và `code` không có, nên chạy doctor từ một trong 4 gói này. Doctor chỉ đọc, không sửa gì. Dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.
2. Đọc các dòng `WARN` và `FAIL`:
   - `install … is older than the plugin`: bản cài trong dự án cũ hơn gói; chạy lại `setup/install.py` (chạy thử rồi `--apply`).
   - `copies … copied from an older plugin version`: script đã chép vào dự án là bản cũ; chạy lại bộ cài như trên.
   - `install … file(s) missing`: file đã cài bị xóa; chạy lại bộ cài.
   - `no-python`: hook không tìm thấy Python 3.8 trở lên; cài Python hoặc đặt `AI_SKILLS_PYTHON`, rồi xóa file đánh dấu mà dòng đó nêu.
3. Đọc các dòng `dup`. Dự án đã nâng đúng thì chỉ có một dòng `OK dup no skill or hook installed twice`.

   | Dòng | Nghĩa | Cách sửa (dòng `dup` có in lệnh) |
   |---|---|---|
   | D1 | Còn skill bản 1 dưới tên cũ, không phải skill chuyển hướng | Mục 2, bước 2 |
   | D2 | Một gói vừa cài thư mục vừa bật plugin | Mục 5 |
   | D3 | Còn file hook bản 1 trong `.claude/hooks/`, hoặc dòng trong file settings còn chạy hook đó | Mục 2, bước 2; hoặc xóa dòng đó trong file settings |
   | D4 | Hook của một gói đang bật dạng plugin còn được đăng ký thêm trong file settings, nên chạy hai lần | Xóa dòng đó trong file settings |
   | `INFO` … redirect skill(s) | Còn skill chuyển hướng dưới tên cũ; cố ý, giữ đến 3.0.0 | Mục 2, bước 3, nếu muốn bỏ |

4. Dòng `INFO couple` cho biết gói nào đang dùng được gói nào trong dự án này (ví dụ `flow:card -> writing-style: in effect`), và khi thiếu gói kia thì skill tự làm phần tối thiểu ra sao. Đây chỉ là thông tin; mỗi gói vẫn chạy một mình.
5. Mở phiên mới, gõ `/` và kiểm đủ skill của 6 gói, rồi làm mục "Kiểm đã chạy" trong README của từng gói.

Các đường ở mục 2 và 3 có test tự động `tools/tests/test_upgrade_paths.py` (U1–U5) và đã chạy thử một lần trên bản sao từ các bản phát hành 1, 2.0.0, 2.1.0, 2.2.0: sau khi nâng, doctor in `doctor: OK` và không có dòng `dup` nào khác dòng OK.

## Luật tương thích

- Bản MINOR không đổi tên gói, không bỏ khóa cấu hình. Khóa mới luôn có giá trị mặc định.
- Ngoại lệ có chủ ý ở 2.3: đổi tên 9 skill, không giữ skill chuyển hướng ở tên cũ; tên cũ hết gọi được ngay sau khi nâng. Mỗi tên đổi có một dòng trong `shared/rename-map.json` (`"since": "2.3.0"`), và doctor in bảng tên cũ → mới khi dự án còn dùng tên cũ (dòng `rename`).

  | Tên cũ (2.0–2.2) | Tên 2.3 | Thư mục khi cài bằng chép thư mục |
  |---|---|---|
  | `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | không đổi (`kb-search`, `kb-update`, `kb-request`) |
  | `kb:kb-engine` | `kb:index` | `kb-engine` → `kb-index` |
  | `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | không đổi |
  | `writing-style:writing-style` (chế độ Check) | `writing-style:check` (chế độ `audit`) | `writing-style` → `writing-style-check` |
  | `code:tool` | `code:script` | (chỉ cài bằng plugin) |

- Ngoài ngoại lệ trên, bỏ hoặc đổi tên một thứ đi qua hai bước: báo trước ở một bản MINOR (CHANGELOG của gói và bảng tên `shared/rename-map.json`, cột `remove_in`), rồi mới gỡ ở bản MAJOR. Bản MAJOR có mục Migration trong CHANGELOG.
- 4.0.0 là bản MAJOR: bỏ skill `q-flow:team`, `q-flow:lead` (thay bằng `q-flow:tasks`, không có skill chuyển hướng), giá trị `mode: team` (thay bằng `multi`) và các khóa `team.*` (bảng ở mục "Lên 4.0.0"). Bộ cài chuyển cấu hình; doctor báo nhóm `team-old` khi còn sót.
- `rename-map.json` chỉ thêm dòng, không sửa hay xóa dòng cũ. Một tên đi qua nhiều lần đổi thì nối thành chuỗi: skill chuyển hướng `q-…` của bản 1 do `migrate.py` tạo trỏ thẳng tới tên cuối (từ 3.0.1: `q-kb-search` → `/q-kb:search`, cài bằng chép thư mục `/kb-search`), còn đến bản ghi ở `remove_in`.
- File cấu hình cũ đọc được như cũ, không cần sửa.
