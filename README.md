Tiếng Việt · [English](README.en.md)

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:1e1b4b,55:6b46c1,100:0f766e&height=190&section=header&text=Q%20Kit&fontSize=56&fontColor=ffffff&fontAlignY=36&desc=Skill%20cho%20Claude%20Code%20%C2%B7%20d%C3%B9ng%20ri%C3%AAng%20hay%20chung&descSize=18&descAlignY=58" width="100%" alt="Q Kit" />

<img src="https://readme-typing-svg.demolab.com?font=Be+Vietnam+Pro&weight=600&size=21&color=6B46C1&center=true&vCenter=true&width=760&lines=11+g%C3%B3i%2C+49+skill%2C+kh%C3%B4ng+g%E1%BB%8Di+m%E1%BA%A1ng;H%E1%BB%8Fi+v%E1%BB%81+d%E1%BB%B1+%C3%A1n%2C+tr%E1%BA%A3+l%E1%BB%9Di+k%C3%A8m+ngu%E1%BB%93n;D%E1%BB%8Bch+Vi%E1%BB%87t+%E2%80%93+Anh+%E2%80%93+Nh%E1%BA%ADt%2C+gi%E1%BB%AF+s%E1%BB%91+li%E1%BB%87u" alt="11 gói, 49 skill; trả lời kèm nguồn; dịch Việt – Anh – Nhật" />

Phiên bản 3.1.0 · marketplace `qkit` (tên cũ: `ai-skills`).

[![Phiên bản](https://img.shields.io/badge/b%E1%BA%A3n-3.1.0-6b46c1?style=for-the-badge)](CHANGELOG.md)
[![Claude Code](https://img.shields.io/badge/Claude_Code-11_g%C3%B3i_%C2%B7_49_skill-D97757?style=for-the-badge&logo=claude&logoColor=white)](#-11-gói)
[![Python](https://img.shields.io/badge/Python-0_g%E1%BB%8Di_m%E1%BA%A1ng-0f766e?style=for-the-badge&logo=python&logoColor=white)](#-bên-trong-hoạt-động-thế-nào)
[![Giấy phép](https://img.shields.io/badge/Gi%E1%BA%A5y_ph%C3%A9p-Apache_2.0-555?style=for-the-badge)](LICENSE)

<img src="docs/img/qkit-hero.jpg" width="88%" alt="Q Kit: lệnh mẫu và thẻ 11 gói" />

</div>

> [!IMPORTANT]
> **Dự án đã có ai-skills 2.x hoặc Q Kit 3.0.1?** Claude: đọc [`UPGRADE-WITH-CLAUDE.md`](UPGRADE-WITH-CLAUDE.md) trước khi cài hay sửa gì, rồi làm theo các bước trong đó.

## ⏱️ Tóm tắt 2–3 phút

**Q Kit** dạy Claude Code làm từng loại việc theo một quy trình có kiểm bằng máy: tra tri thức dự án, sửa code theo card, viết và dịch Việt – Anh – Nhật, thiết kế, soát, làm code có kỷ luật. Mỗi gói chạy một mình; cài nhiều gói thì chúng tự dùng được nhau. Gói `q-core` đứng giữa: một router nhận mọi sự kiện hook và nhắc đúng lệnh.

![Q Kit: 11 gói xếp thành ba nhóm: lõi, làm việc hằng ngày, tắt mặc định; nét đứt là liên kết giữa các gói](docs/img/h1-plugins.vi.svg)

### 🧭 Bạn cần gì, dùng gói nào

| Bạn muốn | Gói | Gõ thử |
|---|---|---|
| 📚 Hỏi về dự án, nhận câu trả lời có nguồn | `q-kb` | `/q-kb:search cổng mặc định là bao nhiêu?` |
| 🔄 Sửa code có test, có người xem lại, không cần git | `q-flow` | `/q-flow:card new sửa-lời-chào` |
| ✍️ Viết, dịch, soát mail mà không sai số liệu | `q-write` | `/q-write:translate` + "dịch mail này sang tiếng Nhật" |
| 🎨 Vẽ sơ đồ, biểu đồ, làm slide, xuất PDF | `q-design` | `/q-design:diagram flow quy trình đăng ký, xuất svg` |
| 🔍 Soát thiết kế, báo cáo hoặc một thay đổi code | `q-review` | `/q-review:doc báo-cáo-tháng.md` |
| 🛠️ Gỡ lỗi chưa rõ nguyên nhân, làm code nhanh hơn | `q-code` | `/q-code:debug test_total sai khi giỏ hàng trống` |
| 🧩 Tạo, soát, thử, đóng gói một skill | `q-lab` | `/q-lab:lint plugins/demo` |

Không cần nhớ lệnh: khi việc khớp một skill, Claude nhận một dòng nhắc nêu đúng lệnh; mỗi lượt tối đa một dòng, không khớp thì im lặng. Xem mục nào đang bật: `/q-core:status`.

### Vì sao đáng thử

| | |
|---|---|
| ⚡ **Hook nhanh hơn** | Mỗi sự kiện một tiến trình thay vì sáu: 1.407,8 → 332,8 ms (trung vị 20 lần, một máy) |
| 📏 **Ít tốn ngữ cảnh** | Mô tả luôn nạp của 12 skill cũ: 3.607 → 2.699 ký tự; cả bộ 4.908 / trần 5.000; 28 skill chỉ gõ tay không tốn gì |
| 🔒 **Không gọi mạng** | Script chỉ dùng thư viện chuẩn; in PDF, quay video bằng trình duyệt có sẵn ở chế độ chặn mạng |
| ✅ **Kiểm có bằng chứng** | Mỗi bộ kiểm được thử hỏng có chủ đích (red proof) trước khi tin là đúng |

## 🧭 Một lượt làm việc

![Router q-core: sự kiện của Claude Code, một tiến trình router đọc trạng thái và luật, khớp thì in một dòng nhắc, không khớp hoặc lỗi thì im lặng](docs/img/h11-router.vi.svg)

1. Lúc mở phiên, mỗi gói chỉ ghi tên mình vào tệp trạng thái rồi im lặng.
2. Mỗi prompt và mỗi lần dùng công cụ, router `q-core` đọc danh sách gói đang bật và `auto.rules.json`, rồi đưa Claude tối đa một dòng `/q-gói:skill`. Router không gọi model, không lưu prompt, không chặn thao tác.
3. Claude nạp thân `SKILL.md` của skill đó; `references/` chỉ nạp khi bước đó cần.
4. Skill chạy script cho phần máy kiểm được (ví dụ `fact_check.py` so số, ngày, mã giữa bản gốc và bản dịch) và trả lời kèm kết quả kiểm.

## 📦 Cài, nâng cấp, quay lại

**Cài mới**

1. Giải nén zip 3.1.0 vào một thư mục cố định, trong Claude Code gõ `/plugin marketplace add <thư mục đó>`.
2. Cài gói nền rồi các gói cần dùng: `/plugin install q-core@qkit`, `/plugin install q-write@qkit`…
3. Mở phiên mới, gõ `/q-core:doctor`.

Máy không dùng được plugin: chép thư mục bằng `setup/install.py` (chạy thử trước, ghi khi có `--apply`). Từng bước: [`docs/guide/install.md`](docs/guide/install.md).

**Nâng cấp lên 3.1.0**: nâng thẳng từ 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 và 3.0.1; không nâng thẳng từ bản 1, 2.0.x, 3.0.0. Cách dễ nhất: mở Claude Code trong dự án và dán câu trong [`UPGRADE-WITH-CLAUDE.md`](UPGRADE-WITH-CLAUDE.md) (Claude chạy thử, báo sẽ đổi gì, chờ đồng ý rồi mới nâng). Tự làm: `tools/install/upgrade.ps1 -Target <dự án>` (chạy thử; thêm `-Apply` để ghi; `-Rollback` để quay lại). Bí danh tên 2.x đã bỏ ở 3.1.0. Tên 2.x và tên 3.0:

| Tên 2.x | Tên 3.0 |
|---|---|
| `kb`, `flow`, `review`, `code` | `q-kb`, `q-flow`, `q-review`, `q-code` |
| `writing-style` · `/writing-style:check` | `q-write` · `/q-write:edit` |
| `design` · `/design:report` | `q-design` · `/q-design:print` |
| `/writing-style:check translate` | `/q-write:translate` |

Khóa trong settings đổi từ `<gói>@ai-skills` sang `q-<gói>@qkit`.

Tên trạng thái đổi ở 3.1.0 (script cài đổi tên file trong dự án; tên cũ vẫn được đọc khi chưa có file mới):

| Tên cũ | Tên mới |
|---|---|
| `ai-skills.auto.json` | `qkit.auto.json` |
| `.ai-skills.json` | `.qkit.json` |
| `ai-skills/state/` | `qkit/state/` |
| dòng nhắc `[ai-skills]` | `[qkit]` |

Hướng dẫn đủ: [`UPGRADING.md`](UPGRADING.md).

**Quay lại**: bộ cài kiểu thư mục sao lưu trước khi ghi và in lệnh hoàn tác; `setup/install.py --target <dự án> --list-backups` liệt kê bản sao lưu, `--rollback <mốc>` trả về. Script hoặc `claude plugin`: `tools\install\upgrade.ps1 -Target <dự án> -Rollback` (chạy thử), rồi thêm `-Apply`. Không gỡ marketplace bằng tay: sẽ mất dữ liệu của gói.

| Thành phần | Cần |
|---|---|
| Python | 3.8 trở lên; `q-kb` cần 3.10 có SQLite FTS5 |
| bash cho hook | macOS, Linux có sẵn; Windows cần Git Bash |
| Edge hoặc Chrome | Chỉ cho `deck`, `print`, `q-video` |
| ffmpeg, Node.js, Go, Rust | Chỉ cho gói, skill tắt mặc định cần chúng |
| Quyền admin, mạng | Không cần |

### ✅ Kiểm đã chạy

- [ ] `/q-core:doctor` không có dòng `FAIL`.
- [ ] `/q-core:help` liệt kê đúng các gói bạn đã cài.
- [ ] Làm mục "Kiểm đã chạy" trong README của từng gói.

## 🧩 11 gói

Ký hiệu: ⚡ Claude tự gọi khi việc khớp · ⌨️ chỉ chạy khi bạn gõ.

| Gói | Làm gì | Skill |
|---|---|---|
| ⚙️ [`q-core`](plugins/q-core/README.md) | Router hook chung, cài đặt, khám bản cài | ⌨️ `help`, `setup`, `doctor`, `status` |
| 📚 [`q-kb`](plugins/q-kb/README.md) | Tri thức dự án, trả lời kèm nguồn | ⚡ `search`, `index` · ⌨️ `update`, `request` |
| 🔄 [`q-flow`](plugins/q-flow/README.md) | Card: gate, đóng băng, review, phát hành | ⚡ `card` · ⌨️ `lead`, `team` |
| ✍️ [`q-write`](plugins/q-write/README.md) | Viết, dịch, mail, thuật ngữ, báo cáo, thuyết trình | ⚡ `edit`, `translate`, `mail`, `glossary`, `report`, `present`, `digest` |
| 🎨 [`q-design`](plugins/q-design/README.md) | Giao diện web, slide, trang in, biểu đồ, sơ đồ | ⚡ `web`, `deck`, `print`, `chart`, `diagram`, `liquid-glass` (khi gọi tên hiệu ứng) · ⌨️ `extract` |
| 🔍 [`q-review`](plugins/q-review/README.md) | Soát chỉ đọc: thiết kế, code, tài liệu | ⚡ `design`, `code`, `doc` |
| 🛠️ [`q-code`](plugins/q-code/README.md) | Gỡ lỗi, sửa nhỏ có kiểm, đo hiệu năng | ⚡ `change`, `debug` · ⌨️ `perf`, `script`, `rust`, `go`, `port` |
| 🧱 [`q-lab`](plugins/q-lab/README.md) | Xưởng làm skill | ⌨️ `new`, `lint`, `eval`, `import`, `pack` |
| 🔬 [`q-research`](plugins/q-research/README.md) · tắt | Tìm hiểu tài liệu, web, so sánh, bản tóm | ⌨️ `docs`, `web`, `compare`, `brief` |
| ⚡ [`q-motion`](plugins/q-motion/README.md) · tắt | Chuyển động GSAP có lint | ⌨️ `gsap` |
| 📦 [`q-video`](plugins/q-video/README.md) · tắt | Video từ cảnh HTML: kịch bản, cắt, phụ đề, dựng | ⌨️ `script`, `cut`, `subtitle`, `render` |

![Biểu đồ cột chồng: số skill theo gói, chia skill tự gọi và skill chỉ gõ tay](docs/img/h12-skills.vi.svg)

---

## 🔬 Bên trong hoạt động thế nào

| Công nghệ | Dùng ở đâu |
|---|---|
| 🐍 Python thư viện chuẩn | Hook, bộ cài, mọi script kiểm; không cài thêm gói |
| 🐹 Go thư viện chuẩn | `q.exe`: router tùy chọn, cùng quyết định với `auto.py`, không phải khởi động Python; từ 3.0.1 Go chạy trước trên Windows, Python dự phòng; `q.exe` không nằm trong repo, dựng bằng `plugins/q-core/go/build.ps1`, kiểm bằng `--selftest` |
| 🌐 Edge / Chrome headless có sẵn | In PDF (`deck`, `print`), chụp từng khung video (`q-video`) |
| 🎬 ffmpeg | Ghép khung thành video (`q-video`) |
| 🟩 Node.js | Chỉ `extract` và bài thử thật của `gsap`; lint `gsap` vẫn là Python |
| 🗄️ SQLite FTS5 | Chỉ mục tìm kiếm của `q-kb` |

Các kỹ thuật khó, số đo, biểu đồ và cấu hình dùng chung: [`docs/guide/internals.md`](docs/guide/internals.md#các-kỹ-thuật-khó).

## ⚠️ Giới hạn đã biết

- Hook cần `bash` (Git Bash trên Windows) và Python; thiếu thì skill vẫn chạy, chỉ mất dòng nhắc.
- Thiếu `q-core` thì không có dòng nhắc; `doctor` báo `WARN`.
- Số đo hook là số so sánh trên một máy; số của bản 2.4 có thể thấp hơn thực.
- Không có trình duyệt: `deck`, `print`, `q-video` dừng với mã thoát 3 và một dòng hướng dẫn.
- Chỉ chạy trên Claude Code.

## Đọc tiếp

| Bạn cần | Trang |
|---|---|
| Dòng nhắc tự động, luật im lặng, bật / tắt | [`docs/guide/auto.md`](docs/guide/auto.md) |
| Bộ cài, doctor, gói portable, hook trên Windows | [`docs/guide/install.md`](docs/guide/install.md) |
| Nâng cấp, tên cũ và tên mới | [`UPGRADING.md`](UPGRADING.md) |
| Công nghệ bên trong, số đo, chi phí ngữ cảnh | [`docs/guide/internals.md`](docs/guide/internals.md) |
| So sánh với các bộ skill công khai | [`docs/guide/compare.md`](docs/guide/compare.md) |
| Cấu trúc repo, kiểm trước khi commit, đóng góp | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| Thay đổi theo phiên bản | [`CHANGELOG.md`](CHANGELOG.md) |

### Giấy phép

Apache License 2.0, toàn văn ở file `LICENSE`.

Copyright 2026 ai-skills contributors
