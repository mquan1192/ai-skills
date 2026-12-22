Tiếng Việt · [English](README.en.md)

# q-lab: xưởng làm skill, để tạo, soát, thử, nhận nguồn ngoài và đóng gói một skill hoặc plugin

Phiên bản 4.0.0 · Apache License 2.0 · Một trong các gói độc lập của bộ Q Kit. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| 🎯 Làm gì | Giúp người làm skill đi hết một vòng: dựng thư mục skill từ mẫu, soát lỗi, thử xem Claude có gọi đúng skill không, kiểm code và giấy phép của nguồn bên ngoài trước khi dùng, rồi đóng plugin thành một file zip kiểm lại được |
| 👍 Hợp khi | Bạn viết hoặc sửa skill và plugin của nhóm; bạn muốn dùng một skill tải từ GitHub mà phải biết nó có an toàn và có được chép không |
| 🚫 Không hợp khi | Bạn chỉ dùng skill (không làm skill): gói này không cần. Muốn đánh giá chất lượng nội dung của skill thì cần người đọc; gói chỉ kiểm phần máy kiểm được |
| ⌨️ Tự chạy khi | Không tự chạy. Cả 5 skill chỉ chạy khi bạn gõ lệnh, nên không tốn ngữ cảnh khi bạn không dùng |
| 💾 Ghi vào đâu | `new` ghi thư mục skill khi có `--apply`; `import copy` ghi thư mục đích và một file `NOTICES-<mã>.md` khi có `--apply`; `pack` ghi zip và `SHA256SUMS.txt` khi có `--apply`; `lint`, `eval validate`, `eval plan`, `import scan` không ghi gì (trừ file báo cáo bạn chỉ định bằng `--out`) |
| 🔧 Cần gì | Claude Code, Python 3.8 trở lên; `eval run` cần lệnh `claude` đã đăng nhập |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-lab:new invoice-check` | Chạy thử việc dựng thư mục skill từ mẫu, chưa ghi | `new_skill: DRY RUN (nothing written), 1 file(s)` rồi danh sách file |
| `/q-lab:lint plugins/q-lab` | Soát chỉ đọc skill và plugin | `skill_lint: OK (0 error(s), 0 warning(s) in 5 skill(s); descriptions the model may call: 0 characters)` |
| `/q-lab:eval plan plugins/q-lab --lang en --skill lint` | Liệt kê lệnh `claude -p` và ước tính chi phí, chưa chạy | `plan: 8 case(s) x 3 run(s) = 24 claude run(s); about 600,000 input tokens at 25000 per run (estimate; measure one run first)` |
| `/q-lab:import scan nguon.zip` | Quét 5 loại rủi ro và giấy phép của nguồn ngoài, không giải nén, không chạy | `import_source: REVIEW (nguon: 18 file(s); HIGH 0, MEDIUM 1, LOW 0; licence: Apache-2.0 = permissive)` |
| `/q-lab:pack build plugins/q-lab` | Kiểm 5 điều kiện rồi nói sẽ ghi zip nào, chưa ghi | `pack_plugin: DRY RUN (nothing written) dist/q-lab-v4.0.0.zip (… file(s), … bytes, SHA-256 …, new)` |

## 🔬 Bên trong chạy thế nào

Công nghệ: Python 3.8+ chỉ dùng thư viện chuẩn, không cài thêm gói, không gọi mạng. Vòng làm skill: `new` → `lint` → `eval` → `import` → `pack`; mỗi skill một script.

1. 🧱 **new** (`skills/new/scripts/new_skill.py`): kiểm tên (chữ thường, số, gạch nối), dựng danh sách file, từ chối nếu thư mục hoặc file đã có, chỉ ghi khi có `--apply`. 💡 Khung ca thử cố ý chứa câu hỏi giữ chỗ để `eval validate` không cho qua đến khi bạn viết câu thật.
2. 🩺 **lint** (`skills/lint/scripts/skill_lint.py`): đọc SKILL.md (frontmatter, mô tả, cỡ), từng file con (file được nhắc tên có thật không, bí mật, kết thúc dòng, cú pháp script) và plugin.json. 💡 Kỹ thuật khó: **33 luật có mã `QL01`–`QL33`**; lỗi nặng in trước, mỗi lỗi kèm mã và cách sửa (bảng luật: `skills/lint/references/lint-rules.md`).
3. 🧪 **eval** (`skills/eval/scripts/trigger_eval.py`): kiểm file ca thử (mỗi ngôn ngữ đủ 5 ca nên gọi, 3 ca không nên gọi), rồi chấm điểm. 💡 Kỹ thuật khó:
   - **Chia train / test 60 / 40 ổn định**: ca vào nhóm nào do băm SHA-256 của mã ca, không dùng số ngẫu nhiên, nên chia lại vẫn ra đúng như cũ.
   - **Ước chi phí trước khi chạy**: `plan` in số lần chạy `claude -p` và số token ước tính (25.000 mỗi lần); `run` bị từ chối nếu thiếu `--yes`.
   - Mỗi lần chạy trong **thư mục rỗng mới**; kết quả mỗi ca ghi ngay khi xong nên `--resume` chạy tiếp được.
4. 📥 **import** (`skills/import/scripts/import_source.py`): đọc zip hoặc thư mục tại chỗ, không giải nén, không chạy. 💡 Kỹ thuật khó:
   - **5 kiểm code** (bí mật, mạng và cài đặt, lệnh nguy hiểm, nhị phân và mã bị làm rối, chỉ dẫn nhắm vào agent) cộng **nhận dạng giấy phép**; kết quả **PASS** / **REVIEW** (người đọc rồi quyết) / **FAIL** (không dùng; thoát mã 0 / 3 / 1).
   - Đường dẫn trong zip có `..` hoặc ổ đĩa bị coi là không an toàn; mỗi file chỉ đọc 1 MiB đầu.
   - `copy` từ chối khi FAIL, khi REVIEW mà chưa có `--reviewed`, hoặc khi giấy phép là copyleft; chép đúng từng byte và thêm một dòng ghi công.
5. 📦 **pack** (`skills/pack/scripts/pack_plugin.py`): kiểm plugin (P1–P5), rồi dựng zip. 💡 Kỹ thuật khó:
   - **Zip tái lập**: file xếp theo thứ tự, dấu thời gian cố định (1980-01-01), quyền file cố định; cùng nội dung cho ra cùng zip, từng byte.
   - Ghi `SHA256SUMS.txt`; lệnh `verify` đọc lại zip và kiểm tên thành viên, phiên bản, MANIFEST và hash.
6. 🔒 **Chạy thử trước, ghi sau**: `new`, `import copy` và `pack` chỉ ghi khi có `--apply`; không bao giờ ghi đè.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⌨️ Gọi tay | skill `new` | Tạo thư mục skill từ mẫu | [SKILL.md](skills/new/SKILL.md) · [skill-anatomy.md](skills/new/references/skill-anatomy.md) |
| ⌨️ Gọi tay | skill `lint` | Soát chỉ đọc skill và plugin | [SKILL.md](skills/lint/SKILL.md) · [lint-rules.md](skills/lint/references/lint-rules.md) |
| ⌨️ Gọi tay | skill `eval` | Thử kích hoạt, chấm điểm, chỉnh mô tả | [SKILL.md](skills/eval/SKILL.md) · [trigger-format.md](skills/eval/references/trigger-format.md) |
| ⌨️ Gọi tay | skill `import` | Kiểm code và giấy phép nguồn ngoài, chép một skill | [SKILL.md](skills/import/SKILL.md) · [import-policy.md](skills/import/references/import-policy.md) |
| ⌨️ Gọi tay | skill `pack` | Đóng và kiểm zip của plugin | [SKILL.md](skills/pack/SKILL.md) · [pack-checks.md](skills/pack/references/pack-checks.md) |
| 📜 Script | `skills/*/scripts/*.py` | Mỗi skill một script, chỉ dùng thư viện chuẩn của Python | [tests/test_lab.py](tests/test_lab.py) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-lab@qkit`
3. Mở phiên mới.

### ✅ Kiểm đã chạy

- [x] `python -I -B plugins/q-lab/tests/test_lab.py` chạy toàn bộ test của gói.
- [x] `python -I -B plugins/q-lab/tests/red_proof_lab.py`: mỗi lần bẻ hỏng một kiểm trong script, test phải đỏ.
- [x] `python -I -B plugins/q-lab/skills/lint/scripts/skill_lint.py plugins/q-lab --strict` thoát với mã 0: gói tự soát được chính nó.
- [ ] Chưa thử `eval run` với Claude thật (tốn token, cần bạn đồng ý).

### Gỡ

`/plugin uninstall q-lab@qkit`. Gói không tạo dữ liệu trong dự án; file bạn ghi bằng `--apply` hoặc `--out` là của bạn, gỡ gói không xóa chúng.

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 0 (cả 5 skill đặt `disable-model-invocation: true`) | `python -I -B plugins/q-lab/skills/lint/scripts/skill_lint.py plugins/q-lab` in số ký tự mô tả mà model được gọi |
| Khi gõ lệnh (thân `SKILL.md`) | từ khoảng 2.300 đến 3.300 ký tự mỗi skill | `wc -c plugins/q-lab/skills/*/SKILL.md` |
| Hook | Không có hook | |

## 🔒 An toàn

- Mạng: không script nào gọi mạng. Riêng `eval run` chạy lệnh `claude` của bạn (gửi câu hỏi cho model); lệnh này cần `--yes` và chỉ chạy sau khi bạn đã xem ước tính chi phí của `eval plan`.
- Nơi ghi: chỉ khi có `--apply` (hoặc `--out`); không bao giờ ghi đè thư mục hoặc file đã có.
- Nguồn bên ngoài là dữ liệu: `import` không giải nén, không chạy, không làm theo bước cài trong nguồn; giá trị bí mật không bao giờ được in ra.
- Kiểm bằng mẫu chữ không chứng minh được một nguồn an toàn; kết quả PASS chỉ nói không thấy dấu hiệu.

## ⚠️ Giới hạn đã biết

- `lint` chỉ là ngưỡng sàn: không đánh giá lời văn hay độ đúng của các bước.
- `import` quét tối đa 1 MiB đầu của mỗi file, không mở file zip lồng nhau và file Office; các tài liệu nói về hook hoặc phòng thủ có thể gây REVIEW và cần người đọc.
- Giấy phép nhận dạng theo đoạn chữ đặc trưng (MIT, Apache-2.0, BSD, ISC, CC0, CC BY, GPL, MPL...); văn bản lạ được báo "unknown" để người đọc.
