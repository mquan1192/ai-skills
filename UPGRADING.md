Tiếng Việt · [English](UPGRADING.en.md)

# Nâng cấp ai-skills

Trang này chỉ cách lên bản mới nhất từ bản đang dùng, sao cho mỗi skill và mỗi hook chỉ còn một bản trong dự án. Tìm dòng của bạn ở bảng 1, làm theo mục mà dòng đó chỉ, rồi làm mục 6 "Sau khi nâng".

Từ 2.2.0, cả bộ có một số phiên bản chung: mọi gói mang cùng số với bộ (ví dụ `kb` 2.2.1, `flow` 2.2.1). Số này ghi ở `metadata.version` của `.claude-plugin/marketplace.json` và trên tên zip của bản phát hành.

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
- `rename-map.json` chỉ thêm dòng, không sửa hay xóa dòng cũ. Một tên đi qua nhiều lần đổi thì nối thành chuỗi: skill chuyển hướng `q-…` của bản 1 do `migrate.py` tạo trỏ thẳng tới tên cuối (`q-kb-search` → `/kb:search`, cài bằng chép thư mục `/kb-search`), còn đến bản ghi ở `remove_in`.
- File cấu hình cũ đọc được như cũ, không cần sửa.
