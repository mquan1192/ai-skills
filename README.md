Tiếng Việt · [English](README.en.md)

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:1e1b4b,55:6b46c1,100:0f766e&height=190&section=header&text=Q%20Kit&fontSize=56&fontColor=ffffff&fontAlignY=36&desc=Skill%20cho%20Claude%20Code%20%C2%B7%20Windows%20v%C3%A0%20Linux&descSize=18&descAlignY=58" width="100%" alt="Q Kit · skill cho Claude Code, Windows và Linux" />

**Q Kit** là bộ gói skill giúp người dùng Claude Code tra tri thức dự án, viết code, viết, dịch và soát theo quy trình có kiểm bằng máy. Viết bằng Rust, chạy trên Windows và Linux, ở máy tính hoặc phiên cloud.

[![Phát hành](https://img.shields.io/github/v/release/mquan1192/ai-skills?style=for-the-badge&label=b%E1%BA%A3n&color=6b46c1)](https://github.com/mquan1192/ai-skills/releases)
[![Claude Code](https://img.shields.io/badge/Claude_Code-plugin-D97757?style=for-the-badge&logo=claude&logoColor=white)](#-các-gói)
[![Rust](https://img.shields.io/badge/Rust-m%E1%BB%99t_ch%C6%B0%C6%A1ng_tr%C3%ACnh-8a1c12?style=for-the-badge&logo=rust&logoColor=white)](#-kỹ-thuật-nổi-bật)
[![Giấy phép](https://img.shields.io/badge/Gi%E1%BA%A5y_ph%C3%A9p-Apache_2.0-555?style=for-the-badge)](LICENSE)

<img src="docs/img/qkit-hero.jpg" width="88%" alt="Q Kit: lệnh mẫu và thẻ các gói" />

</div>

> [!IMPORTANT]
> **macOS và Linux arm64 ở lại bản 3.1.0**: [cách ghim phiên bản](UPGRADING.md#ở-lại-310). **Dự án đã có bản cũ?** Claude: đọc [`UPGRADE-WITH-CLAUDE.md`](UPGRADE-WITH-CLAUDE.md) trước khi cài hay sửa gì.

## ⏱️ Dùng để làm gì

| | |
|---|---|
| 📚 **Hỏi về dự án** | Câu trả lời kèm trang nguồn. `/q-kb:search cổng mặc định là bao nhiêu?` |
| 🛠️ **Viết code Rust và ngôn ngữ khác** | Quy tắc có mã, tự tới khi Claude mở file; kiểm bằng công cụ thật; chuyển ngôn ngữ. `/q-code:rust thêm lệnh export` |
| 🔄 **Sửa code có kiểm soát** | Mỗi việc một card: có test, có người xem lại, không cần git. `/q-flow:card new sửa-lời-chào` |
| ✍️ **Viết, dịch Việt – Anh – Nhật** | Mail, báo cáo, bản dịch được so lại số, ngày, mã. `/q-write:translate` |
| 🎨 **Vẽ và trình bày** | Sơ đồ, biểu đồ, slide, giao diện web, PDF. `/q-design:diagram flow quy trình đăng ký` |
| 🔍 **Soát trước khi gửi** | Chỉ đọc, không tự sửa. `/q-review:doc báo-cáo-tháng.md` |

Không cần nhớ lệnh: khi việc khớp một skill, Claude nhận một dòng nhắc nêu lệnh; không khớp thì im lặng. Với file code, router đưa luôn cả nội dung skill của ngôn ngữ hoặc framework đó cho Claude, kể cả trong sub-agent. Dòng nhắc tra KB và soát trước khi gửi tắt sẵn: `q auto on kb-first`, `q auto on review`; [xem, bật, tắt](docs/guide/auto.md).

### 🧩 Các gói

⚡ tự vào khi việc khớp ("theo file", "theo từ": router đưa vào khi gặp đúng loại file hoặc đúng từ, bạn cũng gõ được) · ⌨️ chỉ chạy khi bạn gõ · "tắt" là cài xong vẫn tắt, bật bằng `claude plugin enable <gói>@qkit`.

| Gói | Làm gì | Skill |
|---|---|---|
| ⚙️ [`q-core`](plugins/q-core/README.md) | Router nhắc việc cho cả bộ, cài đặt, khám bản cài | ⌨️ `help`, `setup`, `doctor`, `status`, `learn` |
| 📚 [`q-kb`](plugins/q-kb/README.md) | Tri thức dự án, trả lời kèm nguồn; tra nơi dùng, test, quyết định liên quan trước khi sửa code; bản đồ dự án (beta) | ⚡ `search`, `index` · ⌨️ `update`, `request` |
| 🔄 [`q-flow`](plugins/q-flow/README.md) | Sửa code theo card; chia việc cho nhiều phiên; làm rõ yêu cầu; kế hoạch dự án | ⚡ `card` · ⌨️ `tasks`, `require` (beta), `plan` |
| ✍️ [`q-write`](plugins/q-write/README.md) | Viết, dịch, mail, thuật ngữ, báo cáo, đoạn ngắn, bài nói, câu hỏi sẽ gặp; chép lời ghi âm | ⚡ `edit`, `translate`, `mail`, `glossary`, `report`, `present`, `digest`; theo từ: `transcribe` |
| 🎨 [`q-design`](plugins/q-design/README.md) | Giao diện web, slide, trang in, biểu đồ, sơ đồ | ⚡ `web`, `deck`, `print`, `chart`, `diagram`; theo từ: `liquid-glass` · ⌨️ `extract` |
| 🔍 [`q-review`](plugins/q-review/README.md) | Soát chỉ đọc: thiết kế, code, tài liệu, bảo mật; phản biện kế hoạch | ⚡ `design`, `code`, `doc`; theo từ: `challenge` (beta) · ⌨️ `security`, `spec-mine` (beta) |
| 🛠️ [`q-code`](plugins/q-code/README.md) | Rust là chính; gỡ lỗi, sửa nhỏ, đo hiệu năng, chuyển ngôn ngữ | ⚡ `rust`, `change`, `debug`; theo file: `go`, `cpp`, `script`; theo từ: `test` (beta) · ⌨️ `port`, `perf`, `rattle` (beta) |
| 🧱 [`q-lab`](plugins/q-lab/README.md) · tắt | Xưởng làm skill | ⌨️ `new`, `lint`, `eval`, `import`, `pack` |
| 📜 [`q-lang`](plugins/q-lang/README.md) | Quy tắc cho 12 ngôn ngữ khác | ⚡ theo file: `html`, `css`, `javascript`, `typescript`, `python`, `csharp`, `java`, `kotlin`, `swift`, `php`, `sql`, `zig` (beta) |
| 🧩 [`q-stack`](plugins/q-stack/README.md) | Quy tắc theo họ framework (beta) | ⚡ theo file: `frontend`, `backend`, `mobile`, `data`, `infra` |
| 🔬 [`q-research`](plugins/q-research/README.md) · tắt | Tìm hiểu tài liệu, web; so sánh, bản tóm | ⌨️ `web`, `compare` |
| ⚡ [`q-motion`](plugins/q-motion/README.md) · tắt | Chuyển động GSAP có lint | ⚡ theo file, theo từ: `gsap` |
| 📦 [`q-video`](plugins/q-video/README.md) · tắt | Video từ cảnh HTML: kịch bản, cắt, phụ đề, dựng | ⚡ theo file: `subtitle` · ⌨️ `script`, `cut`, `render` |

## 🔬 Kỹ thuật nổi bật

| Bài toán | Cách làm | Kết quả đo được | Mã nguồn |
|---|---|---|---|
| 🪝 **Nhắc đúng lệnh mà không làm chậm** | Một tiến trình Rust trả lời thay cho mọi gói; lỗi hoặc quá 2 giây thì im lặng | 13,5 ms mỗi câu nhắc (trung vị 20 lần, một máy Linux, 22/12/2026) | [`router.rs`](rust/crates/qhook/src/router.rs) · [số đo](docs/guide/internals.md#thời-gian-của-hook) |
| 🔒 **Tải chương trình an toàn** | Tự nhận Windows hay Linux, tải đúng một file, so SHA-256 với giá trị nằm trong gói | File lệch thì không cài; bản đang có vẫn giữ | [`q-boot.sh`](plugins/q-core/boot/q-boot.sh) · [test](rust/crates/qsetup/tests/boot.rs) |
| 📜 **Quy tắc code kiểm được** | Mỗi quy tắc có mã, mức, phiên bản, nguồn; lệnh quét chỉ ra chỗ cần đọc lại | 473 quy tắc cho 15 ngôn ngữ, riêng Rust 107 (30/12/2026) | [`shared/rules/`](shared/rules/SOURCES.md) |
| ✍️ **Dịch mà không sai số liệu** | Rút số, ngày, giờ, mã ở hai bản rồi so, hiểu cách viết ngày của ba thứ tiếng | Sai một ngày là thoát mã 1 (ví dụ bên dưới) | [`fact_check.rs`](rust/crates/qwrite/src/fact_check.rs) |
| 📏 **Nhiều skill mà ít tốn ngữ cảnh** | Phiên chỉ nạp sẵn mô tả ngắn của skill tự gọi; 73 skill nhưng chỉ 21 mô tả; vượt trần thì không qua bước kiểm | 5.189 / 5.200 ký tự (01/01/2027) | [`budget.json`](tools/budget.json) |
| 📦 **Nâng cấp mà không mất file đã sửa** | So ba chiều bằng SHA-256, sao lưu trước khi ghi, lỗi giữa chừng thì tự hoàn tác | Test so từng byte sau khi quay lại | [`qsetup`](rust/crates/qsetup/src) · [test](rust/crates/qsetup/tests/setup.rs) |

![Router q-core: sự kiện của Claude Code, một tiến trình router đọc trạng thái và luật, khớp thì in một dòng nhắc hoặc đưa vào cả skill, không khớp hoặc lỗi thì im lặng](docs/img/h11-router.vi.svg)

Router không gọi mạng, không gọi model, không lưu prompt. Bộ khởi động của `q-core` có dùng mạng: phiên đầu tải `q` từ GitHub Release; đặt `QKIT_BOOT=off` để tắt. Chi tiết và số đo khác: [`docs/guide/internals.md`](docs/guide/internals.md).

## Trạng thái

| Mục | Hiện tại (đo ngày 01/01/2027) |
|---|---|
| Đã có | 13 gói, 73 skill: 21 tự gọi, 26 vào theo file hoặc từ, 26 chỉ gõ tay; 2.307 test Rust đạt trên Linux |
| Beta | `q-stack`, `q-lang:zig`, `q-flow:require`, `q-review:challenge`, `q-review:spec-mine`, `q-review:security`, `q-code:test`, `q kb overview`, `q-code:rattle` ([Rattle](https://github.com/anthropics/rattle) là ngôn ngữ thử nghiệm, chỉ chạy trên Linux x64) |
| Chưa đo | Thời gian hook trên Windows |

Những phần chưa kiểm của từng bản và thay đổi theo phiên bản: [`CHANGELOG.md`](CHANGELOG.md).

## 📜 Ví dụ lệnh

Bản gốc ghi giao ngày 15/01/2027, bản dịch tiếng Nhật ghi nhầm thành ngày 16:

```text
$ q write fact-check goc.md dich.md --ui vi
fact_check: FAIL; thiếu 1, thêm 1, gợi ý 0; dữ kiện: nguồn 4, bản ra 4; ngôn ngữ vi -> ja; chế độ keep
THÊM ngày "2027年1月16日" (bản ra dòng 1): nguồn không có. Sửa: bỏ đi, hoặc ghi rõ nguồn
THIẾU ngày "15/01/2027" (nguồn dòng 1): bản ra không có. Sửa: chép đúng từ nguồn, hoặc ghi cho người duyệt là cố ý đổi
```

## 📦 Chạy thử

Gói nào cũng cần `q-core`; Claude Code tự cài nó cùng gói đầu tiên. Cần: Claude Code trên Windows x64 (có Git for Windows) hoặc Linux x64. Không cần Python, không cần quyền admin.

```text
/plugin marketplace add mquan1192/ai-skills
/plugin install q-core@qkit
/plugin install q-code@qkit
/plugin install q-lang@qkit
/plugin install q-stack@qkit
```

Mở phiên mới: `q-core` tự nhận hệ của máy, tải chương trình `q` (khoảng 18 MB, một lần) và kiểm SHA-256. Gõ `/q-core:doctor`, dòng `program` là `OK` là đạt.

**Phiên cloud:** thêm các lệnh cài vào setup script của môi trường; mạng cần ra được `github.com` và `release-assets.githubusercontent.com`. Các dòng cần chép, máy không có mạng, cài chung cho cả nhóm: [`docs/guide/install.md`](docs/guide/install.md).

## ⚙️ Vận hành

| Việc | Lệnh hoặc nơi xem |
|---|---|
| Nâng cấp | `claude plugin marketplace update qkit`, rồi `claude plugin update q-core@qkit` và từng gói. Từ 2.x hoặc bộ cài cũ: [`UPGRADING.md`](UPGRADING.md) |
| Cài, quay lại theo dự án | `q setup plan`, `apply`, `rollback` |
| Khám bản cài | `/q-core:doctor` |
| Xem, bật, tắt dòng nhắc | `/q-core:status` · [`docs/guide/auto.md`](docs/guide/auto.md) |
| Claude nhớ cách bạn làm việc | `/q-core:learn` · [`docs/guide/learn.md`](docs/guide/learn.md) |
| Cấu hình chung | `.qkit.json` ở gốc dự án · [các khóa](docs/guide/internals.md#cấu-hình-dùng-chung) |

## 🧱 Cấu trúc

| Đường dẫn | Là gì |
|---|---|
| `plugins/<gói>/` | Từng gói: skill, tài liệu tham khảo, README |
| `rust/` | Mã của `q` (người dùng chạy) và `qdev` (bộ kiểm) |
| `shared/rules/` | Bộ quy tắc theo ngôn ngữ, kèm nguồn |
| `docs/` | Hướng dẫn, hình, luật cho người bảo trì |

## ✅ Kiểm trước khi merge

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check   # mã thoát 0 là đạt
```

## Tài liệu

| Bạn cần | Xem |
|---|---|
| So sánh với các bộ skill công khai | [`docs/guide/compare.md`](docs/guide/compare.md) |
| Dùng `q` trong CI | [`docs/guide/ci.md`](docs/guide/ci.md) |
| Đóng góp, các bước kiểm | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| Quy tắc cho Claude | [`CLAUDE.md`](CLAUDE.md) |

## ⚠️ Giới hạn

- Chỉ làm cho Claude Code trên Windows x64 và Linux x64.
- Chưa tải được `q` thì hook im lặng; skill nói rõ bước nào chưa kiểm.
- Xuất PDF và dựng video cần Edge hoặc Chrome có sẵn; video cần thêm ffmpeg.

## Giấy phép

[Apache-2.0](LICENSE). Bên thứ ba: [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md). Copyright 2026 ai-skills contributors.
