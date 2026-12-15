Tiếng Việt · [English](UPGRADING.en.md)

# Nâng cấp Q Kit (trước là ai-skills)

Trang này chỉ cách lên bản mới nhất từ bản đang dùng, sao cho mỗi skill và mỗi hook chỉ còn một bản trong dự án. Tìm dòng của bạn ở bảng 1, làm theo mục mà dòng đó chỉ, rồi làm mục 6 "Sau khi nâng".

Từ 2.2.0, cả bộ có một số phiên bản chung: mọi gói mang cùng số với bộ (ví dụ `kb` 2.2.1, `flow` 2.2.1). Số này ghi ở `metadata.version` của `.claude-plugin/marketplace.json` và trên tên zip của bản phát hành.

## Lên 3.0.1

3.0.1 là bản phát hành đầu tiên của Q Kit; 3.0.0 không phát hành. Các mục "Từ 2.3.1 hoặc 2.4.0 lên 3.0.0" bên dưới dùng cho 3.0.1 (tên mới giống hệt). Ba cách lên bằng script, chạy thử trước rồi mới `-Apply`, có rollback trả đúng byte: `tools/install/install-i3.ps1` trong zip `ai-skills-v3.0.1.zip`, hướng dẫn `tools/install/README.md`.

| Máy đang có | Lệnh (chạy thử; thêm `-Apply` để cài) |
|---|---|
| Chưa có ai-skills | `pwsh -NoProfile -File tools\install\install-i3.ps1 -Target <dự án> -From fresh` |
| ai-skills 2.4.0 giải nén từ zip, khai trong `.claude/settings.json` của dự án | `... -From 2.4.0` |
| ai-skills 2.3.1 trong `.claude/ai-skills/v2.3.1` | `... -From 2.3.1` |

2.4.0 cài bằng `claude plugin marketplace add` (không có trong `settings.json`): script dừng ở exit 1, làm tay theo mục "Các bước" bên dưới.

**Router Go chạy trước (thử nghiệm; red proof 24/24), Python dự phòng.** Zip `q-core` kèm `go/bin/q.exe` (Go 1.27.5; SHA-256 `642f40b649e144996be157204ca658294c76791c7bbdae2002b656e9c44cc957` trong `SHA256SUMS.txt`). Trên Windows, hook đầu tiên kiểm SHA-256 và `q.exe --selftest`, đạt thì `q.exe` trả lời các hook sau; thiếu `q.exe`, SHA-256 lạ, selftest hỏng hay `q.exe` lỗi khi chạy thì Python trả lời, không chặn gì. Tắt Go: `QKIT_ROUTER=python` hoặc file `go/bin/q.exe.off`. `hooks/hooks.json` không cần sửa tay.

## Từ 2.3.1 hoặc 2.4.0 lên 3.0.0

Bản 3.0.0 đổi tên cả bộ thành **Q Kit** (trước là ai-skills). Nội dung 18 skill cũ giữ nguyên; việc nâng cấp chủ yếu là đổi tên và cài thêm gói `q-core`. Cách làm giống nhau cho 2.3.1 và 2.4.0. Các mục "Đường lên 2.3" trở xuống giữ tên của thời đó.

### Tên cũ và tên mới

Marketplace đổi từ `ai-skills` sang `qkit`. Mỗi gói thêm tiền tố `q-`; lệnh gọi skill đổi theo tên gói. Bảng lấy từ các dòng `"since": "3.0.0"` của `shared/rename-map.json`.

| Gói cũ | Gói mới | Lệnh mới | Ghi chú |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | Tên skill giữ nguyên |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | Tên skill giữ nguyên |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` đổi thành **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` đổi thành **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | Tên skill giữ nguyên |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | Tên skill giữ nguyên |

Ba điểm dễ nhầm:

1. `/q-write:report` là skill **mới** (viết lời và khung báo cáo). Skill in báo cáo ra PDF trước đây tên `design:report`, nay là `/q-design:print`.
2. Lệnh `/writing-style:check translate` không còn. Việc dịch dùng skill riêng `/q-write:translate`.
3. Khóa bật gói trong file settings đổi từ `<gói>@ai-skills` sang `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`).

Tên cũ được ghi trong `rename-map.json` đến 3.1.0. Cài bằng plugin: chỉ còn tên mới ngay sau khi nâng, vì tên cũ thuộc gói đã gỡ; hãy chuyển sang tên mới ngay. Cài bằng chép thư mục: thư mục giữ tên 2.x (`kb-search`, `flow-card`, `design-web`, `writing-style-check`), chỉ `design-report` thành `design-print`; bảng tên ghi thư mục thật ở khóa `folder`, không có skill chuyển hướng.

### Các bước

1. Đóng các phiên Claude Code đang mở trong dự án.
2. Giải nén zip 3.0.0 vào một thư mục **mới**. Không giải nén đè lên thư mục của bản cũ: thư mục đó còn cần nếu phải quay lại.
3. Gỡ các gói cũ, rồi gỡ marketplace cũ: `claude plugin uninstall <gói>@ai-skills` cho từng gói đang dùng, sau đó `claude plugin marketplace remove ai-skills`. Không để `ai-skills` và `qkit` cùng bật: mỗi lệnh sẽ có hai bản (ví dụ `/kb:search` và `/q-kb:search`), và các dòng nhắc in hai lần.
4. Thêm marketplace mới và cài gói: `claude plugin marketplace add <thư mục 3.0.0>`, rồi `claude plugin install q-core@qkit` và `claude plugin install q-<gói>@qkit` cho từng gói cần dùng.
5. Dự án bật gói trong `.claude/settings.json` dùng chung: đổi mỗi khóa `<gói>@ai-skills` thành `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`).
6. Mở phiên mới, gõ `/q-core:doctor` (chỉ đọc). Kết quả không có dòng `FAIL` là xong.
7. Giữ thư mục của bản cũ đến khi đã dùng 3.0.0 vài ngày mà không cần quay lại, sau đó mới xóa.

Từ 3.0.1, cài mới và nâng từ 2.4.0 cũng làm được bằng script (mục "Lên 3.0.1"); cả ba đường và rollback đã kiểm trên thư mục thử.

### Skill và gói mới

| Nhóm | Có gì | Mặc định |
|---|---|---|
| Tài liệu, slide | `/q-design:deck` (slide 16:9 HTML → PDF), `/q-write:present`, `/q-write:report`, `/q-review:doc` | Bật |
| Viết | `/q-write:translate`, `/q-write:mail`, `/q-write:glossary` | Bật |
| Lõi | `q-core`: `help`, `setup`, `doctor`, `status` | Bật, chỉ gõ tay |
| Skill cần công cụ ngoài | `/q-code:perf`, `:rust`, `:go`, `:port`; `/q-design:extract` | Có trong gói đang bật, chỉ gõ tay |
| Gói tùy chọn | `q-lab` (`new`, `lint`, `eval`, `import`, `pack`), `q-motion` (`gsap`), `q-video` (`script`, `cut`, `subtitle`, `render`), `q-research` (`docs`, `web`, `compare`, `brief`) | **Tắt**, chỉ gõ tay |

Skill chỉ gõ tay không tự chạy và không tốn phần mô tả luôn nạp. Bộ nay có 11 gói; giới hạn của bộ là 12 gói và 50 skill.

### Bật gói tùy chọn

Bốn gói `q-lab`, `q-motion`, `q-video`, `q-research` mang thẻ `optional` trong `marketplace.json`: chỉ chạy khi bạn tự cài.

1. Cài công cụ mà gói hoặc skill cần:

   | Gói / skill | Công cụ |
   |---|---|
   | `q-video` | ffmpeg; Edge hoặc Chrome |
   | `q-motion` | Node.js |
   | `/q-design:extract` | Node.js và playwright-cli |
   | `/q-code:rust`, `/q-code:go`, `/q-code:port` | Rust hoặc Go |

2. Bật gói: `claude plugin install q-video@qkit` (tương tự cho ba gói còn lại), rồi mở phiên mới.
3. PATH không bị sửa. Skill hỏi đường dẫn công cụ khi không tìm thấy.

### Router Go và model e5 (tùy chọn)

- **Router Go.** Từ 3.0.1 router Go chạy trước, Python dự phòng (mục "Lên 3.0.1"); không đổi `hooks/hooks.json` sang lệnh `q.exe` trực tiếp, vì lệnh đó bỏ mất đường dự phòng. Máy có Go dựng lại `q.exe` bằng `go/build.ps1 -Go <go.exe>`; bản dựng có SHA-256 khác bản phát hành thì Python trả lời. Số đo trên một máy đang quá tải (20 lần, trung vị): bản Go trả lời sớm hơn Python gọi thẳng 1,3–2,1 giây mỗi sự kiện; số này chỉ để so tương đối. Bước `router` của doctor có thêm một dòng cho biết router nào đang trả lời.
- **Model e5.** Gói `q-kb` tìm theo từ khóa như cũ. Model multilingual-e5-small (268 MB) không đi kèm và tắt mặc định; cách đặt model, bật, tắt nằm ở `docs/semantic-model.md` của gói. `python setup/model_check.py --root <dự án>` in một dòng trạng thái `OFF`, `ABSENT`, `READY` hoặc `BROKEN` (chỉ `BROKEN` thoát 1). Model thiếu hoặc không chạy được thì kết quả vẫn là tìm theo từ khóa.

### Xuất PDF và ảnh: dùng Edge / Chrome cài sẵn

- `deck`, `print` và `q-video` dùng trình duyệt Edge hoặc Chrome đã cài trên máy, tìm theo đường dẫn chuẩn. Bản 3.0.0 không kèm trình duyệt riêng.
- Máy không có trình duyệt, hoặc trình duyệt không in được ở chế độ không cửa sổ: lệnh dừng với mã thoát 3 và một dòng hướng dẫn. Đây không phải lỗi của tài liệu.
- Trường hợp đó: mở file HTML bằng trình duyệt và in ra PDF bằng tay.

### Quay lại bản cũ

1. Gỡ các gói mới, rồi gỡ marketplace: `claude plugin uninstall q-<gói>@qkit` cho từng gói (cả `q-core`), sau đó `claude plugin marketplace remove qkit`.
2. Thêm lại thư mục đã giải nén của bản cũ (2.3.1 hoặc 2.4.0): `claude plugin marketplace add <thư mục cũ>`, rồi `claude plugin install <gói>@ai-skills` cho từng gói. Thư mục cũ đã bị xóa thì giải nén lại zip của bản cũ.
3. Đã đổi khóa trong `.claude/settings.json` ở bước 5: đổi ngược lại thành `<gói>@ai-skills`.
4. Mở phiên mới. File do skill tạo ra (báo cáo, slide, glossary) không bị đụng tới.

## Từ 2.3.x lên 2.4.0

Không đổi tên skill nào. Cài bằng plugin: `claude plugin marketplace remove ai-skills`, `claude plugin marketplace add <thư mục đã giải nén ai-skills-v2.4.0.zip>`, rồi `claude plugin install <gói>@ai-skills` cho từng gói đang dùng, và mở phiên mới. Không dùng `claude plugin marketplace update` / `claude plugin update` khi thư mục marketplace đổi theo bản: CLI còn nhớ đường dẫn cũ, lệnh báo lỗi và gói vẫn ở bản cũ. Cài bằng chép thư mục (`kb`, `flow`, `design`): chạy lại `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi. Sau đó làm mục 6. Quay lại: cài lại zip 2.3.1 theo cùng cách.

Kết quả kiểm có thể khác bản cũ:

| Chỗ | Thay đổi | Cách xử lý |
|---|---|---|
| `design:report`, `report_check.py` | Luật mới H13–H17: phần bắt buộc theo loại báo cáo, ký hiệu không kèm chữ, class ngoài bộ class, `style` viết tay, lý do miễn trừ quá ngắn. Báo cáo HTML làm bằng 2.3.1 có thể ra `FAIL` | Sửa theo bảng của `quality-gates.md`; luật tầng 2 được miễn trừ có lý do (ít nhất 10 ký tự) trong `<meta name="report-check-waive">`; tầng 1 không miễn trừ được. Thiếu khối meta chỉ là `CHECK` |
| `design:web` | Cổng kiểm có mã và tầng: W1–W8, E1–E6, L1–L6; tên cũ "Effects gate n" / "Landing gate n" vẫn dùng được đến 2.5.0 | Báo cáo bàn giao ghi mã cổng và dòng `Waived: <mã>: <lý do>` |
| `review:design`, `review:code`, `code:debug` | Mục "Not reviewed, with reason"; phát hiện không trích nguồn bị bỏ | Tiêu đề cũ "NOT CHECKED" vẫn nhận, kèm `CHECK`, đến bản sau |
| `writing-style`, `fact_check.py --mode summary` | Kiểm thêm tên file và trích dẫn | Dòng `ADDED` mới: sửa hoặc ghi vào phần cần xác nhận |

## Đường lên 2.3

Mỗi bản cũ có một đường riêng; mọi đường đều kết thúc bằng doctor. Từng bước, cách quay lại và ý nghĩa các dòng doctor nằm ở các mục dưới.

<!-- diagram made by diagram.py from h3-upgrade.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Từ bản đang dùng lên 2.3"
---
flowchart TD
    q{"Đang dùng bản nào?"}
    v1["Bản 1 (tên q-…)<br/>• migrate.py, chạy thử<br/>• --apply, --drop-redirects"]
    vdir["2.0 / 2.1 / 2.2.0 chép thư mục<br/>• install.py --apply"]
    vplug["Cài bằng plugin<br/>• /plugin marketplace update<br/>• /plugin update"]
    doc["doctor.py --root ."]
    ok{"doctor: OK?"}
    done(["Xong"])
    warn["Đọc dòng WARN, xem mục 6"]
    q --> v1
    q --> vdir
    q --> vplug
    v1 --> doc
    vdir --> doc
    vplug --> doc
    doc --> ok
    ok -->|"có"| done
    ok -->|"không"| warn
```

Bảng tên cũ → mới của bản 1 nằm ở `shared/rename-map.json`.

**Tên skill đổi ở 2.3.** Từ 2.3, tên skill ngắn hơn và đồng dạng `<gói>:<skill>`. Tên cũ không còn gọi được và không có skill chuyển hướng; doctor (dòng `rename`) liệt kê tên cũ còn dùng trong dự án. Bảng tên cũ → mới ở mục "Luật tương thích" (cuối trang) lấy từ các dòng `"since": "2.3.0"` của `shared/rename-map.json`; thư mục là tên khi cài kiểu chép thư mục.

## 1. Bạn đang dùng bản nào

Cách nhanh nhất là chạy doctor của bản mới (mục 6): các dòng `dup` và `install` nói dự án đang có gì. Hoặc xem bảng sau.

| Dấu hiệu trong dự án | Bản đang dùng | Làm theo |
|---|---|---|
| `.claude/skills/` có thư mục tên `q-…` (ví dụ `q-wf-card`, `q-kb-search`); `.claude/hooks/` có `stylewatch.py`, `turnlog.py` hoặc `kbwatch.py` | Bản 1 (các bundle `…-skill-bundle`) | Mục 2 |
| `<thư mục trạng thái>/install-record.json` ghi `"version": "2.0.…"`, `"2.1.…"` hoặc `"2.2.0"` | 2.0, 2.1, 2.2.0 cài bằng chép thư mục | Mục 3 |
| `/plugin` liệt kê `kb@ai-skills`, `flow@ai-skills`… | 2.0, 2.1, 2.2.0 cài bằng plugin | Mục 4 |
| Cùng một gói vừa có thư mục skill trong `.claude/skills/` vừa được bật dạng plugin | Lẫn hai đường | Mục 5 |

| Gói | Thư mục trạng thái |
|---|---|
| `kb` | `.qkb/` |
| `flow` | `.workflow/` |
| `design` | `.design/` (bản 1: `.webdesign/`, `migrate.py` chuyển giúp) |
| `writing-style`, `review`, `code` | không có (không cài bằng bộ cài thư mục) |

## 2. Từ bản 1

1. Giải nén zip bản mới.
2. Với từng gói `kb`, `flow`, `writing-style`, `design`, trong thư mục gói đó chạy `python setup/migrate.py --target <thư mục dự án>`. Lệnh này chỉ in kế hoạch. Đọc kế hoạch, rồi chạy lại với `--apply`.
   - `migrate.py` gỡ thư mục skill cũ, file hook cũ trong `.claude/hooks/`, dòng hook và quyền cũ trong `.claude/settings.json`, đổi dấu khối trong `CLAUDE.md` và chuyển `.webdesign/` sang `.design/`. File bạn đã sửa được giữ nguyên và ghi vào mục "For you to do" của `<thư mục trạng thái>/MIGRATE-REPORT.md`.
   - `kb`, `flow`, `design`: `migrate.py` tự cài bản mới bằng `setup/install.py`.
   - `writing-style`: gói chưa có bộ cài thư mục, nên sau bước này dự án chưa có skill `writing-style`. Cài plugin `/plugin install writing-style@ai-skills` (báo cáo migrate nhắc bước này), hoặc chép hai thư mục `skills/check/` và `skills/digest/` của gói vào `.claude/skills/`.
3. Bỏ skill chuyển hướng. Bước 2 để lại một skill chuyển hướng dưới mỗi tên cũ (ví dụ `/q-wf-card` chỉ sang `/flow-card`), giữ đến bản 3.0.0. Muốn dự án chỉ còn tên mới, chạy cho từng gói `python setup/migrate.py --target <thư mục dự án> --drop-redirects`, rồi thêm `--apply`.
4. Cài `review` và `code`: hai gói này chỉ có dạng plugin, `/plugin install review@ai-skills` và `/plugin install code@ai-skills`.

Hoàn tác: `python setup/migrate.py --target <thư mục dự án> --rollback <mốc>`. Mốc được in ở cuối mỗi lần chạy `--apply` và ghi trong `MIGRATE-REPORT.md`.

## 3. Từ 2.0, 2.1, 2.2.0 cài bằng chép thư mục

1. Giải nén zip bản mới. Không cần gỡ bản cũ trước.
2. Với `kb`, `flow`, `design`, trong thư mục gói chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), rồi thêm `--apply`. Bộ cài so từng file với bản ghi cài `<thư mục trạng thái>/install-record.json`:
   - file chưa sửa được thay bằng bản mới;
   - file mà bản mới không còn dùng, nếu bạn chưa sửa, thì bị gỡ (ví dụ các script `.ps1` của `flow` 2.0);
   - file bạn đã sửa được giữ nguyên, bản mới của nó nằm ở `<thư mục trạng thái>/pending/` để bạn tự gộp.
3. `writing-style`: xóa hai thư mục cũ `.claude/skills/writing-style/` và `.claude/skills/digest/`, rồi chép `skills/check/` của gói mới thành `.claude/skills/writing-style-check/` (sửa dòng `name:` trong `SKILL.md` thành `writing-style-check`) và `skills/digest/` thành `.claude/skills/digest/`; `install-all.cmd` của gói portable làm đúng việc này. Chép đè mà không xóa trước thì file bản cũ có thể còn sót.
4. `review`, `code`: cài bằng plugin như bước 4 của mục 2.

Trước khi ghi, bộ cài sao lưu vào `<thư mục trạng thái>/backup/<mốc>/`. Hoàn tác bằng `--rollback <mốc>`; `--list-backups` liệt kê các mốc. Máy Windows không có Python: dùng `install-all.cmd --target <thư mục dự án>` của gói portable, chạy thử trước, thêm `--apply` để ghi.

## 4. Từ 2.0, 2.1, 2.2.0 cài bằng plugin

1. Lấy bản mới cho marketplace. Marketplace từ GitHub: `claude plugin marketplace update ai-skills`. Marketplace là thư mục trên máy: giải nén zip mới đè lên thư mục đó, rồi chạy cùng lệnh.
2. Cập nhật từng gói: `claude plugin update <gói>@ai-skills` (ví dụ `claude plugin update kb@ai-skills`), rồi mở phiên mới. Lệnh in "restart required": gói mới chỉ có hiệu lực ở phiên mở sau đó.
3. Thiếu `review` hoặc `code` thì cài thêm: `/plugin install review@ai-skills`, `/plugin install code@ai-skills`.

Hai lệnh ở bước 1 và 2 lấy từ `claude plugin --help` của Claude Code; chưa thử trên bản Claude Code của nhóm, nhất là trường hợp marketplace là thư mục trên máy bị chép đè. Nếu gói không lên bản mới, gỡ rồi cài lại gói: `claude plugin uninstall <gói>@ai-skills`, rồi `claude plugin install <gói>@ai-skills`.

Từ 2.2.1, plugin `writing-style` tự đăng ký hook nhắc sau khi ghi file (README của gói, mục Hook). Nếu `.claude/settings.json` của dự án vẫn còn dòng chạy `stylewatch.py` (bản 1) hoặc `style_remind.py` thì lời nhắc hiện hai lần; doctor báo trường hợp này ở dòng `dup` D3 hoặc D4.

## 5. Lẫn hai đường

Một gói vừa cài bằng chép thư mục vừa bật dạng plugin thì mỗi skill của gói được nạp hai lần. Giữ một đường:

- Giữ plugin: trong thư mục gói chạy `python setup/install.py --target <thư mục dự án> --uninstall` (chạy thử), rồi thêm `--apply`. Với `writing-style`: xóa `.claude/skills/writing-style-check/` (trước 2.3: `.claude/skills/writing-style/`) và `.claude/skills/digest/`.
- Giữ thư mục: `/plugin uninstall <gói>@ai-skills`.

## 6. Sau khi nâng

1. Chạy doctor ở gốc dự án: `python -I -B <thư mục gói>/lib/aiskills/doctor.py --root .`. Doctor có trong 4 gói có thư mục `lib/` (`kb`, `flow`, `writing-style`, `design`); `review` và `code` không có, nên chạy doctor từ một trong 4 gói này. Doctor chỉ đọc, không sửa gì. Dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.
2. Đọc các dòng `WARN` và `FAIL`:
   - `install … is older than the plugin`: bản cài trong dự án cũ hơn gói; chạy lại `setup/install.py` (chạy thử rồi `--apply`).
   - `copies … copied from an older plugin version`: script đã chép vào dự án là bản cũ; chạy lại bộ cài như trên.
   - `install … file(s) missing`: file đã cài bị xóa; chạy lại bộ cài.
   - `no-python`: hook không tìm thấy Python 3.8 trở lên; cài Python hoặc đặt `AI_SKILLS_PYTHON`, rồi xóa file đánh dấu mà dòng đó nêu.
3. Đọc các dòng `dup`. Dự án đã nâng đúng thì chỉ có một dòng `OK dup no skill or hook installed twice`.

   | Dòng | Nghĩa | Cách sửa (dòng `dup` có in lệnh) |
   |---|---|---|
   | D1 | Còn skill bản 1 dưới tên cũ, không phải skill chuyển hướng | Mục 2, bước 2 |
   | D2 | Một gói vừa cài thư mục vừa bật plugin | Mục 5 |
   | D3 | Còn file hook bản 1 trong `.claude/hooks/`, hoặc dòng trong file settings còn chạy hook đó | Mục 2, bước 2; hoặc xóa dòng đó trong file settings |
   | D4 | Hook của một gói đang bật dạng plugin còn được đăng ký thêm trong file settings, nên chạy hai lần | Xóa dòng đó trong file settings |
   | `INFO` … redirect skill(s) | Còn skill chuyển hướng dưới tên cũ; cố ý, giữ đến 3.0.0 | Mục 2, bước 3, nếu muốn bỏ |

4. Dòng `INFO couple` cho biết gói nào đang dùng được gói nào trong dự án này (ví dụ `flow:card -> writing-style: in effect`), và khi thiếu gói kia thì skill tự làm phần tối thiểu ra sao. Đây chỉ là thông tin; mỗi gói vẫn chạy một mình.
5. Mở phiên mới, gõ `/` và kiểm đủ skill của 6 gói, rồi làm mục "Kiểm đã chạy" trong README của từng gói.

Các đường ở mục 2 và 3 có test tự động `tools/tests/test_upgrade_paths.py` (U1–U5) và đã chạy thử một lần trên bản sao từ các bản phát hành 1, 2.0.0, 2.1.0, 2.2.0: sau khi nâng, doctor in `doctor: OK` và không có dòng `dup` nào khác dòng OK.

## Luật tương thích

- Bản MINOR không đổi tên gói, không bỏ khóa cấu hình. Khóa mới luôn có giá trị mặc định.
- Ngoại lệ có chủ ý ở 2.3: đổi tên 9 skill, không giữ skill chuyển hướng ở tên cũ; tên cũ hết gọi được ngay sau khi nâng. Mỗi tên đổi có một dòng trong `shared/rename-map.json` (`"since": "2.3.0"`), và doctor in bảng tên cũ → mới khi dự án còn dùng tên cũ (dòng `rename`).

  | Tên cũ (2.0–2.2) | Tên 2.3 | Thư mục khi cài bằng chép thư mục |
  |---|---|---|
  | `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | không đổi (`kb-search`, `kb-update`, `kb-request`) |
  | `kb:kb-engine` | `kb:index` | `kb-engine` → `kb-index` |
  | `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | không đổi |
  | `writing-style:writing-style` (chế độ Check) | `writing-style:check` (chế độ `audit`) | `writing-style` → `writing-style-check` |
  | `code:tool` | `code:script` | (chỉ cài bằng plugin) |

- Ngoài ngoại lệ trên, bỏ hoặc đổi tên một thứ đi qua hai bước: báo trước ở một bản MINOR (CHANGELOG của gói và bảng tên `shared/rename-map.json`, cột `remove_in`), rồi mới gỡ ở bản MAJOR. Bản MAJOR có mục Migration trong CHANGELOG.
- `rename-map.json` chỉ thêm dòng, không sửa hay xóa dòng cũ. Một tên đi qua nhiều lần đổi thì nối thành chuỗi: skill chuyển hướng `q-…` của bản 1 do `migrate.py` tạo trỏ thẳng tới tên cuối (từ 3.0.1: `q-kb-search` → `/q-kb:search`, cài bằng chép thư mục `/kb-search`), còn đến bản ghi ở `remove_in`.
- File cấu hình cũ đọc được như cũ, không cần sửa.
