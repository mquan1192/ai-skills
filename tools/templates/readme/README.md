Tiếng Việt · [English](README.en.md)

# [icon gói] [tên gói]: [một câu: gói làm gì, cho ai]

Phiên bản [x.y.z] · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | [một câu, không dùng thuật ngữ chưa giải thích] |
| Hợp khi | [việc hay gặp mà gói giúp được] |
| Không hợp khi | [việc dễ nhầm, kèm gói nên dùng thay] |
| Tự chạy khi | [skill Claude tự gọi, dòng nhắc của router `q-core`; không có thì ghi "Không tự chạy"] |
| Ghi vào đâu | [thư mục, file gói ghi; chỉ đọc thì ghi "Không ghi gì"] |
| Cần gì | Claude Code trên Windows x64 hoặc Linux x64; lệnh `q` (gói `q-core`) [, thứ khác] |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/[gói]:[skill] [ví dụ]` | [việc Claude làm] | [dòng kết quả thật, chép từ một lần chạy] |

## 🔬 Bên trong chạy thế nào

![Hình: luồng chính của gói](docs/img/[tên-hình].vi.svg)

Hình vẽ từ spec cùng tên (`docs/img/[tên-hình].vi.json`) bằng gói `q-design` (`q design diagram <spec>.json`); hình luồng có thể là một khối `mermaid`.

1. [Bước 1: lệnh `q …` nào chạy, đọc gì, ghi gì]
2. [Bước 2]
3. [Bước 3]
4. [Bước 4]

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `[tên]` | [việc] | [README skill](skills/[tên]/README.md) |
| ⌨️ Gọi tay | skill `[tên]` | [việc] | [README skill](skills/[tên]/README.md) |
| 🪝 Nhắc | router `q-core`, mục `[khóa]` | [khi nào in, in gì; gói không tự đăng ký hook] | [Auto](../../docs/guide/auto.md) |
| 📜 Lệnh | `q [nhóm] [lệnh]` | [việc] | [liên kết] |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `qkit-v[x.y.z].zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install [tên gói]@qkit`; `q-core` được cài kèm
3. [bước khởi tạo dữ liệu nếu gói cần; không cần thì ghi "Mở phiên mới."]

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/[gói]:[skill]`; thấy [kết quả nhìn thấy được].
- [ ] [kiểm thứ hai nếu có, ví dụ doctor in `doctor: OK`]

### Gỡ

`/plugin uninstall [tên gói]@qkit` · [dữ liệu còn lại sau khi gỡ và cách xóa].

## ⚙️ Cấu hình

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `[khóa hay đổi]` | `[giá trị]` | [ý nghĩa; tối đa 6 dòng] |

Bảng đầy đủ: [README skill hoặc `docs/` của gói].

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | [số] | [lệnh] |
| Khi gọi (file `SKILL.md`, byte) | [số] | [lệnh] |
| Dòng nhắc (router `q-core`, mỗi lần in) | [số] | [lệnh] |

## 🔒 An toàn

- Mạng: [có / không gọi mạng]
- Nơi ghi: [thư mục]
- [tối đa 4 gạch đầu dòng]

## ⚠️ Giới hạn đã biết

- [tối đa 4 gạch đầu dòng]

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

[Nâng cấp từ bản cũ, cách chạy test của gói, giấy phép và bên thứ ba.]

</details>
