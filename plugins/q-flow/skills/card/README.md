Tiếng Việt · [English](README.en.md)

# flow-card: luồng card cho thay đổi code và script

Gói `q-flow` · phiên bản 2.1.0 · skill do mô hình tự gọi hoặc người dùng gõ · chạy được một mình (chế độ `solo`, mặc định)

## 1. Skill làm gì, khi nào dùng

`flow-card` buộc mỗi thay đổi code hoặc script đi qua một "card": chụp trạng thái trước khi sửa (baseline), sửa trong
vùng đã khai, chạy test (gate), đóng băng bản cuối, nhờ một sub-agent chỉ đọc review độc lập, rồi mới phát hành
(release). Mọi bằng chứng ("đã đổi gì", "test đã chạy chưa", "ai đã xem") nằm trong file của card, không cần git.
Ở chế độ `solo`, một phiên Claude làm hết các bước với vai trò `SOLO`.

**Dùng khi** thay đổi cần kiểm chứng trước khi giao: sửa module, script, file cấu hình được bảo vệ, hoặc bất cứ thứ gì
gửi ra ngoài dự án. Ví dụ câu gọi (lấy từ bộ thử kích hoạt `evals/card.triggers.json`):

- "Tạo card mới cho việc đổi cách tính phí vận chuyển trong src/cart.py, chạy test và cho một bên review độc lập trước khi phát hành."
- "Mình vừa sửa xong script backup. Chạy gate rồi đóng băng bản này giúp mình để review."
- "Do a dry-run release of the export fix and tell me what would block it."

**Không dùng khi**: sửa nhanh khoảng 30 phút, sửa chính tả, đổi tên một biến, giải thích code, tra tài liệu. Tài liệu
văn bản cũng không cần card (`SKILL.md`, mục Constraints). Push, merge, deploy, ghi lên production nằm ngoài skill.

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-flow@qkit`) | `/q-flow:card` |
| Cài bằng thư mục (`--folder`) | `/flow-card` (skill nằm ở `.claude/skills/flow-card/`) |

Tham số gợi ý: `[new <name> | status | gate <card> | release <card>]`.

## 2. Cách hoạt động

Mọi lệnh chạy từ gốc dự án: `python .workflow/scripts/flow.py <lệnh> ...`. Chỉ `board` và `stale` chạy không cần hỏi
(đã khai trong `allowed-tools` của `SKILL.md`); các lệnh khác Claude hỏi người dùng trước.

| # | Bước | Lệnh |
|---|---|---|
| 1 | Tạo card | Chép `<paths.cards>/_TEMPLATE/` thành `<paths.cards>/<NNN>-<slug>/`; điền vùng (zones), đường dẫn bảo vệ, tiêu chí đạt |
| 2 | Baseline (một lần, trước khi sửa) | `manifest <card> --baseline --as SOLO` |
| 3 | Sửa tại chỗ | Chỉ trong vùng của card; điểm dừng: `checkpoint <card> --as SOLO --done ... --doing ... --next ... --check ...` |
| 4 | Gate | `gate <card> --as SOLO`: quét bí mật, chạy mọi `test_*.py` trong vùng và mọi lệnh `gate.tests` |
| 5 | Đóng băng, review | `ticket send <card> --as SOLO --to REVIEW --phase REVIEW`, `ticket accept`, sub-agent review, `ticket done --agent "subagent:<model>" --note "PASS ..."` |
| 6 | Xem trước | `intake <card>`, rồi `release <card> --if-safe --as SOLO --dry-run` |
| 7 | Release | `release <card> --if-safe --as SOLO` |
| - | Tổng quan | `board` (ghi lại `PROGRESS.md`), `stale` (vé chờ quá lâu) |

```mermaid
flowchart TD
    A["Tạo card"] --> B["Baseline"]
    B --> C["Sửa trong vùng"]
    C --> D["Gate: quét bí mật + test"]
    D -->|FAIL| C
    D -->|PASS| E["Đóng băng: manifest + digest"]
    E --> F["Review bằng sub-agent chỉ đọc"]
    F -->|FAIL| G["Một vòng sửa"] --> D
    F -->|PASS| H{"Có đổi đường dẫn bảo vệ?"}
    H -->|Có| I["Người duyệt tự gõ dòng duyệt"] --> J["release --if-safe"]
    H -->|Không| J
```

**Review độc lập (bước 5).** Claude chạy `manifest <card>` và so digest với digest trong vé. Sau đó khởi động một
sub-agent chỉ có quyền Read, Grep, Glob, đưa cho nó card, digest đã đóng băng, các file và tiêu chí đạt (không đưa kết
luận của mình). Sub-agent trả `PASS` hoặc `FAIL` kèm phát hiện. Claude chạy lại `manifest <card>`; digest khác thì
review thành `OUTDATED`. Một `FAIL` được một vòng sửa; sau hai vòng cùng một vấn đề thì dừng và xem lại thiết kế.

**Đầu vào:** `.workflow/workflow.config.json`, `CARD.md` của card, các file trong vùng.
**Đầu ra** (trong `docs/cards/<card>/` theo mặc định):

| File | Ai ghi | Nội dung |
|---|---|---|
| `CARD.md` | Phiên làm việc (solo) | Phạm vi, Decisions (dòng duyệt), Acceptance, Review, Takeover, State log |
| `baseline.manifest` | `manifest --baseline` | Trạng thái vùng lúc bắt đầu; chỉ ghi một lần |
| `handoff/H-NN.json` | `ticket` | Vé: `card, n, from, to, phase, manifest_digest, state, agent, history[]`; vé đóng băng có thêm `manifest` |
| `receipts/gate.json` | `gate` | `manifest_digest, tests, tests_sha256, policy_sha256, secrets, skipped, result, by, at` |
| `receipts/release.json` | `release` (solo) | Kết quả release |
| `log.md` | `checkpoint`, `release` | Chỉ thêm dòng, không sửa dòng cũ |
| `<paths.process_docs>/PROGRESS.md` | `board` | Bảng tiến độ, do script tạo |

## 3. Công nghệ dùng

- **Python 3.8 trở lên, chỉ thư viện chuẩn.** `scripts/flow.py` từ chối chạy với Python cũ hơn 3.8. Gói
  `scripts/cardflow/` dùng `argparse`, `datetime`, `errno`, `fnmatch`, `hashlib`, `importlib`, `json`, `os`,
  `platform`, `re`, `shutil`, `stat`, `subprocess`, `sys`, `tempfile`, `time`.
- **SHA-256** (`hashlib`) cho manifest, digest, `tests_sha256`, `policy_sha256` (`scripts/cardflow/core.py`, `cards.py`, `gate.py`).
- **Shell của hệ điều hành** cho lệnh `gate.tests`: `cmd.exe` trên Windows, `/bin/sh` nơi khác (`scripts/cardflow/gate.py`).
- **PowerShell không cần** từ 2.1. File test cũ `*.Tests.ps1` chỉ chạy khi máy có `pwsh` (host `ps7`) hoặc PowerShell 5 (`ps5`).
- **Hook** `UserPromptSubmit` (`hooks/hooks.json`) chạy `hooks/flow_context.py` qua `hooks/run-hook.sh` (bash; trên
  Windows cần Git Bash). Hook dùng `json`, `os`, `re`, `sys`, `time`.
- **Bộ cài** `setup/install.py` dựa trên lõi chung `lib/aiskills/installer_core.py`; chọn lệnh Python bằng `setup/pylauncher.py`.

## 4. Điểm xử lý đáng chú ý

- **Manifest thay cho commit.** Mỗi dòng `<sha256>  <đường dẫn tương đối>` cho file được thêm, đổi hoặc xóa (xóa: băm
  `-`), sắp theo đường dẫn. Digest = SHA-256 của nội dung manifest (UTF-8, xuống dòng LF, có LF cuối) (`cards.py`).
  File chuyển chỗ hoặc đổi tên tính là "xóa đường dẫn cũ + thêm đường dẫn mới", nên file bảo vệ bị chuyển ra ngoài vẫn
  hiện tên cũ.
- **Gate.** Mỗi `test_*.py` trong vùng chạy bằng chính Python đó với `-I -B <file>` từ gốc dự án; mã thoát 0 là PASS.
  File test phải tự chạy khi được gọi (`if __name__ == "__main__": unittest.main()`). Không có test nào thì gate FAIL.
  Lệnh khai trong `gate.tests` có `name`, `run`, `cwd`, `timeout_s`; biên nhận ghi `cmd:<name>`.
- **Quét bí mật** trên mọi file trong vùng, chỉ báo file, dòng, tên quy tắc, không in giá trị. Các quy tắc trong
  `core.py`: khóa riêng (`PRIVATE KEY`), khóa AWS, khóa API dạng `sk-`, token GitHub, Slack, khóa Google, JWT, phép gán
  `password=` / `token=` ... có giá trị, mã phiên. Ghi chú vé và log cũng bị chặn nếu giống bí mật.
- **Biên nhận hết hạn (`OUTDATED`)** khi: digest khác manifest hiện tại; danh sách `gate.tests` đổi sau gate
  (`tests_sha256`); luật phát hành trong cấu hình đổi sau gate (`policy_sha256`: `mode`, `approver`, `solo`, `zones`,
  `gate.hosts`, `protected_paths`, `release`, `shared_paths`, `shared_paths_except`).
- **`release --if-safe` từ chối** (không ghi gì, mã 1) nếu thiếu một trong các điều kiện: gate PASS ở digest hiện tại;
  review PASS hoặc FIX-VERIFIED ở digest hiện tại, ghi bằng `subagent:<model>` (hoặc dòng `-> waives review` của người
  duyệt); không còn vé mở; đích thật không đổi từ baseline (vùng `task-folder`); mọi đường dẫn bảo vệ bị đổi có trong
  card và có dòng duyệt. Không có tùy chọn nào bỏ qua một bước kiểm.
- **Dòng duyệt** có một dạng cố định, khớp cả dòng (`has_approval` trong `cards.py`):
  `- <approver> <dd/MM HH:mm>: "<câu đã gõ>" -> approves <đường dẫn>[, <đường dẫn>]`. Người dùng tự gõ; Claude không
  viết thay.
- **Giới hạn ghi nhận:** `--as` và `--agent` chỉ được ghi lại, không chứng minh được; script không biết phiên nào gọi nó
  (`cli.py`, phần trợ giúp `release`).
- **Vùng (zones).** `in-place` (mặc định): vùng là đường dẫn thật, release không chép gì. `task-folder`: vùng là bản
  sao trong thư mục việc; với `release.apply: true`, release chép từng file sang đích, băm lại, dừng ở file lệch đầu tiên,
  không xóa file nào.
- **Thùng rác an toàn:** `trash move | list | restore | purge` chuyển file vào `<paths.trash>/<yyyyMMdd>/`, ghi
  `TRASH-LOG.md`; từ chối đường dẫn ngoài dự án, `.git`, file của flow, `protected_paths`, symlink / junction.

## 5. Cài đặt

**Chỉ gói `flow` (solo).**

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `qkit-v3.1.0.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-flow@qkit`
3. Mở phiên mới, gõ `/q-flow:card` (cài kiểu thư mục: `/flow-card`). Lần đầu Claude chạy `python <plugin>/setup/install.py --target .` (chạy thử, không ghi),
   cho xem kế hoạch, và chỉ chạy lại với `--apply` khi người dùng đồng ý. Thêm `--init-data` để tạo khuôn card.

Cài bằng thư mục (không qua marketplace): `python setup/install.py --target <thư mục dự án> --folder`, xem kế hoạch, rồi
thêm `--apply`. Chọn một trong hai cách: bật plugin rồi cài thêm `--folder` thì hook ngữ cảnh được đăng ký hai lần.

| Tùy chọn của `install.py` | Tác dụng |
|---|---|
| `--mode solo\|multi` | Chế độ; `multi` cho nhiều phiên (skill `tasks`); tên cũ `team` vẫn nhận và được đổi thành `multi` |
| `--language auto\|vi\|en\|ja` | Ngôn ngữ của dòng nhắc |
| `--init-data` | Tạo khuôn card; không bao giờ ghi đè file có sẵn |
| `--turnlog` | Hook ghi giờ từng lượt (tùy chọn) |
| `--agents-md` | Ghi thêm `AGENTS.md` cho công cụ AI khác |
| `--adopt` | Nhận quản lý file trùng tên chưa có trong bản ghi cài (có sao lưu) |
| `--uninstall`, `--rollback <stamp>`, `--list-backups` | Gỡ (thêm `--apply` để ghi, thiếu thì chạy thử), hoàn tác, liệt kê bản sao lưu |

Bộ cài kiểm mọi file của gói theo `MANIFEST.json` trước khi ghi. Mã thoát: 0 xong hoặc chạy thử, 1 lỗi, 2 dừng.

**Cùng các gói khác.** Không bắt buộc. Có skill `writing-style` thì báo cáo dùng skill đó; có thư mục `.qkb/` thì tra
thông tin bằng `kb-search` trước (`integrations.*` trong cấu hình, mặc định `auto`). Khóa chung `mode`, `language`,
`approver` đọc được từ `.qkit.json` ở gốc dự án (tên cũ `.ai-skills.json` vẫn đọc khi chưa có file mới).

**Chuyển từ bản 1 (tên `q-…`).** Skill `q-wf-card` thành `flow-card`; hook `ctxwatch.py` thành `flow_context.py`,
`turnlog.py` thành `flow_turnlog.py` (`setup/rename-map.json`). `python setup/migrate.py --target <dự án>` chạy thử và
in kế hoạch; `--apply` để làm thật (sao lưu từng bước, hoàn tác bằng `--rollback <stamp>`). Tên cũ còn gọi được qua skill
chuyển hướng tới bản 3.0.0. Card, vé, nhật ký cũ không cần sửa; khóa cấu hình bản 1 vẫn được đọc.

**Gói portable (Windows x64).** `qkit-v3.1.0-portable.zip` có kèm Python 3.12.10 nhúng của python.org (SQLite
có FTS5) và zip của 4 gói; không cần cài, không cần quyền admin. Giải nén vào một thư mục cố định, chạy
`install-all.cmd --target <thư mục dự án> q-flow` (chạy thử), thêm `--apply` để ghi. Với một tên gói, `install-all.cmd`
chạy `setup\install.py` của gói bằng Python đi kèm, thêm `--folder` và chuyển nguyên các tham số khác.
Để hook và cửa sổ lệnh mới dùng Python này: `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"`. Hook vẫn cần bash
(Git for Windows). README gốc ghi đã thử cài một gói và cả 4 gói trên máy không có Python trong PATH.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

**Cấu hình** `.workflow/workflow.config.json` (schema 3; mẫu `config/workflow.config.example.json`):

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo` hoặc `multi` (tên cũ `team`) |
| `approver` | `owner` | Tên trong dòng duyệt |
| `paths.*` | `docs/cards`, `docs/process`, `.workflow/scripts`, `.workflow/log`, `.workflow/trash` ... | Nơi đặt card, tài liệu, script, nhật ký, thùng rác |
| `zones.mode`, `zones.ignore` | `in-place`; `.git`, `node_modules`, `__pycache__`, `.pytest_cache` | Kiểu vùng; thư mục bỏ qua |
| `gate.hosts`, `gate.tests` | `["python"]`, `[]` | Nơi chạy test; lệnh test khai thêm |
| `release.apply` | `true` | Với `task-folder`: chép vùng sang đích khi release |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`, `.workflow/workflow.config.json`, `.github/workflows/`, `hooks/`, `migrations/` | Cần dòng duyệt khi đổi |
| `context.enabled`, `warn_tokens`, `strong_tokens` | `true`, 200.000, 500.000 | Ngưỡng của dòng nhắc ngữ cảnh |
| `integrations.*` | `auto` | Dùng `writing-style`, `kb-search` nếu có |

**Hook ngữ cảnh** (`flow_context.py`): đọc phần cuối transcript của phiên, lấy `input_tokens +
cache_read_input_tokens + cache_creation_input_tokens` của lượt trả lời gần nhất; vượt `warn_tokens` rồi
`strong_tokens` thì in một dòng (tối đa 160 ký tự), mỗi mức một lần mỗi phiên; luôn thoát 0, không chặn lời nhắc.

**Giới hạn đã biết** (README của gói): mới thử trên Windows, chưa thử macOS và Linux; script in thông báo bằng EN; review solo
dựa vào sub-agent của Claude Code, không thay được người kiểm với thay đổi nhạy cảm; gói không kèm chính sách AI của tổ
chức (`policy_file` trỏ tới file chính sách của dự án).

**Xử lý sự cố**

| Hiện tượng | Nguyên nhân thường gặp | Cách xử lý |
|---|---|---|
| `REFUSED: flow.py needs Python 3.8 or newer` | Python cũ | Cài Python mới hơn, trên Windows thử `py -3` |
| Gate FAIL "no tests" | Vùng không có `test_*.py` và `gate.tests` trống | Thêm test hoặc khai lệnh trong `gate.tests` |
| Gate FAIL dù test đúng | File test thiếu khối `if __name__ == "__main__":` | Thêm khối đó |
| Release báo biên nhận `OUTDATED` | File, `gate.tests` hoặc luật phát hành đổi sau gate | Chạy gate lại |
| Review `OUTDATED` | File đổi sau khi đóng băng | Đóng vé bằng ghi chú `OUTDATED ...`, gate và đóng băng lại |
| Dòng nhắc in hai lần | Vừa bật plugin vừa cài `--folder` | Chỉ giữ một cách cài |
| Hook lỗi mã 1 hoặc 127 trên Windows | Không có Git Bash | Cài Git for Windows; skill vẫn chạy, chỉ mất dòng nhắc |

**Kiểm thử** (từ thư mục gói `plugins/q-flow/`):

```bash
python -I -B tests/run_tests.py        # hook, bộ cài, skill, lệnh card (tests/test_*.py)
python -I -B tests/red_proof.py        # bản cố ý sai của release, gate, ticket, quét bí mật phải FAIL
python -I -B tests/red_proof_trash.py  # bản cố ý sai của lệnh trash phải FAIL
```

Lần chạy ngày 02/12/2026 (Windows 10, Python 3.12.6): `run_tests.py` chạy 192 test, OK, 0 bỏ qua.
