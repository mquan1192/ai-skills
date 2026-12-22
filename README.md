Tiếng Việt · [English](README.en.md)

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:1e1b4b,55:6b46c1,100:0f766e&height=190&section=header&text=Q%20Kit&fontSize=56&fontColor=ffffff&fontAlignY=36&desc=Skill%20cho%20Claude%20Code%20%C2%B7%20d%C3%B9ng%20ri%C3%AAng%20hay%20chung&descSize=18&descAlignY=58" width="100%" alt="Q Kit · skill cho Claude Code, dùng riêng hay chung" />

**Q Kit** là bộ gói skill giúp người dùng Claude Code tra tri thức dự án, sửa code, viết, dịch và soát theo quy trình có kiểm bằng máy. Viết bằng Python (thư viện chuẩn), chạy trên Windows, macOS và Linux.

[![Phát hành](https://img.shields.io/github/v/release/mquan1192/ai-skills?style=for-the-badge&label=b%E1%BA%A3n&color=6b46c1)](https://github.com/mquan1192/ai-skills/releases)
[![Claude Code](https://img.shields.io/badge/Claude_Code-plugin-D97757?style=for-the-badge&logo=claude&logoColor=white)](#-các-gói)
[![Python](https://img.shields.io/badge/Python-0_g%E1%BB%8Di_m%E1%BA%A1ng-0f766e?style=for-the-badge&logo=python&logoColor=white)](#-kỹ-thuật-nổi-bật)
[![Giấy phép](https://img.shields.io/badge/Gi%E1%BA%A5y_ph%C3%A9p-Apache_2.0-555?style=for-the-badge)](LICENSE)

<img src="docs/img/qkit-hero.jpg" width="88%" alt="Q Kit: lệnh mẫu và thẻ các gói" />

</div>

> [!IMPORTANT]
> **Dự án đã có ai-skills 2.x hoặc Q Kit 3.0.1?** Claude: đọc [`UPGRADE-WITH-CLAUDE.md`](UPGRADE-WITH-CLAUDE.md) trước khi cài hay sửa gì, rồi làm theo các bước trong đó.

## ⏱️ Dùng để làm gì

| | |
|---|---|
| 📚 **Hỏi về dự án** | Câu trả lời kèm trang nguồn. Gõ thử `/q-kb:search cổng mặc định là bao nhiêu?` |
| 🔄 **Sửa code có kiểm soát** | Mỗi việc một card: có test, có người xem lại, không cần git. `/q-flow:card new sửa-lời-chào` |
| ✍️ **Viết, dịch Việt – Anh – Nhật** | Mail, báo cáo, bản dịch được so lại số, ngày, mã. `/q-write:translate` |
| 🎨 **Vẽ và trình bày** | Sơ đồ, biểu đồ, slide, giao diện web, PDF. `/q-design:diagram flow quy trình đăng ký` |
| 🔍 **Soát trước khi gửi** | Chỉ đọc, không tự sửa: thiết kế, tài liệu, thay đổi code. `/q-review:doc báo-cáo-tháng.md` |
| 🛠️ **Gỡ lỗi, tăng tốc** | Tìm nguyên nhân trước khi sửa, đo trước và sau. `/q-code:debug test_total sai khi giỏ hàng trống` |

Không cần nhớ lệnh: khi việc khớp một skill, Claude nhận một dòng nhắc nêu đúng lệnh; không khớp thì im lặng. Mỗi gói chạy được một mình; cài nhiều gói thì chúng tự dùng được nhau.

### 🧩 Các gói

⚡ Claude tự gọi khi việc khớp · ⌨️ chỉ chạy khi bạn gõ · "tắt" là tắt mặc định.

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

## 🔬 Kỹ thuật nổi bật

| Bài toán | Cách làm | Kết quả đo được | Mã nguồn |
|---|---|---|---|
| 🪝 **Nhiều gói cùng nghe một sự kiện** | Một router nhận thay cho cả bộ, in tối đa một dòng nhắc; lỗi hoặc quá 2 giây thì im lặng | 1.407,8 → 332,8 ms mỗi prompt (trung vị 20 lần, một máy, 14/12/2026) | [`auto.py`](shared/aiskills/auto.py) · [số đo](docs/img/h14-hook.vi.csv) |
| ✍️ **Dịch mà không sai số liệu** | Script rút số, ngày, giờ, mã ở bản gốc và bản dịch rồi so, hiểu cách viết ngày Việt, Anh, Nhật | Sai một ngày là thoát mã 1 (ví dụ bên dưới) | [`fact_check.py`](plugins/q-write/skills/edit/scripts/fact_check.py) |
| ✅ **Tin được bộ kiểm** | Red proof: cố tình làm hỏng mã, test phải báo lỗi thì mới được tin | `q-lab`: bắt 112/112 lỗi cài vào (22/12/2026) | [`red_proof_lab.py`](plugins/q-lab/tests/red_proof_lab.py) |
| 📏 **Nhiều skill mà ít tốn ngữ cảnh** | Phiên chỉ nạp sẵn mô tả ngắn; vượt trần ký tự thì không qua bước kiểm | 4.908 / 5.000 ký tự mô tả luôn nạp (22/12/2026) | [`budget_check.py`](tools/budget_check.py) |
| 📦 **Cài mà không mất file đã sửa** | So ba chiều bằng SHA-256, sao lưu trước khi ghi, lỗi giữa chừng thì tự hoàn tác | Test so từng byte sau khi hoàn tác | [`installer_core.py`](shared/aiskills/installer_core.py) · [test](tools/tests/test_installer_core.py) |
| 🔒 **In PDF không ra mạng** | Trình duyệt có sẵn chạy với DNS trỏ "không tìm thấy" và proxy không dùng được | Trang cần tải từ mạng thì dừng, không ghi file | [`html_to_pdf.py`](plugins/q-design/skills/print/scripts/html_to_pdf.py) |

![Router q-core: sự kiện của Claude Code, một tiến trình router đọc trạng thái và luật, khớp thì in một dòng nhắc, không khớp hoặc lỗi thì im lặng](docs/img/h11-router.vi.svg)

Router không gọi model, không lưu prompt. Công nghệ, kỹ thuật và số đo khác: [`docs/guide/internals.md`](docs/guide/internals.md).

## Trạng thái

| Mục | Hiện tại (đo ngày 22/12/2026) |
|---|---|
| Giai đoạn | Đang dùng, đã phát hành; bản mới nhất ở huy hiệu đầu trang |
| Đã có | 11 gói, 49 skill: 21 tự gọi, 28 chỉ gõ tay; bộ cài, nâng cấp, quay lại; bản portable cho Windows x64 |
| Đang thử nghiệm | Router Go `q.exe` (Python dự phòng); thành phần React của `liquid-glass`, chưa biên dịch hay chạy thử |
| Chưa có | Bộ cài kiểu thư mục cho `q-code`, `q-review`: dùng bằng plugin |

Thay đổi theo phiên bản: [`CHANGELOG.md`](CHANGELOG.md).

## 📜 Ví dụ lệnh

Bản gốc ghi giao ngày 15/01/2027, bản dịch tiếng Nhật ghi nhầm thành ngày 16:

```text
$ python plugins/q-write/skills/edit/scripts/fact_check.py goc.md dich.md --ui vi
fact_check: FAIL; thiếu 1, thêm 1, gợi ý 0; dữ kiện: nguồn 4, bản ra 4; ngôn ngữ vi -> ja; chế độ keep
THÊM ngày "2027年1月16日" (bản ra dòng 1): nguồn không có. Sửa: bỏ đi, hoặc ghi rõ nguồn
THIẾU ngày "15/01/2027" (nguồn dòng 1): bản ra không có. Sửa: chép đúng từ nguồn, hoặc ghi cho người duyệt là cố ý đổi
```

## 📦 Chạy thử

Cần: Claude Code, Python 3.8 trở lên (`q-kb` cần 3.10), Git Bash nếu dùng Windows. Không cần quyền admin. Gõ trong Claude Code:

```text
/plugin marketplace add mquan1192/ai-skills
/plugin install q-core@qkit
/plugin install q-write@qkit
```

Mở phiên mới, gõ `/q-core:doctor`: không có dòng `FAIL` là đạt. Cài từ zip, máy không có Python hoặc không dùng được plugin: [`docs/guide/install.md`](docs/guide/install.md).

## ⚙️ Vận hành

| Việc | Lệnh hoặc nơi xem |
|---|---|
| Nâng cấp | Dán câu trong [`UPGRADE-WITH-CLAUDE.md`](UPGRADE-WITH-CLAUDE.md) cho Claude, hoặc `tools/install/upgrade.ps1 -Target <dự án>` (chạy thử; `-Apply` để ghi) |
| Quay lại bản cũ | `tools/install/upgrade.ps1 -Target <dự án> -Rollback`, rồi thêm `-Apply`. Không gỡ marketplace bằng tay: sẽ mất dữ liệu của gói |
| Khám bản cài | `/q-core:doctor` |
| Xem, bật, tắt dòng nhắc | `/q-core:status` · [`docs/guide/auto.md`](docs/guide/auto.md) |
| Cấu hình chung | `.qkit.json` ở gốc dự án · [các khóa](docs/guide/internals.md#cấu-hình-dùng-chung) |

## 🧱 Cấu trúc

| Đường dẫn | Là gì |
|---|---|
| `plugins/<gói>/` | Từng gói, tự đủ: skill, hook, bộ cài, test, README |
| `shared/` | Nguồn duy nhất của phần dùng chung, được chép vào từng gói |
| `tools/` | Công cụ kiểm, đóng gói, nâng cấp |
| `docs/` | Hướng dẫn, hình, luật cho người bảo trì |

## ✅ Kiểm trước khi merge

```bash
python -I -B tools/check.py   # mã thoát 0 là đạt
```

## Tài liệu

| Bạn cần | Xem |
|---|---|
| Cài đặt, bản portable, hook trên Windows | [`docs/guide/install.md`](docs/guide/install.md) |
| Nâng từ bản cũ, bảng tên cũ và tên mới | [`UPGRADING.md`](UPGRADING.md) |
| So sánh với các bộ skill công khai | [`docs/guide/compare.md`](docs/guide/compare.md) |
| Đóng góp, các bước kiểm | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| Quy tắc cho Claude | [`CLAUDE.md`](CLAUDE.md) |

## ⚠️ Giới hạn

- Chỉ chạy trên Claude Code.
- Thiếu `bash`, Python hoặc `q-core` thì skill vẫn dùng được, chỉ mất dòng nhắc.
- `deck`, `print`, `q-video` cần Edge hoặc Chrome; không có thì dừng với mã thoát 3.
- Số đo hook lấy trên một máy, chỉ để so sánh.

## Giấy phép

[Apache-2.0](LICENSE). Bên thứ ba: [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md). Copyright 2026 ai-skills contributors.
