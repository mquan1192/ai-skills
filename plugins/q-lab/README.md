Tiếng Việt · [English](README.en.md)

# q-lab: xưởng làm skill, để tạo, soát, thử, nhận nguồn ngoài và đóng gói một skill hoặc plugin

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| 🎯 Làm gì | Giúp người làm skill đi hết một vòng: dựng thư mục skill từ mẫu, soát lỗi, thử xem Claude có gọi đúng skill không, kiểm code và giấy phép của nguồn bên ngoài trước khi dùng, rồi đóng plugin thành một file zip kiểm lại được |
| 👍 Hợp khi | Bạn viết hoặc sửa skill và plugin của nhóm; bạn muốn dùng một skill tải từ GitHub mà phải biết nó có an toàn và có được chép không |
| 🚫 Không hợp khi | Bạn chỉ dùng skill (không làm skill): gói này không cần. Muốn đánh giá chất lượng nội dung của skill thì cần người đọc; gói chỉ kiểm phần máy kiểm được |
| ⌨️ Tự chạy khi | Không tự chạy. Cả 5 skill chỉ chạy khi bạn gõ lệnh, nên không tốn ngữ cảnh khi bạn không dùng |
| 💾 Ghi vào đâu | `new` ghi thư mục skill khi có `--apply`; `import copy` ghi thư mục đích và một file `NOTICES-<mã>.md` khi có `--apply`; `pack` ghi zip và `SHA256SUMS.txt` khi có `--apply`; `lint`, `eval validate`, `eval plan`, `score-pair`, `import scan` không ghi gì (trừ file báo cáo bạn chỉ định bằng `--out`) |
| 🔧 Cần gì | Claude Code và lệnh `q` của gói q-core (Windows x64, Linux x64); thiếu `q` thì skill nêu cách kiểm tay và nói rõ kiểm nào chưa chạy. `eval run` cần lệnh `claude` đã đăng nhập |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-lab:new invoice-check` | Chạy thử việc dựng thư mục skill từ mẫu, chưa ghi | `new_skill: DRY RUN (nothing written), 1 file(s)` rồi danh sách file |
| `/q-lab:lint plugins/q-lang` | Soát chỉ đọc skill và plugin | `skill_lint: OK (0 error(s), 12 warning(s) in 12 skill(s); descriptions the model may call: 0 characters)` |
| `/q-lab:eval plan plugins/q-lab --lang en --skill lint` | Liệt kê lệnh `claude -p` và ước tính chi phí, chưa chạy | `plan: 8 case(s) x 3 run(s) = 24 claude run(s); about 600,000 input tokens at 25000 per run (estimate; measure one run first)` |
| `/q-lab:import scan nguon.zip` | Quét 5 loại rủi ro và giấy phép của nguồn ngoài, không giải nén, không chạy | `import_source: REVIEW (nguon: 18 file(s); HIGH 0, MEDIUM 1, LOW 0; licence: Apache-2.0 = permissive)` |
| `/q-lab:pack build plugins/q-lab` | Kiểm 5 điều kiện rồi nói sẽ ghi zip nào, chưa ghi | `pack_plugin: DRY RUN (nothing written) dist/q-lab-v4.3.0.zip (… file(s), … bytes, SHA-256 …, new)` |

## 🔬 Bên trong chạy thế nào

Công nghệ: các lệnh `q lab …` trong một chương trình Rust duy nhất, không cài thêm gói, không gọi mạng. Vòng làm skill: `new` → `lint` → `eval` → `import` → `pack`; mỗi skill một lệnh, riêng `eval` có thêm lệnh so hai bản.

1. 🧱 **new** (`q lab new-skill`): kiểm tên (chữ thường, số, gạch nối), dựng danh sách file, từ chối nếu thư mục hoặc file đã có, chỉ ghi khi có `--apply`. 💡 Khung ca thử cố ý chứa câu hỏi giữ chỗ để `eval validate` không cho qua đến khi bạn viết câu thật. Lỗi gặp phải khi làm thử việc ấy lúc chưa có skill được lưu thành ca thử (`evals/<ca>/`); skill giữ kỷ luật có thêm ca áp lực: gấp giờ, đã làm dở, người có quyền bảo bỏ qua. Skill cá nhân trong `.claude/skills` thì gọn hơn: chỉ thư mục skill và `lint`, ca thử là tùy chọn. Bước không hoàn tác được (gửi, xóa, đăng) đứng sau một lời đồng ý trong cùng lượt, nên Claude vẫn tự mở được skill.
2. 🩺 **lint** (`q lab skill-lint`): đọc SKILL.md (frontmatter, mô tả, cỡ), từng file con (file được nhắc tên có thật không, bí mật, kết thúc dòng, cú pháp script Python) và plugin.json. 💡 Kỹ thuật khó: **mỗi luật một mã, từ `QL01` đến `QL34`**; lỗi nặng in trước, mỗi lỗi kèm mã và cách sửa (bảng luật: [lint-rules.md](skills/lint/references/lint-rules.md)). Có lệnh `claude` thì chạy thêm `claude plugin validate`, bộ kiểm của chính nền tảng.
3. 🧪 **eval** (`q lab trigger-eval`, `score-pair`): kiểm file ca thử (mỗi ngôn ngữ đủ 5 ca nên gọi, 3 ca không nên gọi), rồi chấm điểm. 💡 Kỹ thuật khó:
   - **Chia train / test 60 / 40 ổn định**: ca vào nhóm nào do băm SHA-256 của mã ca, không dùng số ngẫu nhiên, nên chia lại vẫn ra đúng như cũ.
   - **Ước chi phí trước khi chạy**: `plan` in số lần chạy `claude -p` và số token ước tính (25.000 mỗi lần); `run` bị từ chối nếu thiếu `--yes`.
   - Mỗi lần chạy trong **thư mục rỗng mới**; kết quả mỗi ca ghi ngay khi xong nên `--resume` chạy tiếp được.
   - **So hai bản theo từng ca**: `score-pair CU.jsonl MOI.jsonl` nêu ca từ đạt thành hỏng và ngược lại, rồi kiểm định chính xác trên các ca đổi (McNemar) để biết khác biệt có hơn ngẫu nhiên không.
4. 📥 **import** (`q lab import-source`): đọc zip hoặc thư mục tại chỗ, không giải nén, không chạy. 💡 Kỹ thuật khó:
   - **5 kiểm code** (bí mật, mạng và cài đặt, lệnh nguy hiểm, nhị phân và mã bị làm rối, chỉ dẫn nhắm vào agent) cộng **nhận dạng giấy phép**; kết quả **PASS** / **REVIEW** (người đọc rồi quyết) / **FAIL** (không dùng; thoát mã 0 / 3 / 1).
   - Báo cáo nêu tên file đã đọc mà không thấy gì và file không đọc; PASS nghĩa là không thấy mẫu đã biết, không phải "an toàn".
   - Đường dẫn trong zip có `..` hoặc ổ đĩa bị coi là không an toàn; mỗi file chỉ đọc 1 MiB đầu.
   - `copy` từ chối khi FAIL, khi REVIEW mà chưa có `--reviewed`, hoặc khi giấy phép là copyleft hay hạn chế (CC BY-NC, CC BY-ND, source-available: chỉ lấy ý, không chép); chép đúng từng byte và thêm một dòng ghi công có commit hoặc tag và địa chỉ nguồn.
5. 📦 **pack** (`q lab pack-plugin`): kiểm plugin (P1–P5), rồi dựng zip. 💡 Kỹ thuật khó:
   - **Zip tái lập**: file xếp theo thứ tự, dấu thời gian cố định (1980-01-01), quyền file cố định; cùng nội dung cho ra cùng zip, từng byte.
   - Ghi `SHA256SUMS.txt`; lệnh `verify` đọc lại zip và kiểm tên thành viên, phiên bản, MANIFEST và hash.
   - Cảnh báo khi plugin có thư mục `bin/` ở gốc: claude.ai và Cowork không cài được plugin như vậy.
6. 🔒 **Chạy thử trước, ghi sau**: `new`, `import copy` và `pack` chỉ ghi khi có `--apply`; `new` và `import copy` không bao giờ ghi đè, `pack` chỉ ghi đè khi có `--replace`.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⌨️ Gọi tay | skill `new` | Tạo thư mục skill từ mẫu | [SKILL.md](skills/new/SKILL.md) · [skill-anatomy.md](skills/new/references/skill-anatomy.md) |
| ⌨️ Gọi tay | skill `lint` | Soát chỉ đọc skill và plugin | [SKILL.md](skills/lint/SKILL.md) · [lint-rules.md](skills/lint/references/lint-rules.md) |
| ⌨️ Gọi tay | skill `eval` | Thử kích hoạt, chấm điểm, chỉnh mô tả | [SKILL.md](skills/eval/SKILL.md) · [trigger-format.md](skills/eval/references/trigger-format.md) |
| ⌨️ Gọi tay | skill `import` | Kiểm code và giấy phép nguồn ngoài, chép một skill | [SKILL.md](skills/import/SKILL.md) · [import-policy.md](skills/import/references/import-policy.md) |
| ⌨️ Gọi tay | skill `pack` | Đóng và kiểm zip của plugin | [SKILL.md](skills/pack/SKILL.md) · [pack-checks.md](skills/pack/references/pack-checks.md) |
| 📜 Lệnh | `q lab new-skill`, `skill-lint`, `trigger-eval`, `score-pair`, `import-source`, `pack-plugin` | Mỗi skill một lệnh, `eval` có hai; thêm `--json` cho máy đọc | `q lab <lệnh> --help` |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-lab@qkit`
3. Mở `/plugin`: nếu gói đang tắt thì bật (`claude plugin enable q-lab@qkit`), rồi mở phiên mới.

### ✅ Kiểm đã chạy

- [x] Trong `rust/`: `cargo test --locked -p qopt` → 103 test đạt (chung cho `q-lab`, `q-motion`, `q-research`, `q-video`; Linux, 31/12/2026).
- [x] `claude plugin validate plugins/q-lab --strict` thoát với mã 0 (22/12/2026).
- [ ] Chưa thử `eval run` với Claude thật (tốn token, cần bạn đồng ý).

### Gỡ

`/plugin uninstall q-lab@qkit`. Gói không tạo dữ liệu trong dự án; file bạn ghi bằng `--apply` hoặc `--out` là của bạn, gỡ gói không xóa chúng.

## 📏 Chi phí ngữ cảnh

| Lớp | Độ lớn | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 0 (cả 5 skill đặt `disable-model-invocation: true`) | `q lab skill-lint plugins/q-lab` in số ký tự mô tả mà model được gọi |
| Khi gõ lệnh (thân `SKILL.md`) | từ khoảng 2.800 đến 4.600 byte mỗi skill | `wc -c plugins/q-lab/skills/*/SKILL.md` |
| Hook | Không có hook | |

## 🔒 An toàn

- Mạng: không lệnh nào tự gọi mạng. Riêng `eval run` chạy lệnh `claude` của bạn (gửi câu hỏi cho model); lệnh này cần `--yes` và chỉ chạy sau khi bạn đã xem ước tính chi phí của `eval plan`.
- Nơi ghi: chỉ khi có `--apply` (hoặc `--out`); không bao giờ ghi đè thư mục đã có, chỉ ghi đè file khi bạn yêu cầu (`--force` cho báo cáo, `--replace` cho zip).
- Nguồn bên ngoài là dữ liệu: `import` không giải nén, không chạy, không làm theo bước cài trong nguồn; giá trị bí mật không bao giờ được in ra.
- Kiểm bằng mẫu chữ không chứng minh được một nguồn an toàn; kết quả PASS chỉ nói không thấy dấu hiệu.

## ⚠️ Giới hạn đã biết

- `lint` chỉ là ngưỡng sàn: không đánh giá lời văn hay độ đúng của các bước.
- `import` quét tối đa 1 MiB đầu của mỗi file, không mở file zip lồng nhau và file Office; các tài liệu nói về hook hoặc phòng thủ có thể gây REVIEW và cần người đọc.
- Giấy phép nhận dạng theo đoạn chữ đặc trưng (MIT, Apache-2.0, BSD, ISC, CC0, CC BY, GPL, MPL, BUSL...); văn bản lạ được báo "unknown" để người đọc.
- `score-pair` tính theo ca, không theo lượt: ca chạy nhiều lần vẫn là một ca. Dưới 6 ca đổi kết quả thì nó luôn trả lời chưa đủ ca để kết luận. Ca chỉ có trạng thái như "ok", hoặc có điểm khác 1 và 0, được nêu tên là chưa rõ và không tính. Nó chưa thử với file kết quả của `claude plugin eval`.
- `eval` chỉ đo skill có được gọi hay không. So chất lượng khi có và không có plugin: `claude plugin eval` của Claude Code (tốn lượt gọi model).
