Tiếng Việt · [English](README.en.md)

# 🛠️ code: gỡ lỗi có bằng chứng, thay đổi nhỏ có kiểm, script cho việc lặp lại

Phiên bản 2.3.1 · Apache License 2.0 · Một trong các gói độc lập của repo này; chạy riêng, không cần gói khác. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Cho Claude ba quy trình làm code: tìm nguyên nhân lỗi bằng chứng cứ, sửa nhỏ nhất rồi chạy kiểm, biến việc lặp lại thành script |
| Hợp khi | Test hỏng chưa rõ vì sao; sửa theo ticket; việc tay đã làm từ 3 lần. Mọi ngôn ngữ, có git hay không |
| Không hợp khi | Soát một thay đổi đã xong (gói `review` hoặc lệnh có sẵn `/code-review`); đơn giản hóa code (`/simplify`); soát bảo mật (`/security-review`) |
| Tự chạy khi | `debug`, `change` khi yêu cầu khớp mô tả; hook `auto.py` nhắc `/code:debug` khi lệnh test / build vừa lỗi và `/code:change` khi vừa sửa code mà chưa chạy test |
| Ghi vào đâu | Chỉ code bạn nhờ sửa và file script (`script`, khi có `--apply`); hook ghi trạng thái ở `~/.claude/ai-skills/state` |
| Cần gì | Claude Code, Python 3.8 trở lên (lệnh đầu tiên chạy được trong `python`, `python3`, `py -3`) |

## ⌨️ Bạn gõ gì, nhận được gì

Câu lệnh là ví dụ; thay phần mô tả bằng việc của bạn.

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/code:debug test_total báo sai tổng khi giỏ hàng trống` | Dựng lệnh tái hiện, lập bảng giả thuyết, viết test hỏng rồi sửa, xóa log tạm | Báo cáo kèm dòng quét log tạm, ví dụ khi còn sót: `log_tags: FAIL; 1 tagged line(s) in 1 file(s); labels H2; …` |
| `/code:change thêm mã giảm giá vào trang thanh toán` | Lập danh sách điều kiện xong, sửa nhỏ nhất, chạy kiểm của dự án, quét `shortcut:` | Bảng báo cáo và dòng `shortcuts: 1 found in 1 file(s); 0 without a reason; …` |
| `/code:script đếm số đơn hàng theo trạng thái` | Chỉ dựng script khi đủ điều kiện; dựng khung, viết phần việc thật, kiểm theo hợp đồng | Dòng `script_skeleton check: …`, mỗi điểm hỏng một dòng `FAIL C1 …` kèm `Fix:` |

`script` chỉ chạy khi bạn gõ lệnh.

## 🔬 Bên trong chạy thế nào

Hai hình sinh từ spec `docs/img/c1-debug-loop.vi.json` và `docs/img/c2-small-change.vi.json` bằng gói `design`.

```mermaid
---
title: "Vòng gỡ lỗi của code:debug"
---
flowchart TD
    repro(["Lệnh tái hiện lỗi<br/>• lệnh, kết quả mong đợi, kết quả thật"])
    hyp["Lập 3–5 giả thuyết<br/>• điều sẽ thấy nếu đúng<br/>• phép thử nhanh nhất để bác bỏ"]
    probe["Thử từng giả thuyết<br/>• log tạm gắn nhãn [DBG-H2]"]
    held{"Có giả thuyết đứng?"}
    red["Viết test hỏng"]
    fix["Sửa nhỏ nhất<br/>• test hỏng nay qua<br/>• kiểm của dự án vẫn qua"]
    clean["Xóa log tạm<br/>• log_tags.py quét [DBG-…]"]
    zero{"log_tags.py thoát 0?"}
    report(["Báo cáo"])
    repro --> hyp
    hyp --> probe
    probe --> held
    held -->|"có"| red
    held -.->|"không"| hyp
    red --> fix
    fix --> clean
    clean --> zero
    zero -->|"có"| report
    zero -.->|"không"| clean
```

```mermaid
---
title: "Thay đổi nhỏ có kiểm của code:change"
---
flowchart TD
    req(["Yêu cầu, ticket"])
    done["Danh sách điều kiện xong<br/>• mỗi mục kiểm được<br/>• chưa rõ thì hỏi một lần"]
    keep["Giữ cách so sánh<br/>• git, hoặc bản sao thư mục"]
    edit["Sửa nhỏ nhất<br/>• theo phong cách của dự án<br/>• phần làm tắt ghi shortcut:"]
    checks["Chạy kiểm của dự án<br/>• test, build, lint"]
    scan["Quét shortcut:<br/>• shortcuts.py"]
    ok{"Kiểm và quét đạt?"}
    report(["Báo cáo<br/>• điều kiện xong kèm bằng chứng"])
    req --> done
    done --> keep
    keep --> edit
    edit --> checks
    checks --> scan
    scan --> ok
    ok -->|"có"| report
    ok -.->|"không"| edit
```

1. `debug` chưa lập giả thuyết khi chưa có lệnh tái hiện lỗi; sau đó lập 3 đến 5 giả thuyết, mỗi giả thuyết có điều sẽ thấy nếu đúng và phép thử nhanh nhất để bác bỏ.
2. Log tạm mang nhãn `[DBG-<nhãn>]` theo giả thuyết (giả thuyết 2 là `H2`). Có nguyên nhân thì viết test hỏng trước, sửa một chỗ, rồi chạy `skills/debug/scripts/log_tags.py`: "xong" cần mã thoát 0.
3. `change` nêu lại yêu cầu thành danh sách kiểm được, giữ cách so sánh (git hoặc bản sao thư mục), sửa nhỏ nhất và ghi `shortcut: <việc bỏ qua và lý do>` cho phần cố ý làm tắt.
4. `change` chạy kiểm của chính dự án, rồi `skills/change/scripts/shortcuts.py` liệt kê mọi `shortcut:`; mã thoát 1 khi một chú thích thiếu lý do.
5. `script` chỉ dựng script khi việc đã làm từ 3 lần, đã thấy một lỗi trong việc đó, hoặc máy kiểm được kết quả. `skills/script/scripts/script_skeleton.py new` ghi khung đúng hợp đồng 7 điểm; `check` đọc một script Python và in `FAIL` cho điểm thiếu.
6. Cả ba skill dừng và hỏi khi thiếu dữ liệu hoặc quyền, khi thay đổi vượt yêu cầu, hoặc khi một kiểm hỏng vì lý do ngoài thay đổi này. Quy tắc từng skill và hợp đồng script: [docs/details.md](docs/details.md).

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `debug` | Gỡ lỗi chưa rõ nguyên nhân bằng bằng chứng: giả thuyết và test hỏng | [SKILL.md](skills/debug/SKILL.md) |
| ⚡ Tự chạy | skill `change` | Thay đổi nhỏ nhất theo yêu cầu, chạy kiểm rồi mới báo xong, có báo cáo | [SKILL.md](skills/change/SKILL.md) |
| ⌨️ Gọi tay | skill `script` | Dựng script cho việc lặp lại, theo hợp đồng script 7 điểm | [SKILL.md](skills/script/SKILL.md) |
| 🪝 Hook | `hooks/auto.py` | Tối đa 1 dòng mỗi lượt, chỉ khi khớp; dùng chung cả bộ | [Tự động nhắc skill](../../docs/guide/auto.md) (trên GitHub) |
| 📜 Script | `log_tags.py`, `shortcuts.py`, `script_skeleton.py` | Tìm log gỡ lỗi còn sót; liệt kê chỗ làm tắt có đánh dấu `shortcut:`; khung và kiểm script | [docs/details.md](docs/details.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.3.1.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install code@ai-skills`
3. Mở phiên mới. Gói chưa có bộ cài kiểu thư mục: dùng bằng plugin.

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt). Mỗi gói chỉ cài một cách; cài hai cách sẽ có hai bản trùng nhau.

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/code:`; danh sách có `code:debug`, `code:change` và `code:script`.
- [ ] Từ gốc dự án: `python -I -B <thư mục gói>/lib/aiskills/doctor.py`; dòng cuối là `doctor: OK` (hoặc `doctor: WARN (n)` kèm lệnh sửa).

### Gỡ

`/plugin uninstall code@ai-skills` · Gói không ghi gì vào dự án ngoài phần bạn nhờ sửa, nên không còn gì cần gỡ thêm.

## ⚙️ Cấu hình

Gói không có cấu hình riêng. Hook `auto.py` bật, tắt từng mục bằng `ai-skills.auto.json`, hoặc nói "trạng thái tự động" trong phiên; cả 9 mục: [Tự động nhắc skill](../../docs/guide/auto.md) (trên GitHub).

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `debug` | bật | Nhắc `/code:debug` khi lệnh test / build vừa lỗi |
| `code-check` | bật | Nhắc chạy test và checklist `/code:change` sau khi sửa code |

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 417 (`debug` 200, `change` 217); `script` 185 chỉ gọi tay nên không tính; trần 1.800 mỗi gói | `python -I -B tools/budget_check.py --plugin plugins/code` (trong repo) |
| Khi gọi (thân `SKILL.md`) | `debug` 3.729 byte · `change` 3.811 · `script` 3.798 | như trên |
| Hook (mỗi lần in) | ≤ 200, tối đa 1 dòng mỗi lượt, chỉ khi khớp | như trên |

## 🔒 An toàn

- Mạng: ba script và hook không gọi mạng, chỉ dùng thư viện chuẩn Python.
- Nơi ghi: code bạn nhờ sửa; file script chỉ khi có `--apply`; trạng thái hook ở `~/.claude/ai-skills/state`.
- `script` không thêm lời gọi mạng, telemetry hay thư viện ngoài khi bạn chưa đồng ý.
- `MANIFEST.json` ghi SHA-256 từng file của gói.

## ⚠️ Giới hạn đã biết

- `script_skeleton.py check` chỉ đọc script Python; script ngôn ngữ khác phải tự kiểm 7 điểm của hợp đồng.
- Gói chưa có bộ cài kiểu thư mục.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: từ 2.3.0 skill `tool` đổi tên thành `script` (`/code:script`); tên cũ thôi chạy ngay. Các bước: `UPGRADING.md` ở gốc repo và [CHANGELOG.md](CHANGELOG.md).

Kiểm thử, từ gốc repo: `python -I -B -m unittest discover -s plugins/code/tests` (ba script và cấu trúc ba `SKILL.md`); `python -I -B plugins/code/tests/red_proof_code_scripts.py` chứng minh các kiểm hỏng khi đầu vào sai. Ca nên gọi skill và ca thuộc lệnh có sẵn nằm trong `evals/`.

Giấy phép Apache-2.0 (file `LICENSE` ở gốc repo).

</details>
