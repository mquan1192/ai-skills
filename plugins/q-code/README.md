Tiếng Việt · [English](README.en.md)

# 🛠️ q-code: gỡ lỗi có bằng chứng, sửa nhỏ có kiểm, viết và chấm test, đo hiệu năng, Rust, Go, C++, chuyển ngôn ngữ

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

> Trước 3.0.0 gói tên `code`; lệnh `/code:<skill>` đã bỏ.

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Cho Claude cách làm việc với code, phần lớn có lệnh kiểm: tìm nguyên nhân lỗi, sửa nhỏ nhất, viết và chấm test, đo trước khi tối ưu, luật Rust / Go / C++, chuyển code sang ngôn ngữ khác, script cho việc lặp lại |
| Hợp khi | Test hỏng chưa rõ vì sao; sửa theo ticket; code chậm; dự án Rust / Go / C++; chuyển module sang ngôn ngữ khác. Có git hay không |
| Không hợp khi | Soát một thay đổi đã xong (`q-review` hoặc `/code-review`); đơn giản hóa code (`/simplify`); soát bảo mật (`/security-review`) |
| Tự chạy khi | `debug`, `change`, `rust` khi yêu cầu khớp mô tả; router `q-core` nhắc `/q-code:debug` khi lệnh test / build vừa lỗi và `/q-code:change` khi vừa sửa code mà chưa chạy test |
| Ghi vào đâu | Chỉ code bạn nhờ sửa; file script (`script`), kết quả đo (`q code bench … --out`), báo cáo so sánh (`q code golden-diff --report`) đều là file mới |
| Cần gì | Claude Code; lệnh `q` của Q Kit cho phần kiểm bằng máy (thiếu `q`, skill chỉ cách làm tay và báo rõ phần nào chưa kiểm); `cargo`, `go`, trình biên dịch C++ đã cài cho ngôn ngữ tương ứng, không tải gì (trừ `rattle`: cần bản chép repo Rattle, khoảng 1 GB) |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 🐞 `debug` | `/q-code:debug test_total sai khi giỏ hàng trống` | Nguyên nhân có bằng chứng, test hỏng rồi qua, log tạm đã xóa |
| ✏️ `change` | `/q-code:change thêm mã giảm giá` | Sửa nhỏ nhất, kiểm dự án đạt, báo cáo điều kiện xong |
| 🎯 `test` (beta, gõ tay, hoặc tự vào theo từ) | `Viết test cho src/price.py` | Test kèm chỗ code sai mà test chưa bắt; chấm bộ test; test case |
| ⏱️ `perf` (gõ tay) | `/q-code:perf import CSV 10.000 dòng mất 4 giây` | Số trước / sau (trung vị), điểm nóng theo profiler |
| 🦀 `rust` | `/q-code:rust thêm lệnh export` | `cargo fmt / check / clippy / test` theo thứ tự, offline; có luật cho con trỏ thô và FFI |
| 🐹 `go` (gõ tay, hoặc tự vào khi có file `.go`) | `/q-code:go sửa lỗi timeout` | `gofmt -l`, `go vet`, `go test` theo thứ tự, không tải module |
| 🧷 `cpp` (gõ tay, hoặc tự vào khi có file C++) | `/q-code:cpp sửa cảnh báo ở parser.cpp` | Luật C++ theo chủ đề (vòng đời, đồng thời, hiệu năng); biên dịch có cảnh báo, clang-tidy, sanitizer |
| 🔁 `port` (gõ tay) | `/q-code:port tools/parser.py rust` | Từng module: test hành vi ở ngôn ngữ gốc, so cùng đầu vào hai bên |
| 📜 `script` (gõ tay, hoặc khi sửa `.sh`, `.ps1`, `.bat`, `.cmd`) | `/q-code:script đếm đơn hàng theo trạng thái` | Script đúng hợp đồng 7 điểm; có trang riêng cho Bash và PowerShell |
| 🧪 `rattle` (beta, gõ tay) | `/q-code:rattle chứng minh hàm này` | Viết và chứng minh chương trình Rattle; nói rõ phần nào trình kiểm đã chấp nhận |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-code:debug …` | Dựng lệnh tái hiện, lập giả thuyết, viết test hỏng rồi sửa, quét log tạm | Còn sót log: `log_tags: FAIL; 1 tagged line(s) in 1 file(s); labels H2; …` |
| `/q-code:change …` | Danh sách điều kiện xong, chạy kiểm trước khi sửa, tìm mọi nơi dùng (có KB thì bằng `q kb brief`), sửa nhỏ nhất, chạy kiểm lại, quét `shortcut:` | `shortcuts: 1 found in 1 file(s); 0 without a reason; …` |
| `/q-code:perf …` | Đo mốc, đổi từng thứ một, đo bản cũ và bản mới xen kẽ bằng `q code bench pair --apply` | Trung vị, min, max (ms); chậm hơn mốc quá 10 % thì mã thoát 1 |
| `/q-code:port …` | Kiểm kê module, ghi đầu ra mẫu ở ngôn ngữ gốc, chuyển từng module, `q code golden-diff --apply` | Mỗi đầu vào khớp hay khác (mã thoát, stdout); khác thì có bản diff |

Lệnh có chạy hoặc ghi gì đó thì mặc định chỉ in ra việc sẽ làm; `--apply` mới làm thật.

## 🔬 Bên trong hoạt động thế nào

Hai hình sinh từ spec `.json` cùng tên trong `docs/img/` bằng `q-design`.

![Vòng gỡ lỗi của debug: lệnh tái hiện, 3–5 giả thuyết, log tạm gắn nhãn, test hỏng, sửa nhỏ nhất, xóa log, lệnh quét log thoát 0](docs/img/c1-debug-loop.vi.svg)

![Thay đổi nhỏ có kiểm của change: điều kiện xong, cách so sánh, sửa nhỏ nhất, chạy kiểm, quét shortcut:](docs/img/c2-small-change.vi.svg)

**Công nghệ:** `SKILL.md` và trang tham khảo là Markdown; lệnh `q code …` là chương trình Rust, gọi `cargo`, `go`, trình biên dịch đã có trên máy mà không qua shell; phần lớn lệnh có `--json`.

**Kỹ thuật chính** (mỗi ý kèm file nguồn):

1. 🏷️ **Log tạm có nhãn giả thuyết.** Mỗi dòng log gỡ lỗi mang `[DBG-H2]` theo giả thuyết; xong việc `q code log-tags` quét cả cây, còn sót thì mã thoát 1 (`skills/debug/SKILL.md`).
2. 🔎 **Bốn cách thu hẹp lỗi.** Trước chạy được nay hỏng (`git bisect`), lúc hỏng lúc không, nhiều phần nối nhau, máy này chạy máy kia hỏng (`skills/debug/references/narrowing.md`). Nguyên nhân ngoài code cần dòng `Evidence: <lệnh> → <kết quả>`.
3. ✂️ **Làm tắt phải có lý do.** Chỗ cố ý làm tắt ghi `shortcut: <việc bỏ qua, lý do>`; `q code shortcuts` liệt kê hết, chú thích thiếu lý do thì thoát 1 (`skills/change/SKILL.md`).
4. ⏱️ **Đo xen kẽ, lấy trung vị.** `q code bench pair` chạy bản cũ và bản mới xen nhau để lúc máy chậm ảnh hưởng cả hai; `compare` so hai kết quả theo trung vị, ngưỡng 10 %; file kết quả không bị ghi đè (`skills/perf/SKILL.md`).
5. 📴 **Kiểm Rust / Go không mạng.** `q code rust-check` thêm `--offline` cho cargo và chạy `clippy -D warnings`; `q code go-check` đặt `GOPROXY=off`, `GOTOOLCHAIN=local` để không tải gì. Cả hai dừng ở bước hỏng đầu tiên.
6. 📐 **Luật có mã theo ngôn ngữ.** `q code rules <ngôn ngữ> --group <NHÓM>` in luật kèm mức, phiên bản thấp nhất và cách kiểm; luật của dự án luôn thắng.
7. 🔁 **So "vàng" khi chuyển ngôn ngữ.** `q code golden-diff` chạy hai bản trên cùng thư mục đầu vào, so mã thoát và stdout (`skills/port/SKILL.md`).
8. 🧱 **Hợp đồng script 7 điểm.** `q code script-skeleton new` ghi khung đúng hợp đồng; `check` kiểm năm điểm bằng máy, phần còn lại đọc bằng mắt (`skills/script/SKILL.md`).
9. 🎯 **Chấm test bằng cách làm sai code.** `q code mutate` đổi mỗi lần một chỗ (`<` thành `<=`, bỏ một lời gọi) trong bản sao rồi liệt kê chỗ test không nhận ra (`skills/test/SKILL.md`).

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `debug`, `change`, `rust` | Gỡ lỗi bằng bằng chứng; sửa nhỏ có kiểm; luật và kiểm Rust | [debug](skills/debug/SKILL.md) · [change](skills/change/SKILL.md) · [rust](skills/rust/SKILL.md) |
| ⚡ Theo file, theo từ | skill `go`, `cpp`, `script`, `test` (beta) | Luật Go, C++; script: khi gặp file cùng loại; viết và chấm test: khi yêu cầu nói tới | [go](skills/go/SKILL.md) · [cpp](skills/cpp/SKILL.md) · [script](skills/script/SKILL.md) · [test](skills/test/SKILL.md) |
| ⌨️ Gọi tay | skill `perf`, `port`, `rattle` (beta) | Đo rồi mới tối ưu; chuyển ngôn ngữ; Rattle | [perf](skills/perf/SKILL.md) · [port](skills/port/SKILL.md) · [rattle](skills/rattle/SKILL.md) |
| 🪝 Hook | router `q-core` | Không chạy gì lúc mở phiên; dòng nhắc do router `q-core` | [README q-core](../q-core/README.md) |
| 📜 Lệnh | `q code log-tags`, `mutate`, `check-report`, `shortcuts`, `script-skeleton`, `bench`, `rules`, `lang-detect`, `lang-scan`, `rust-check`, `go-check`, `cpp-check`, `golden-diff` | Kiểm của từng skill | [docs/details.md](docs/details.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-code@qkit`
3. Mở phiên mới. Gói chưa có bộ cài kiểu thư mục: dùng bằng plugin.

### ✅ Kiểm đã chạy

Từ gốc repo, ngày 22/12/2026 (Linux):

- `cargo test --locked -p qcode` (trong `rust/`) → `129 passed; 0 failed`.
- 6 ca chấm đầu ra trong `evals/`: `claude plugin eval` nhận đủ, chưa có lượt chấm nào.
- [ ] Việc bạn tự kiểm: mở phiên mới, gõ `/q-code:`; danh sách hiện các skill ở bảng trên.

### Gỡ

`/plugin uninstall q-code@qkit` · Gói không ghi gì vào dự án ngoài phần bạn nhờ sửa và file kết quả bạn yêu cầu.

## ⚙️ Cấu hình

Gói không có cấu hình riêng. Bật, tắt dòng nhắc bằng `qkit.auto.json` hoặc nói "trạng thái tự động" ([README q-core](../q-core/README.md)).

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `debug` | bật | Nhắc `/q-code:debug` khi lệnh test / build vừa lỗi |
| `code-check` | bật | Nhắc chạy test và checklist `/q-code:change` sau khi sửa code |

## 📏 Chi phí ngữ cảnh

Đo bằng `qdev budget-check --plugin plugins/q-code` (trong repo, 22/12/2026).

| Lớp | Số đo |
|---|---|
| Luôn nạp (mô tả skill) | 707 ký tự (`rust` 264, `debug` 214, `change` 229); skill gọi bằng lệnh không tính; trần 1.800 mỗi gói, 5.200 cả bộ |
| Khi gọi (`SKILL.md`) | 5 đến 7 KB mỗi skill (đích 6.144 byte), riêng `rattle` 8.329 và `test` 13.340 byte; trang tham khảo tối đa 8.192 byte, chỉ đọc trang hợp việc |
| Hook | Gói không chạy gì lúc mở phiên; dòng nhắc ≤ 200 ký tự do router in |

## 🔒 An toàn

- Mạng: lệnh kiểm và hook không gọi mạng; `rust`, `go` chặn tải crate / module; thêm crate, module, `unsafe` cần bạn đồng ý.
- `--apply` chạy code của dự án (test, build script): chỉ dùng với code tin cậy. `q code mutate` chỉ sửa bản sao ở thư mục tạm.
- Nơi ghi: code bạn nhờ sửa; file kết quả luôn là file mới, không ghi đè. `MANIFEST.json` ghi SHA-256 từng file.

## ⚠️ Giới hạn đã biết

- `q code script-skeleton check` chỉ đọc script Python. Trang PowerShell viết theo tài liệu của Microsoft, ví dụ chưa chạy.
- Ca kích hoạt mới kiểm định dạng sau lần sửa chữ này, chưa chạy lại bằng Claude thật.
- Gói chưa có bộ cài kiểu thư mục.
- `cpp-qt.md`, `cpp-embedded.md`, `cpp-gpu.md` là beta: chỉ có chữ, chưa kiểm bằng công cụ.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: tên 2.x (`/code:*`) không còn gọi được từ 3.1.0. Từ 2.3.0 skill `tool` đổi tên thành `script`. Các bước: `UPGRADING.md` ở gốc repo và [CHANGELOG.md](CHANGELOG.md).

Kiểm thử: `cargo test --locked -p qcode` (trong `rust/`). Ca kích hoạt: `evals/*.triggers.json`; ca chấm đầu ra: [docs/details.md](docs/details.md).

Giấy phép Apache-2.0 (file `LICENSE` ở gốc repo). Phần chép và phỏng theo nguồn ngoài: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
