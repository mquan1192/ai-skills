# tools/install - cài Q Kit bằng script (Windows, PowerShell 7)

English summary: `install-i3.ps1` installs Q Kit into one project folder: a new machine (`fresh`) or an upgrade from
ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 or Q Kit 3.0.1. Version 1, 2.0.x and 3.0.0 are refused with exit 1: move to
3.0.1 first with the 3.0.1 installer. Old 2.x names are translated, no alias is installed. Since 3.1.0 the install folder is `.claude\qkit\v<version>` and the project state files are renamed from
`ai-skills` to `qkit`. A Q Kit installed with the `claude plugin` command uses `install-cli.ps1` instead. Dry run by
default, `-Apply` writes, every change is backed up first and `rollback-i3.ps1 -Apply` restores the exact bytes.
Messages are in Vietnamese without diacritics. Standard PowerShell only, no network, no file is ever deleted.

## 1. Các file

| File | Việc |
|---|---|
| `install-i3.ps1` | Cài vào `<Target>\.claude\qkit\v<bản>\`, chọn router, đổi tên file trạng thái, sửa `settings.json`; sao lưu trước khi ghi |
| `rollback-i3.ps1` | Trả lại đúng byte từ bản sao lưu; thứ cài thêm được chuyển (không xóa) vào thư mục sao lưu |
| `install-cli.ps1` | Nâng bản cài bằng lệnh `claude plugin` (3.0.1, hoặc thẳng từ 2.1.0–2.4.0) lên bản của repo (mục 6); sao lưu trước, có rollback |
| `i3-lib.ps1` | Hàm dùng chung (đọc bằng dot-source) |
| `sha-3.0.1.txt` | SHA-256 từng file gói của bản 3.0.1: file người dùng đã sửa trong `v3.0.1` được báo `CANH BAO` |

Bản cài lấy theo `version` trong `plugins\q-core\.claude-plugin\plugin.json` của repo chứa script (mặc định `-Source`
là repo đó). Thư mục sao lưu mặc định: `qkit-i3-stash` cạnh thư mục repo (`-Stash` để đổi; nằm ngoài `.claude`).

## 2. Máy đang có gì, script làm gì

| Máy đang có | `-From` | Cài | Rollback |
|---|---|---|---|
| Chưa có Q Kit, ai-skills | `fresh` | Chép mọi gói; gói có tag `optional` chép nhưng tắt; tạo hoặc thêm marketplace `qkit` và khóa `q-<gói>@qkit` | Trả đúng byte; thư mục `.claude` do script tạo, còn rỗng thì bỏ |
| Q Kit 3.0.1 trong `.claude\ai-skills\v3.0.1` (cài bằng script) | `3.0.1` | Chép bản mới vào `.claude\qkit\v<bản>`, gồm gói đang có và gói mới; `qkit` trỏ sang đó; khóa `q-<gói>@qkit` và router giữ nguyên; bỏ tên 2.x (`ai-skills`, khóa `@ai-skills`, `v3.0.1-alias`); đổi tên file trạng thái; `v3.0.1` để nguyên | `qkit` trỏ lại `v3.0.1`; tên 2.x và tên file trạng thái cũ trở lại |
| ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0: marketplace `ai-skills` trỏ một thư mục (zip giải nén, hoặc `.claude\ai-skills\v2.3.1`) | `2.1.0` … `2.4.0` | Chép gói đang có khóa, `q-core` và gói mới; khóa `<gói>@ai-skills` đổi sang `q-<gói>@qkit`, gói đang tắt vẫn tắt; bỏ marketplace `ai-skills`, không tạo bí danh tên cũ; đổi tên file trạng thái; thư mục bản cũ để nguyên | `settings.json` và tên file cũ trở lại đúng byte |
| Version 1, 2.0.x, 3.0.0 | - | Không cài: exit 1, chưa ghi gì. Nâng lên 3.0.1 bằng bộ cài của bản 3.0.1, rồi chạy lại | - |
| Bản chép thư mục (`.claude\skills`, có `install-record.json`) | - | Không cài: exit 1. Dùng `plugins\<gói>\setup\install.py --target <dự án>` (nhận từ 2.1.0) | `install.py --rollback <mốc>` |

`-From auto` (mặc định) tự nhận. Chạy thử in bảng tên skill cũ và mới, ví dụ `/kb:search` -> `/q-kb:search`.

File trạng thái của dự án khi nâng từ 2.x hoặc 3.0.1:

| Tên cũ | Tên mới |
|---|---|
| `.claude\ai-skills.auto.json` | `.claude\qkit.auto.json` |
| `.ai-skills.json` | `.qkit.json` |

Có cả hai tên: script giữ file mới, báo `CANH BAO` và không đụng file cũ. File trong thư mục người dùng không bị đổi tên;
bản mới tự đọc tên cũ khi chưa có file mới.

## 3. Lệnh

```powershell
pwsh -NoProfile -File tools\install\install-i3.ps1 -Target '<thư mục dự án>'
```

```powershell
pwsh -NoProfile -File tools\install\install-i3.ps1 -Target '<thư mục dự án>' -Apply
```

```powershell
pwsh -NoProfile -File tools\install\rollback-i3.ps1 -Target '<thư mục dự án>' -Apply
```

Lệnh đầu chỉ chạy thử, phải in `KET QUA: DRYRUN OK`. Tham số thêm: `-EnableL4` (bật mọi gói `optional` và các skill tắt
mặc định), `-Enable q-video,q-design:extract`, `-Router auto|go|python`, `-SelftestTimeoutMs 10000`.

| Mã thoát | Nghĩa |
|---|---|
| 0 | Xong / chạy thử OK / đã cài |
| 1 | Điều kiện trước không đạt; chưa ghi gì (xem dòng `DUNG: ...`) |
| 2 | Nguồn sai (không phải repo Q Kit, thiếu gói hoặc skill); chưa ghi gì |
| 3 | Lỗi giữa chừng: chạy lệnh rollback script in ra |

## 4. Router Go (3.0.1, thử nghiệm; red proof 24/24)

- Zip `q-core` của bản phát hành có `go/bin/q.exe` (Go 1.27.5, SHA-256 trong `SHA256SUMS.txt` và trong
  `lib/aiskills/gorouter.py`). `hooks/run-hook.sh` cho `q.exe` trả lời hook trước; Python là dự phòng và cho cùng dòng nhắc.
- `q.exe` chỉ chạy sau khi hook đầu tiên kiểm SHA-256 và `q.exe --selftest` (ghi `go/bin/q.exe.ok`). Thiếu `q.exe`, SHA-256
  lạ, selftest hỏng, hoặc `q.exe` thoát khác 0: Python trả lời, không chặn gì.
- Tắt Go: biến môi trường `QKIT_ROUTER=python`, hoặc file `go/bin/q.exe.off`. Script cài ghi `q.exe.off` khi router được
  chọn là `python` (`-Router python`, selftest không đạt, quá giờ); xóa file đó để bật lại.
- `hooks/hooks.json` của q-core không đổi (4 lệnh Python qua `run-hook.sh`).

## 5. Sau khi cài

Chạy trong thư mục dự án, để Claude Code trỏ tên `qkit` sang thư mục mới:

```powershell
claude plugin marketplace add '<Target>\.claude\qkit\v<bản>' --scope project
```

Rồi với từng gói đang bật: nâng từ 3.0.1 thì `claude plugin update <gói>@qkit --scope project`; cài mới hoặc nâng từ 2.x thì
`claude plugin install <gói>@qkit --scope project`. Không dùng `claude plugin marketplace remove qkit`: lệnh đó gỡ gói ở mọi
dự án và xóa dữ liệu của gói. Kiểm: `claude plugin list`, `/q-core:doctor`.
Sau `rollback-i3.ps1 -Apply` về 3.0.1: chạy lại `marketplace add` với `<Target>\.claude\ai-skills\v3.0.1` và `plugin update` như trên.
Router đã chọn ghi ở `<Target>\.claude\qkit\v<bản>\qkit-install.json`, khóa `router`.

## 6. Nâng bản cài bằng lệnh `claude plugin`

Dùng khi Q Kit 3.0.1 hoặc ai-skills 2.1.0–2.4.0 được cài bằng `claude plugin marketplace add` và `claude plugin install`, từ thư mục hoặc từ kho git. Từ 2.x lên thẳng, không cần qua 3.0.1. Bản nằm trong `<dự án>\.claude` do `install-i3.ps1` cài thì nâng bằng `install-i3.ps1`; script này tự nhận ra và dừng. Cần PowerShell 7.2 trở lên.

1. Giải nén hoặc clone bản mới vào một thư mục cố định. Nếu bản cũ cài từ thư mục, giữ cả thư mục cũ: rollback cần nó.
2. Chạy thử từ thư mục bản mới. Lệnh chỉ đọc, in gói nào đổi tên và các lệnh sẽ chạy; phải thấy `KET QUA: DRYRUN OK`.

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1
```

3. Đóng Claude Code, rồi nâng. Phải thấy `KET QUA: CAI OK <bản>`.

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1 -Apply
```

4. Mở lại Claude Code, gõ `/q-core:doctor`.

Muốn quay lại bản cũ:

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1 -Rollback -Apply
```

Script giữ nguyên: gói nào đang bật hoặc tắt, scope (`user`, `project`, `local`), mọi dự án đã cài, tùy chọn và dữ liệu của gói, marketplace khác.

### Nâng từ 2.x khác gì

- Tên đổi: `kb` → `q-kb`, `flow` → `q-flow`, `writing-style` → `q-write`, `design` → `q-design`, `review` → `q-review`, `code` → `q-code`; marketplace `ai-skills` → `qkit`. Sau khi nâng không còn tên cũ.
- Gói `q-core` được cài thêm ở mỗi nơi đang có gói 2.x.
- Script gỡ marketplace cũ rồi cài lại, vì Claude Code không nhận một kho git dưới hai tên. Lệnh gỡ xóa tùy chọn và dữ liệu của gói, nên script sao lưu trước và trả lại dưới tên mới.

**Không tự chạy `claude plugin marketplace update ai-skills` để nâng từ 2.x.** Lệnh báo thành công, nhưng các gói 2.x không nạp được nữa ("not found in marketplace"). Cấu hình và dữ liệu vẫn còn. Đã lỡ chạy thì dùng script này: nó nâng được từ trạng thái đó.

| Tham số | Nghĩa |
|---|---|
| `-ConfigDir` | Thư mục cấu hình Claude Code; mặc định `CLAUDE_CONFIG_DIR`, rồi `~\.claude` |
| `-Stash` | Nơi sao lưu; mặc định `<ConfigDir>\qkit-cli-stash` |
| `-Source` | Thư mục Q Kit bản mới; mặc định là repo chứa script |
| `-UseFolder` | Bản cũ lấy từ kho git: chuyển sang dùng thư mục `-Source`. Không có tham số này thì vẫn dùng kho git đó |

Bản sao lưu gồm `settings.json`, `plugins\known_marketplaces.json`, `plugins\installed_plugins.json` và `.claude\settings*.json` của các dự án có cài Q Kit. Khi nâng từ 2.x hoặc từ kho git, bản sao lưu có thêm dữ liệu gói, bản gói cũ và bản clone. `settings.json` có thể chứa khóa hoặc token: không gửi thư mục sao lưu cho người khác.

Rollback chép lại đúng byte. File nào đã đổi sau lần nâng thì rollback chỉ trả lại các mục của Q Kit và giữ phần đổi đó.

| Mã thoát | Nghĩa |
|---|---|
| 0 | Xong, chạy thử OK, hoặc đã ở bản mới |
| 1 | Điều kiện trước không đạt, chưa ghi gì; xem dòng `DUNG: …` |
| 2 | Thư mục nguồn không phải Q Kit bản mới, chưa ghi gì |
| 3 | Lỗi giữa chừng: chạy lệnh rollback script in ra |

Các trường hợp dừng ở mã 1:

- Đang ở bản 1, 2.0.x hoặc 3.0.0.
- Có cả marketplace `ai-skills` và `qkit`: bỏ một bản trước.
- Không thấy lệnh `claude`.
- Marketplace ghim ở một tag hoặc nhánh: chạy lại với `-UseFolder`.
- Lần nâng trước dừng giữa chừng và chưa trả lại: chạy lệnh rollback script in ra, rồi nâng lại.
- File cấu hình có chú thích `//` hoặc dấu phẩy cuối: sửa cho đúng JSON rồi chạy lại.

Kho git chưa lên bản mới thì script dừng ở mã 3 sau khi đã gỡ bản cũ: chạy lệnh rollback.

Không dùng `claude plugin marketplace remove` bằng tay để nâng: lệnh này xóa luôn tùy chọn và dữ liệu của gói.
