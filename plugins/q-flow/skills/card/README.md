Tiếng Việt · [English](README.en.md)

# q-flow:card: luồng card cho thay đổi code và script

Gói `q-flow` · phiên bản 4.3.0 · skill do mô hình tự gọi hoặc người dùng gõ · chạy được một mình (chế độ `solo`, mặc định)

## 1. Skill làm gì, khi nào dùng

`q-flow:card` cho mỗi thay đổi code hoặc script đi qua một "card": chụp trạng thái trước khi sửa (baseline), sửa trong
vùng đã khai, chạy test (gate), đóng băng bản cuối, nhờ một sub-agent chỉ đọc review độc lập, rồi mới phát hành (release).

Bốn thứ skill này giữ được mà không cần git: bản đóng băng theo mã băm, cổng release tự từ chối khi thiếu bằng chứng,
dòng duyệt do người gõ, và biên nhận test. Claude Code có sẵn nhiều tính năng gần giống; khi nào dùng cái nào: xem bảng so
sánh ở [README của `tasks`](../tasks/README.md), mục 2.

**Dùng khi** thay đổi cần kiểm chứng trước khi giao: sửa module, script, file cấu hình được bảo vệ, hoặc thứ gửi ra ngoài
dự án. Ví dụ câu gọi (lấy từ bộ thử kích hoạt `evals/card.triggers.json`):

- "Tạo card mới cho việc đổi cách tính phí vận chuyển trong src/cart.py, chạy test và cho một bên review độc lập trước khi phát hành."
- "Mình vừa sửa xong script backup. Chạy gate rồi đóng băng bản này giúp mình để review."
- "Do a dry-run release of the todo app export fix and tell me what would block it."

**Không dùng khi**: sửa một chỗ nhỏ, dễ quay lui, không đụng đường dẫn bảo vệ hay giao diện chung; sửa lỗi thông thường (dùng
`q-code:debug`, `q-code:change`); tài liệu văn bản; giải thích code. Dự án chưa có `.workflow/` mà bạn không nhắc tới card
thì skill không mời cài. Push, merge, deploy, ghi lên production nằm ngoài skill.

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-flow@qkit`) | `/q-flow:card` |
| Cài bằng thư mục (`--folder`) | `/flow-card` (skill nằm ở `.claude/skills/flow-card/`) |

Tham số gợi ý: `[new <name> | status | gate <card> | release <card>]`.

## 2. Cách hoạt động

Mọi lệnh chạy từ gốc dự án: `q flow <lệnh> ...`. Claude có hỏi trước hay không là theo `autonomy.level`: `standard` (mặc định)
chạy luôn các lệnh card, `cautious` hỏi trước mỗi lệnh có ghi file. Quyền chạy lệnh của Claude Code vẫn áp dụng như thường.
Lệnh nào đọc, lệnh nào ghi: bảng ở [solo.md](references/solo.md), mục 2.

| # | Bước | Lệnh |
|---|---|---|
| 1 | Tạo card | Chép `<paths.cards>/_TEMPLATE/` thành `<paths.cards>/<NNN>-<slug>/`; điền vùng, đường dẫn bảo vệ, Acceptance, mức `risk_class` |
| 2 | Baseline (một lần, trước khi sửa) | Ghi đường về ở mục Rollback, rồi `manifest <card> --baseline --as SOLO`; không có git thì thêm `--keep-copy` |
| 3 | Sửa tại chỗ | Chỉ trong vùng của card; sửa lỗi thì viết test hỏng trước và ghi bằng `checkpoint ... --check "RED: ..."` |
| 4 | Gate, đóng băng | `review start <card> --as SOLO`: xem file ngoài vùng, quét bí mật, chạy mọi `test_*.py` trong vùng và mọi lệnh `gate.tests`, gửi và nhận vé review |
| 5 | Review | Sub-agent chỉ đọc, rồi `review done <card> --as SOLO --agent "subagent:<model>" --report receipts/review-NN.md --note "PASS ..."`: ghi kết luận, in luôn những gì `release` sẽ kiểm |
| 6 | Release | `release <card> --if-safe --as SOLO --dry-run`, rồi bỏ `--dry-run` |
| - | Tổng quan | `board` (ghi lại `PROGRESS.md`), `stale` (vé chờ quá lâu) |

Card mức `low` không phải sửa lại lần nào: 5 lệnh (baseline, `review start`, `review done`, `release` hai lần), sửa lỗi thêm một `checkpoint`.
Lệnh rời (`scope-check`, `gate`, `ticket send`, `ticket accept`, `ticket done`, `intake`) vẫn dùng được khi cần làm lại một phần;
lệnh gộp kiểm đúng như từng lệnh rời, không bỏ bước nào.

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

**Mức của card.** `low`, `medium`, `critical` quyết định ai review và cần thêm bằng chứng gì; việc nhỏ nhất thì không cần card.
Bảng đủ: [solo.md](references/solo.md), mục 1. Mốc 200 dòng trong bảng là ước lượng, chưa đo.

**Review độc lập.** Claude so digest hiện tại với digest trong vé, rồi giao cho một sub-agent chỉ có quyền Read, Grep, Glob:
card, digest, file đã đổi, bản cũ hoặc diff, không kèm lý lẽ của mình. Sub-agent trả một dòng cho mỗi tiêu chí (đạt, không đạt,
không kiểm được), phát hiện kèm `file:line`, điều chưa xét, và `PASS` hoặc `FAIL`. Câu trả lời được lưu nguyên văn làm báo cáo;
không có báo cáo thì không có PASS. Lệnh cũng đọc báo cáo: báo cáo tự kết luận FAIL, có dòng "Not met" hoặc "FAIL", còn lỗi Critical
hoặc Major, hay không có `file:line` nào thì không ghi được PASS, và lời từ chối nêu đúng dòng đó. Dòng nào lệnh không chắc thì
chỉ cảnh báo. Lệnh đọc bảng, dòng tiêu chí và nhãn mức độ, không đọc câu văn tự do, nên vẫn cần tự đọc báo cáo. Digest đổi trong lúc review thì kết quả là `OUTDATED`. Một `FAIL` được một vòng sửa; sau hai
vòng cùng một vấn đề thì dừng và xem lại thiết kế.

**Đầu vào:** `.workflow/workflow.config.json`, `CARD.md` của card, các file trong vùng.
**Đầu ra** (trong `docs/cards/<card>/` theo mặc định):

| File | Ai ghi | Nội dung |
|---|---|---|
| `CARD.md` | Phiên làm việc (solo) | Phạm vi, Rollback, Decisions (dòng duyệt), Acceptance, Review, Takeover, State log |
| `baseline.manifest`, `baseline.policy.json` | `manifest --baseline` | Trạng thái vùng, luật release và `gate.tests` lúc bắt đầu; chỉ ghi một lần |
| `baseline.copy/` | `manifest --baseline --keep-copy` | Bản chép vùng để quay lui, tối đa 200 MB; xóa bằng tay |
| `handoff/H-NN.json` | `ticket` | Vé: người gửi, người nhận, digest, trạng thái, lịch sử, báo cáo review kèm mã băm |
| `receipts/gate.json` | `gate` | Digest, danh sách file, từng lệnh test, số test đã chạy, 5 dòng cuối, kết quả |
| `receipts/review-NN.md` | Phiên làm việc | Câu trả lời của người review, giữ nguyên văn |
| `receipts/release.json` | `release` (solo) | Kết quả release |
| `log.md` | `checkpoint`, `release` | Chỉ thêm dòng, không sửa dòng cũ |

## 3. Công nghệ dùng

- **Một chương trình `q`** (Rust), không cần Python để chạy lệnh card. Gói `q-core` đưa `q` vào máy; có bản cho Windows x64 và
  Linux x64. Thiếu `q` thì skill nói rõ bước nào không chạy được, không đoán kết quả.
- **Python 3 chỉ cần cho file `test_*.py`** trong vùng. Máy không có Python 3 thì các file đó làm gate FAIL; khai lệnh test trong
  `gate.tests`.
- **SHA-256** cho manifest, digest, báo cáo review, danh sách `gate.tests` và luật release.
- **Shell của hệ điều hành** cho lệnh `gate.tests`: `cmd.exe` trên Windows, `/bin/sh` nơi khác. File test cũ `*.Tests.ps1` cần
  PowerShell 7 (`pwsh`) hoặc PowerShell 5, theo `gate.hosts`.

## 4. Điểm xử lý đáng chú ý

- **Manifest thay cho commit.** Mỗi dòng `<sha256>  <đường dẫn tương đối>` cho file được thêm, đổi hoặc xóa (xóa: `-`). File đổi
  tên tính là xóa đường dẫn cũ và thêm đường dẫn mới, nên file bảo vệ bị chuyển ra ngoài vẫn hiện tên cũ.
- **Baseline muộn bị phát hiện.** Manifest rỗng (`entries: 0`) thì `gate` và `release` từ chối. Có git mà vùng đã bị sửa trước
  baseline thì lệnh cảnh báo, và `release` liệt kê lại các file đó.
- **Bộ kiểm bị khóa từ baseline.** Đổi `gate.tests` hoặc luật release giữa chừng thì `release` đòi dòng duyệt cho
  `.workflow/workflow.config.json`. Card làm từ bản 3.1.0 cũng cần một dòng như vậy.
- **Quét bí mật** trên mọi file trong vùng: khóa riêng, khóa API, token, phép gán mật khẩu có giá trị. Chỉ báo file, dòng, tên quy
  tắc, không in giá trị.
- **Biên nhận hết hạn (`OUTDATED`)** khi file, `gate.tests` hoặc luật release đổi sau gate. Biên nhận PASS với 0 test đã chạy vẫn là
  "chưa kiểm": Claude phải đọc số test.
- **Dòng duyệt** có một dạng cố định, do người dùng tự gõ:
  `- <approver> <dd/MM HH:mm>: "<câu nêu digest <12 ký tự đầu>>" -> approves <đường dẫn>[, <đường dẫn>]`. Digest đổi thì dòng hết
  hiệu lực. `q` chỉ so đường dẫn; việc so digest là của Claude và của bạn.
- **Vùng (zones).** `in-place` (mặc định): vùng là đường dẫn thật, release không chép gì. `task-folder`: vùng là bản sao trong thư
  mục việc; `release.apply: true` thì release chép sang đích, băm lại, dừng ở file lệch đầu tiên, không xóa file nào.
- **Chưa phải bằng chứng máy:** `--as`, `--agent` và báo cáo review do phiên ghi ra. Với dự án GitHub, hãy bật branch protection để
  chắc phần người duyệt: `q` không biết ai đã gõ dòng duyệt.

## 5. Cài đặt

1. `/plugin marketplace add <thư mục bộ>` (từ GitHub: `mquan1192/ai-skills`), rồi `/plugin install q-flow@qkit`.
2. Mở phiên mới, gõ `/q-flow:card`. Lần đầu Claude chạy `q setup plugin flow --target . --init-data` (chạy thử, không ghi), cho xem kế
   hoạch, và chỉ thêm `--apply` khi bạn đồng ý.

| Tùy chọn của `q setup plugin flow` | Tác dụng |
|---|---|
| `--mode solo\|multi` | Chế độ; `multi` cho nhiều phiên (skill `tasks`) |
| `--language auto\|vi\|en\|ja` | Ngôn ngữ của dòng nhắc |
| `--init-data` | Tạo khuôn card; không bao giờ ghi đè file có sẵn |
| `--agents-md` | Ghi thêm `AGENTS.md` cho công cụ AI khác |
| `--folder` | Chép skill vào `.claude/`; chọn cách này hoặc plugin, không dùng cả hai |
| `--uninstall`, `--rollback <stamp>`, `--list-backups` | Gỡ (thêm `--apply` để ghi), hoàn tác, liệt kê bản sao lưu |

Tùy chọn khác, cập nhật, nâng cấp từ bản cũ và gỡ cài: [docs/details.md](../../docs/details.md). Card, vé, nhật ký cũ không cần sửa.
Có skill `q-write` thì báo cáo dùng skill đó; có thư mục `.qkb/` thì tra thông tin bằng `q-kb:search` trước.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

**Cấu hình** `.workflow/workflow.config.json` (schema 3; mẫu `config/workflow.config.example.json`):

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode`, `approver` | `solo`, `owner` | Chế độ; tên trong dòng duyệt |
| `autonomy.level` | `standard` | `cautious`: hỏi trước mỗi lệnh có ghi |
| `paths.cards`, `paths.trash` | `docs/cards`, `.workflow/trash` | Nơi đặt card và thùng rác |
| `zones.mode`, `zones.ignore` | `in-place`; `.git`, `node_modules`, `__pycache__`, `.pytest_cache` | Kiểu vùng; thư mục bỏ qua |
| `gate.tests` | `[]` | Lệnh test của dự án, khai trước khi chụp baseline |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/workflow.config.json`, `hooks/`, `migrations/` ... | Đổi thì cần dòng duyệt |

**Giới hạn đã biết:** lệnh in tiếng Anh; review solo dựa vào sub-agent của Claude Code, không thay được người kiểm với thay đổi
nhạy cảm; `release` không tự chạy `scope-check`, nên test nằm ngoài vùng bị làm yếu chỉ `scope-check`, `review start`, `review done`
thấy. Trong dự án git, file mà git bỏ qua (như `target/`) chỉ được đếm, `scope-check --ignored` liệt kê.

**Xử lý sự cố**

| Hiện tượng | Nguyên nhân thường gặp | Cách xử lý |
|---|---|---|
| Không tìm thấy lệnh `q` | `q-core` chưa cài, hoặc phiên mở trước khi cài | Cài `q-core`, mở phiên mới |
| Gate FAIL "no tests" | Vùng không có `test_*.py` và `gate.tests` trống | Khai lệnh test của dự án; không thêm test rỗng |
| Gate hoặc release báo manifest rỗng | Baseline chụp sau khi sửa, hoặc sai vùng | Lấy lại bản cũ (`git stash`), tạo card mới và chụp lại |
| Gate FAIL dù test đúng | File test thiếu khối `if __name__ == "__main__":` | Thêm khối đó |
| Release báo `OUTDATED` | File, `gate.tests` hoặc luật release đổi sau gate | Chạy gate lại |
| Review `OUTDATED` | File đổi sau khi đóng băng | Đóng vé bằng ghi chú `OUTDATED ...`, gate và đóng băng lại |
| `ticket done` từ chối PASS | Thiếu `--report`, hoặc báo cáo đã dùng cho vé khác | Lưu câu trả lời của người review rồi đưa đường dẫn vào `--report` |
| Từ chối PASS vì nội dung báo cáo | Báo cáo tự ghi FAIL, "Not met", lỗi Critical / Major, hoặc không có `file:line` | Mở dòng mà thông báo nêu. Ghi `FAIL` rồi sửa, hoặc cho review lại; không sửa báo cáo |
| `review start` dừng vì file ngoài vùng | Có file đổi ngoài vùng của card | Thêm file vào card, hoặc nêu lý do bằng `--outside "..."` |

**Kiểm thử:** lệnh card được kiểm bằng bài kiểm tra Rust của crate `qflow` trong kho mã.
