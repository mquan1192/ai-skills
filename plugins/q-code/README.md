Tiếng Việt · [English](README.en.md)

# 🛠️ q-code: gỡ lỗi có bằng chứng, sửa nhỏ có kiểm, đo hiệu năng, Rust, Go, C++, chuyển ngôn ngữ

Phiên bản 4.0.0 · Apache License 2.0 · Một trong các gói độc lập của repo này; chạy riêng, không cần gói khác. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

> Đổi tên ở 3.0.0: `code` → `q-code`, `/code:<skill>` → `/q-code:<skill>`; bí danh tên cũ đã bỏ ở 3.1.0.

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Cho Claude chín quy trình làm code, phần lớn có script kiểm: tìm nguyên nhân lỗi, sửa nhỏ nhất, đo trước khi tối ưu, luật làm việc Rust / Go / C++, chuyển code sang ngôn ngữ khác, script cho việc lặp lại |
| Hợp khi | Test hỏng chưa rõ vì sao; sửa theo ticket; code chậm; dự án Rust / Go / C++; chuyển module sang ngôn ngữ khác. Có git hay không |
| Không hợp khi | Soát một thay đổi đã xong (`q-review` hoặc `/code-review`); đơn giản hóa code (`/simplify`); soát bảo mật (`/security-review`) |
| Tự chạy khi | `debug`, `change`, `rust` khi yêu cầu khớp mô tả; router `q-core` nhắc `/q-code:debug` khi lệnh test / build vừa lỗi và `/q-code:change` khi vừa sửa code mà chưa chạy test |
| Ghi vào đâu | Chỉ code bạn nhờ sửa; file script (`script`), kết quả đo (`bench.py --out`), báo cáo so sánh (`golden_diff.py --report`) đều là file mới |
| Cần gì | Claude Code, Python 3.8 trở lên (chỉ thư viện chuẩn); `cargo` cho `rust`, `go` cho `go` (dùng bản đã cài, không tải gì) |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 🐞 `debug` | `/q-code:debug test_total sai khi giỏ hàng trống` | Nguyên nhân có bằng chứng, test hỏng rồi qua, log tạm đã xóa |
| ✏️ `change` | `/q-code:change thêm mã giảm giá` | Sửa nhỏ nhất, kiểm dự án đạt, báo cáo điều kiện xong |
| ⏱️ `perf` (mới) | `/q-code:perf import CSV 10.000 dòng mất 4 giây` | Số trước / sau (trung vị), điểm nóng theo profiler |
| 🦀 `rust` (mới) | `/q-code:rust thêm lệnh export` | `cargo fmt / check / clippy / test` theo thứ tự, offline |
| 🐹 `go` (mới, gõ tay) | `/q-code:go sửa lỗi timeout` | `gofmt -l`, `go vet`, `go test` theo thứ tự, không tải module |
| 🧷 `cpp` (mới, gõ tay) | `/q-code:cpp sửa cảnh báo ở parser.cpp` | Luật C++ theo chủ đề (vòng đời, đồng thời, hiệu năng); chưa có lệnh kiểm |
| 🔁 `port` (mới, gõ tay) | `/q-code:port tools/parser.py rust` | Từng module: test hành vi ở ngôn ngữ gốc, so cùng đầu vào hai bên |
| 🧪 `rattle` (beta, gõ tay) | `/q-code:rattle chứng minh hàm push của stack.rt` | Viết và chứng minh chương trình Rattle; nói rõ phần nào trình kiểm đã chấp nhận |
| 📜 `script` (gõ tay) | `/q-code:script đếm đơn hàng theo trạng thái` | Script đúng hợp đồng 7 điểm, kiểm bằng máy |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-code:debug …` | Dựng lệnh tái hiện, lập giả thuyết, viết test hỏng rồi sửa, quét log tạm | Còn sót log: `log_tags: FAIL; 1 tagged line(s) in 1 file(s); labels H2; …` |
| `/q-code:change …` | Danh sách điều kiện xong, sửa nhỏ nhất, chạy kiểm, quét `shortcut:` | `shortcuts: 1 found in 1 file(s); 0 without a reason; …` |
| `/q-code:perf …` | Đo mốc bằng `bench.py run --apply`, đổi từng thứ một, đo lại, `bench.py compare` | Trung vị, min, max (ms); chậm hơn mốc quá 10 % thì mã thoát 1 |
| `/q-code:port …` | Kiểm kê module, ghi đầu ra mẫu ở ngôn ngữ gốc, chuyển từng module, `golden_diff.py --apply` | Mỗi đầu vào khớp hay khác (mã thoát, stdout); khác thì có bản diff |

Mọi script mặc định chỉ chạy thử (in lệnh sẽ chạy); `--apply` mới chạy thật.

## 🔬 Bên trong hoạt động thế nào

Hai hình sinh từ spec `.json` cùng tên trong `docs/img/` bằng `q-design`.

![Vòng gỡ lỗi của debug: lệnh tái hiện, 3–5 giả thuyết, log tạm gắn nhãn, test hỏng, sửa nhỏ nhất, xóa log, log_tags.py thoát 0](docs/img/c1-debug-loop.vi.svg)

![Thay đổi nhỏ có kiểm của change: điều kiện xong, cách so sánh, sửa nhỏ nhất, chạy kiểm, quét shortcut:](docs/img/c2-small-change.vi.svg)

**Công nghệ:** Python 3.8 thư viện chuẩn; gọi `git`, `cargo`, `go`, profiler đã có trên máy qua `subprocess` không qua shell; kết quả JSON.

**Kỹ thuật chính** (mỗi ý kèm file nguồn):

1. 🏷️ **Log tạm có nhãn giả thuyết.** Mỗi dòng log gỡ lỗi mang `[DBG-H2]` theo giả thuyết; xong việc `log_tags.py` quét cả cây, còn sót thì mã thoát 1 (`skills/debug/scripts/log_tags.py`).
2. ✂️ **Làm tắt phải có lý do.** Chỗ cố ý làm tắt ghi `shortcut: <việc bỏ qua, lý do>`; `shortcuts.py` liệt kê hết, chú thích thiếu lý do thì thoát 1 (`skills/change/scripts/shortcuts.py`).
3. ⏱️ **Đo bằng trung vị.** `bench.py run` chạy lệnh không qua shell, W lần khởi động rồi N lần đo, in trung vị / min / max; `compare` so hai kết quả theo trung vị, ngưỡng 10 %; kết quả mở bằng chế độ `x` nên không ghi đè (`skills/perf/scripts/bench.py`).
4. 📴 **Kiểm Rust / Go không mạng.** `rust_check.py` thêm `--offline` cho mọi lệnh cargo, `clippy -D warnings`; `go_check.py` đặt `GOPROXY=off`, `GOFLAGS=-mod=readonly`, `GOTOOLCHAIN=local` để không tải gì và không sửa `go.mod`. Cả hai dừng ở bước hỏng đầu tiên (`skills/rust/scripts/rust_check.py`, `skills/go/scripts/go_check.py`).
5. 🔁 **So "vàng" khi chuyển ngôn ngữ.** `golden_diff.py` chạy hai lệnh (bản gốc, bản mới) trên cùng thư mục đầu vào, truyền file qua tham số hoặc stdin, so mã thoát và stdout; `--trim` bỏ khoảng trắng cuối dòng (`skills/port/scripts/golden_diff.py`).
6. 🧱 **Hợp đồng script 7 điểm.** `script_skeleton.py new` ghi khung đúng hợp đồng (đầu ra có trần 30.000 ký tự, `--json`, mã thoát khác 0 khi hỏng, gợi ý `Fix:`, `--apply` khi ghi file…); `check` in `FAIL C<n>` cho điểm thiếu (`skills/script/scripts/script_skeleton.py`).
7. 🧬 **Red proof bằng đột biến.** Mỗi script có bản cố ý hỏng phải làm test đỏ: 4 script mới có 26 đột biến, cả 26 bị bắt (`tests/red_proof_part13.py`); 3 script cũ: `tests/red_proof_code_scripts.py`.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `debug`, `change`, `rust` | Gỡ lỗi bằng bằng chứng; sửa nhỏ có kiểm; luật Rust | [debug](skills/debug/SKILL.md) · [change](skills/change/SKILL.md) · [rust](skills/rust/SKILL.md) |
| ⌨️ Gọi tay | skill `perf`, `go`, `cpp`, `port`, `rattle`, `script` | Đo rồi mới tối ưu; luật Go; luật C++; chuyển ngôn ngữ; Rattle (beta); script cho việc lặp lại | [perf](skills/perf/SKILL.md) · [go](skills/go/SKILL.md) · [cpp](skills/cpp/SKILL.md) · [port](skills/port/SKILL.md) · [rattle](skills/rattle/SKILL.md) · [script](skills/script/SKILL.md) |
| 🪝 Hook | `hooks/auto.py` | Không chạy gì lúc mở phiên; dòng nhắc do router `q-core` | [README q-core](../q-core/README.md) |
| 📜 Script | `log_tags.py`, `shortcuts.py`, `script_skeleton.py`, `check_report.py`, `bench.py`, `rust_check.py`, `go_check.py`, `golden_diff.py` | Kiểm của từng skill; chỉ thư viện chuẩn | [docs/details.md](docs/details.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-code@qkit`
3. Mở phiên mới. Gói chưa có bộ cài kiểu thư mục: dùng bằng plugin.

### ✅ Kiểm đã chạy

Từ gốc repo, ngày 14/12/2026:

- `python -I -B plugins/q-code/tests/test_part13_skills.py` → 39 test OK (bench 10, rust 6, go 6, golden 10, file skill 7).
- `python -I -B plugins/q-code/tests/red_proof_part13.py` → `red proof part13: OK (26 mutants)`.
- Chạy thật một lần: `go_check.py --apply` (Go 1.27.5) PASS fmt / vet / test; `rust_check.py --apply` (cargo 1.100.1) PASS fmt / check / clippy / test.
- [ ] Việc bạn tự kiểm: mở phiên mới, gõ `/q-code:`; danh sách có 8 skill.

### Gỡ

`/plugin uninstall q-code@qkit` · Gói không ghi gì vào dự án ngoài phần bạn nhờ sửa và file kết quả bạn yêu cầu.

## ⚙️ Cấu hình

Gói không có cấu hình riêng. Bật, tắt dòng nhắc bằng `qkit.auto.json` hoặc nói "trạng thái tự động" ([README q-core](../q-core/README.md)).

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `debug` | bật | Nhắc `/q-code:debug` khi lệnh test / build vừa lỗi |
| `code-check` | bật | Nhắc chạy test và checklist `/q-code:change` sau khi sửa code |

## 📏 Chi phí ngữ cảnh

Đo bằng `python -I -B tools/budget_check.py --plugin plugins/q-code` (trong repo, 22/12/2026).

| Lớp | Số đo |
|---|---|
| Luôn nạp (mô tả skill) | 726 ký tự (`rust` 271, `debug` 247, `change` 208); 6 skill gõ tay (1.638 ký tự) không tính; trần 1.800 mỗi gói, 5.200 cả bộ |
| Khi gọi (thân `SKILL.md`) | `rattle` 8.305 · `cpp` 6.677 · `rust` 5.808 · `debug` 5.582 · `port` 5.370 · `go` 5.058 · `change` 4.861 · `perf` 3.851 · `script` 3.798 byte |
| Hook | Gói không chạy gì lúc mở phiên; dòng nhắc ≤ 200 ký tự do router in |

## 🔒 An toàn

- Mạng: script và hook không gọi mạng; `rust`, `go` chặn tải crate / module; thêm crate, module, `unsafe` cần bạn đồng ý.
- `--apply` chạy code của dự án (test, build script): chỉ dùng với code tin cậy.
- Nơi ghi: code bạn nhờ sửa; file kết quả luôn là file mới, không ghi đè. `MANIFEST.json` ghi SHA-256 từng file.

## ⚠️ Giới hạn đã biết

- `script_skeleton.py check` chỉ đọc script Python.
- `perf` mới kiểm định dạng ca kích hoạt, chưa thử mù bằng Claude thật. Test của 4 skill mới chạy khoảng 160 giây trên Windows.
- Gói chưa có bộ cài kiểu thư mục.
- `cpp-qt.md`, `cpp-embedded.md`, `cpp-gpu.md` là beta: chỉ có chữ, chưa kiểm bằng công cụ.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: tên 2.x (`/code:*`) không còn gọi được từ 3.1.0. Từ 2.3.0 skill `tool` đổi tên thành `script`. Các bước: `UPGRADING.md` ở gốc repo và [CHANGELOG.md](CHANGELOG.md).

Kiểm thử, từ gốc repo: `python -I -B -m unittest discover -s plugins/q-code/tests`; red proof: `tests/red_proof_code_scripts.py`, `tests/red_proof_part13.py`. Ca nên gọi skill nằm trong `evals/`.

Giấy phép Apache-2.0 (file `LICENSE` ở gốc repo). Phần chép và phỏng theo nguồn ngoài: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
