Tiếng Việt · [English](README.en.md)

# flow: quy trình card cho code và script, một phiên là đủ

Phiên bản 2.1.0 · Apache License 2.0 · Một trong 4 gói độc lập của repo này ([tổng quan](../../README.md))

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Khi nhờ Claude sửa code hoặc script, bạn muốn biết chính xác "đã đổi gì", "test đã chạy chưa" và "ai xem lại". Gói này
buộc mỗi thay đổi đi qua một card: chụp trạng thái trước khi sửa, sửa tại chỗ, chạy test, đóng băng bản cuối, nhờ một
sub-agent chỉ đọc xem lại, rồi mới cho phát hành. Không cần git. Mặc định chỉ một phiên Claude làm hết các bước.
Khi dự án lớn hơn, bạn bật chế độ nhóm: một trưởng nhóm giao việc cho nhiều phiên, một phiên khác kiểm tra.

### Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm |
|---|---|
| `/flow-card new sửa-lời-chào` | Tạo card, chụp baseline, hỏi vùng được sửa và tiêu chí đạt |
| `/flow-card gate 001-sua-loi-chao` | Chạy test của card và quét bí mật, ghi biên nhận PASS hoặc FAIL |
| `/flow-card release 001-sua-loi-chao` | Đóng băng, gọi sub-agent review, xem thử rồi phát hành nếu đủ điều kiện |
| `/flow-card status` | Hiện bảng tiến độ các card và vé chờ quá lâu |
| `/flow-team`, `/flow-lead` | Chỉ ở chế độ nhóm: quy tắc chung cho mọi phiên, việc của trưởng nhóm |

**Sơ đồ: một card từ lúc tạo đến khi phát hành**

```mermaid
flowchart LR
    A["flow-card new"] --> B["Baseline"]
    B --> C["Sửa trong vùng"]
    C --> D["gate: test<br/>+ quét bí mật"]
    D -->|FAIL| C
    D -->|PASS| E["Đóng băng"]
    E --> F["Review: sub-agent<br/>chỉ đọc"]
    F -->|FAIL| C
    F -->|PASS| G["release"]
```

### Cài trong 3 bước

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.1.0.zip`; từ GitHub: `<owner>/ai-skills`)
2. `/plugin install flow@ai-skills`
3. Mở phiên mới, gõ `/flow-card`. Lần đầu Claude cho bạn xem kế hoạch cài (chạy thử, chưa ghi gì) và chỉ ghi khi bạn đồng ý.

Cài bằng thư mục (không qua marketplace): `python setup/install.py --target <thư mục dự án>` để xem kế hoạch, rồi thêm
`--apply` để ghi. Thêm `--init-data` để tạo thư mục card mẫu.

Chọn một trong hai: plugin, hoặc `--folder` (chép skill vào `.claude/skills/`, thêm dòng hook vào `.claude/settings.json`). Bật plugin rồi cài thêm `--folder` thì hook ngữ cảnh được đăng ký hai lần và câu nhắc có thể in hai lần.

### Kiểm đã chạy

Mở phiên mới, gõ `/flow-card status`. Bạn sẽ thấy bảng tiến độ (trống nếu chưa có card). Thử nhanh: tạo card mẫu theo
[ví dụ](docs/demo.vi.md); `release` từ chối khi thiếu biên nhận gate là dấu hiệu các bước kiểm đang chạy.

### Gỡ · Cần gì

`/plugin uninstall flow@ai-skills` (cài bằng thư mục: `python setup/install.py --target <thư mục dự án> --uninstall --apply`, bỏ `--apply` để chạy thử;
thư mục card, nhật ký và cấu hình được giữ lại, mỗi mục giữ lại có một dòng "Giữ lại" khi gỡ). Cần: Claude Code, Python 3.8 trở lên (máy Windows x64 không có Python: gói portable `ai-skills-v2.1.0-portable.zip`, xem README gốc).

### Dành cho AI khi được giao cài gói này

1. Chạy thử `python setup/install.py --target <thư mục dự án>` (không ghi gì), đọc kế hoạch: file sẽ ghi, xung đột, phần gộp.
2. Trình người dùng kế hoạch, kể cả việc tạo mới `CLAUDE.md` hoặc `.claude/settings.json` nếu dự án chưa có, rồi hỏi có cài không.
3. Chỉ khi người dùng đồng ý mới chạy lại với `--apply`. Không tự sửa `CLAUDE.md`, `AGENTS.md`, `.claude/settings.json` đã có ngoài khối của gói; không cài thêm gói nào khác.

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cài vào đâu

| Nơi ghi | Nội dung | Khi nào |
|---|---|---|
| `.workflow/workflow.config.json` | Cấu hình (mục sau); file có sẵn thì giữ giá trị, thêm khóa còn thiếu | Cài |
| `.workflow/scripts/` | `flow.py` và gói `cardflow/` (Python) | Cài |
| `.workflow/install-record.json`, `.workflow/backup/` | Bản ghi cài và bản sao lưu file bị thay | Cài |
| Khối trong `CLAUDE.md` | Đoạn ngắn trỏ tới skill `flow-card` (không nạp `AGENTS.md`) | Cài |
| `<paths.cards>/_TEMPLATE/`, `README.md` | Khuôn card | `--init-data`, không bao giờ ghi đè |
| `.workflow/hooks/` | Bản sao hook: `flow_common.py`, `run-hook.sh`, `lib/`; thêm `flow_context.py`, `i18n/` khi `--folder`; thêm `flow_turnlog.py` khi `--turnlog` | `--folder` hoặc `--turnlog` |
| `AGENTS.md` | Bản đầy đủ quy tắc cho công cụ AI khác | `--agents-md` |
| Thư mục `lead/`, `ROLES.md`, `NAMES.md`, `POLICY.md`, `roles/` | Khuôn cho chế độ nhóm | `--init-data --mode team` |
| `.claude/skills/flow-*`, dòng hook trong `.claude/settings.json` | Cài thư mục: skill (nhóm: thêm `flow-team`, `flow-lead`) và hook | `--folder` |

### Cấu hình

`.workflow/workflow.config.json` (schema 2). Khóa chung `mode`, `language`, `approver` còn đọc được từ `.ai-skills.json`.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo` hoặc `team` |
| `language` | `auto` | Ngôn ngữ trả lời |
| `approver` | `owner` | Tên người duyệt, dùng trong dòng duyệt của card |
| `paths.*` | `docs/cards`, `docs/process`, `lead`, `.workflow/scripts`, `.workflow/log`, `.workflow/trash` | Nơi đặt card, tài liệu quy trình, thư mục trưởng nhóm, script, nhật ký, thùng rác |
| `zones.mode` | `in-place` | `in-place`: vùng là đường dẫn thật; `task-folder`: vùng nằm trong thư mục việc |
| `solo.review` | `subagent` | Cách review ở chế độ solo |
| `gate.hosts` / `gate.tests` | `["python"]` / `[]` | Nơi chạy test: `test_*.py` chạy bằng Python; `ps7` / `ps5` chỉ cho file `*.Tests.ps1` cũ. Lệnh test khai thêm (`name`, `run`, `cwd`, `timeout_s`) |
| `release.apply` | `true` | Với `task-folder`: chép vùng sang đích khi release |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`, `.workflow/workflow.config.json`, `.github/workflows/`, `hooks/`, `migrations/` | Đổi các đường dẫn này cần dòng duyệt của người duyệt |
| `context.*` | bật; 200.000 / 500.000 | Ngưỡng nhắc ngữ cảnh (`warn_tokens`, `strong_tokens`) |
| `turnlog.enabled` | `false` | Ghi giờ từng lượt (cần `--turnlog`) |
| `integrations.*` | `auto` | Dùng skill `writing-style` và `kb-search` nếu có |
| `team.*` | không có (chế độ solo) | Vai trò, bản đồ phiên, báo cáo, sprint: chỉ thêm khi chọn chế độ nhóm (`--mode team` hoặc cấu hình đang `mode: team`), lấy từ `config/workflow.config.team.json`; giá trị đã có không bị ghi đè |

### Hook

| Sự kiện | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|
| `UserPromptSubmit` (`flow_context.py`, trong gói) | Khi ngữ cảnh vượt `warn_tokens`, rồi vượt `strong_tokens`; mỗi mức một lần mỗi phiên; ngoài ra im lặng | 160 | `context.enabled: false` |
| `UserPromptSubmit`, `Stop`, `SubagentStop` (`flow_turnlog.py`, chỉ khi cài `--turnlog`) | Không in gì; ghi một dòng JSON mỗi sự kiện, không có nội dung lời nhắc | 0 | `turnlog.enabled: false` hoặc gỡ dòng hook |

Hook luôn thoát mã 0, không chặn lời nhắc, không đi theo liên kết tượng trưng.

Nhật ký lượt (`<paths.process_log>/turns/`) có mã phiên. Bộ cài thêm `log/turns/` vào `.workflow/.gitignore`; nếu đổi `paths.process_log` ra ngoài `.workflow/` và repo công khai, hãy tự thêm thư mục đó vào `.gitignore`.

### Chế độ solo / team, dùng cùng gói khác

- `solo` (mặc định): chỉ `/flow-card`; vai trò `SOLO`; review bằng sub-agent chỉ đọc; vùng làm tại chỗ.
- `team`: thêm `/flow-team` và `/flow-lead`, vai trò LEAD, DOCS, BUILD, REVIEW, OPS, vé giữa các phiên. Đổi bằng `mode: team` và `--init-data --mode team`.
- Dùng cùng gói khác (tùy chọn): có skill `writing-style` thì dùng cho báo cáo; có thư mục `.qkb/` thì tra thông tin bằng `kb-search` trước. Không cài thì flow vẫn chạy đủ.

**Sơ đồ: solo và team**

```mermaid
flowchart TB
    subgraph SOLO["solo, mặc định"]
        direction LR
        S1["Một phiên<br/>flow-card"] --> S2["Review<br/>sub-agent"]
    end
    subgraph TEAM["team"]
        direction LR
        AP["Người duyệt"] --> L["LEAD"]
        L -->|"vé"| B["BUILD"]
        B -->|"vé đóng băng"| R["REVIEW"]
        R -->|"PASS / FAIL"| L
    end
```

Chi tiết vai trò (DOCS, OPS, SECRETARY) và luồng vé: README của `flow-team`.

### Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | Chỉ `flow-card` (khoảng 500 ký tự); `flow-team`, `flow-lead` chỉ gọi tay nên không nạp | Nội dung `SKILL.md` (tối đa 150 dòng) khi dùng | `python -I -B tools/budget_check.py --plugin plugins/flow` |
| Tài liệu tham chiếu | Không | Chỉ khi skill chỉ tới | Đếm byte file trong `skills/*/references/` |
| Khối `CLAUDE.md` | Tối đa 400 ký tự | Mỗi phiên | `wc -c` trên khối giữa hai dấu `ai-skills:flow` |
| Hook | Không có chữ nào khi không vượt ngưỡng | Một dòng ≤ 160 ký tự | Xem mục Hook |

### Nâng cấp và chuyển từ tên cũ

Từ bộ quy trình bản 1.x: chạy lại bộ cài; file chưa ai sửa được thay (bản cũ vào `.workflow/backup/`), file đã sửa được giữ
và báo xung đột. Bảng tên cũ và tên mới nằm ở `setup/rename-map.json`. Tên skill cũ vẫn dùng được qua skill chuyển hướng
do bước migrate tạo, đến bản 3.0.0. Config cũ vẫn đọc được; thẻ, vé, nhật ký cũ không cần sửa. `AGENTS.md` cũ không còn
được nạp tự động; muốn giữ thì cài với `--agents-md`.

### An toàn

- Mạng: gói không gọi mạng. Nơi ghi: `.workflow/`, thư mục card, khối trong `CLAUDE.md`; mọi thay đổi có kế hoạch chạy thử trước và bản sao lưu.
- Lõi cài so SHA-256 của file; file người dùng đã sửa không bị ghi đè.
- Release chỉ chép trong dự án. Push, merge, deploy, ghi lên production nằm ngoài quy trình.
- Đường dẫn bảo vệ cần dòng duyệt do người dùng tự gõ; AI không tự viết dòng này.
- Dọn file an toàn: `python .workflow/scripts/flow.py trash move <đường dẫn>... --reason "<lý do>" [--by <tên>] [--dry-run]` chuyển vào `<paths.trash>/<yyyyMMdd>/` (giữ đường dẫn tương đối, ghi `TRASH-LOG.md`). `trash list [--days N]` xem id, tuổi, hạn khôi phục; `trash restore <id|đường dẫn>... [--dry-run]` trả về chỗ cũ (không ghi đè, chỉ trong `trash.keep_days`, mặc định 7 ngày); `trash purge [--days N] [--dry-run]` là lệnh duy nhất xóa hẳn. Từ chối (không chuyển gì, mã 1): ngoài dự án, gốc dự án, `.git`, thùng rác, file của flow (`workflow.config.json`, `install-record.json`, `.workflow/scripts/`, `.workflow/backup/`), `protected_paths`, mọi symlink / junction, đường dẫn không tồn tại.
- Gỡ cài xóa: file gói đã cài mà chưa ai sửa, khối trong `CLAUDE.md`, dòng hook trong `.claude/settings.json`, trạng thái hook `.workflow/local/`, bản sao chờ gộp `.workflow/pending/`, thư mục rỗng còn lại; `CLAUDE.md` và `.claude/settings.json` do bộ cài tạo thì xóa luôn nếu đã rỗng.
- Gỡ cài giữ lại, có dòng "Giữ lại" cho từng mục (xóa tay nếu không cần): `.workflow/workflow.config.json` và bản đồ phiên (cấu hình của bạn, dùng lại khi cài lại); thư mục card, tài liệu quy trình, thư mục trưởng nhóm, nhật ký, thùng rác (dữ liệu của bạn); file `--init-data` và file bạn đã sửa; `.workflow/backup/` (để hoàn tác lần gỡ bằng `--rollback`).

### Kiểm thử

`python -I -B tests/run_tests.py` (hook, bộ cài, bảng chữ, lệnh card) và `python -I -B tests/red_proof.py`.
Mỗi bước kiểm quan trọng (từ chối release, quét bí mật) có một bản "red proof": bản cố ý sai phải FAIL.

### Giới hạn đã biết

- Từ 2.1 các lệnh card chạy bằng Python 3.8 trở lên, không cần PowerShell. Đã thử trên Windows; macOS và Linux chưa thử.
- Script in thông báo tiếng Anh; chữ tiếng Việt và tiếng Nhật chỉ có ở skill, hook và README.
- Gói không kèm hook bảo vệ hay chính sách AI của tổ chức; `team.policy_file` trong `.workflow/workflow.config.json` trỏ tới file chính sách của bạn.
- Review độc lập ở chế độ solo dựa vào sub-agent của chính Claude Code; không thay được người kiểm với thay đổi nhạy cảm.

### Giấy phép và bên thứ ba

Apache License 2.0. Chỉ dùng thư viện chuẩn của Python; không có thành phần bên thứ ba.
