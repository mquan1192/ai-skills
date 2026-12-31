# tools/install - cài và nâng Q Kit trong một dự án

English summary: `q setup` installs Q Kit into one project folder or upgrades it from ai-skills 2.1.0–2.4.0 or Q Kit
3.0.1 / 3.1.0 / 4.0.0 / 4.1.0 / 4.2.0, with the same command on Windows x64 and Linux x64. It needs no Python and no other program. `plan` is a dry run,
`apply` writes after a backup in `<project>/.qkit-backup/<stamp>/`, `rollback --apply` puts every changed path back byte
for byte and moves what the run created into that backup: no file is deleted. A Q Kit installed with the `claude plugin`
command uses `install-cli.ps1` (Windows), then `q setup config` for the q-flow configuration.

Đa số người dùng không cần trang này: cài bằng `/plugin` là đủ (`docs/guide/install.md`). Dùng `q setup` khi muốn cài cho một dự án từ một bản Q Kit nằm trên đĩa, khi nâng bản do bộ cài của 3.x cài, hoặc khi cần chép skill vào dự án cho phiên cloud.

## 1. Chuẩn bị chương trình `q`

Repo và file zip không chứa chương trình. Dựng một lần, chạy ở thư mục gốc của Q Kit:

```bash
sh plugins/q-core/boot/q-boot.sh
```

Windows không có Git Bash:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File plugins\q-core\boot\q-boot.ps1
```

Lệnh này tải đúng một file từ trang Releases, so SHA-256 với `plugins/q-core/boot/SHA256SUMS`, rồi đặt vào `plugins/q-core/bin/`. Máy không ra mạng: tải file ở máy khác, để vào một thư mục, thêm `--from <thư mục>` (PowerShell: `-From <thư mục>`). Chi tiết và các thông báo: `docs/guide/install.md`.

Chỉ có bản cho Windows x64 và Linux x64. Máy khác ở lại 3.1.0.

| File trong thư mục này | Việc |
|---|---|
| `install-cli.ps1` | Nâng bản cài bằng lệnh `claude plugin` (2.1.0–2.4.0, 3.0.1, 3.1.0, 4.0.0, 4.1.0, 4.2.0) lên bản của repo (mục 6); chỉ Windows, PowerShell 7.2+ |

Các bộ cài của 3.x (PowerShell và Python) không còn: `q setup` làm việc của chúng.

## 2. Lệnh

Chạy ở thư mục gốc của Q Kit. Trên Windows dùng `plugins\q-core\bin\q`.

```bash
plugins/q-core/bin/q setup plan --target <thư mục dự án>
```

```bash
plugins/q-core/bin/q setup apply --target <thư mục dự án> --expect <12 ký tự digest plan in ra>
```

```bash
plugins/q-core/bin/q setup rollback --target <thư mục dự án> --apply
```

`q setup` lấy Q Kit ở chính thư mục chứa nó; `--source <thư mục Q Kit>` để đổi. Gọi từ bản plugin mà Claude Code đã cài thì phải có `--source`, nếu không lệnh dừng với dòng `DUNG: …`.

| Lệnh | Việc |
|---|---|
| `plan` | Chạy thử: không ghi gì vào dự án. In một dòng tổng `qkit_setup: PLAN OK - 42 thay doi - 3 khoa bo - digest <12 ký tự> - log <file>`; bảng chi tiết nằm trong file log. Cũng liệt kê các dòng trong file của bạn còn gọi script cũ của 3.x, kèm lệnh mới |
| `apply` | Sao lưu rồi ghi. `--expect <digest>`: từ chối (mã 3) nếu đĩa hoặc tham số khác lúc `plan`. Lỗi giữa chừng thì tự trả lại |
| `rollback` | Mặc định lần cài mới nhất chưa trả lại; `--backup <mốc>` để chọn. Không có `--apply` thì chỉ in việc sẽ làm |
| `backups` | Liệt kê sao lưu trong `<dự án>/.qkit-backup/` |
| `config` | Chỉ chuyển `.workflow/workflow.config.json` lên lược đồ 3 (người cài bằng `claude plugin`); chạy thử, thêm `--apply` để ghi; có sao lưu và `rollback` |
| `plugin kb`, `plugin flow`, `plugin design` | Bộ cài chép thư mục của một gói; `q setup plugin kb --help` để xem tham số |
| `plugin core` | Khối nhắc mở skill Q Kit trong `CLAUDE.md`: `--target`, `--apply`, `--language vi\|en\|ja`, `--uninstall`, `--rollback <mốc>` |
| `migrate` | Xem dự án còn gì của bản 1 (`kb`, `flow`, `write`, `design`); `--drop-redirects` gỡ skill chuyển hướng tên cũ (chạy thử, thêm `--apply` để ghi); `--rollback <mốc>` trả lại lần chuyển do 3.x làm. Không chuyển bản 1: lên ai-skills 2.3.1 trước |
| `env` | In máy này là gì (hệ điều hành, cloud hay máy thường) |
| `fetch` | Lấy chương trình cho hệ khác: `--target windows-x64\|linux-x64\|all`, `--from <thư mục>` khi không ra mạng |

| Tham số (`plan`, `apply`) | Nghĩa |
|---|---|
| `--from auto\|fresh\|2.1.0\|…\|4.2.0` | Bản đang có; `auto` (mặc định) tự nhận |
| `--way plugin\|folder` | Cách cài; mặc định `plugin` khi `--env local`, `folder` khi `--env cloud` hoặc dự án chỉ có bản chép thư mục |
| `--env local\|cloud` | Mặc định `local`. `cloud`: cài kiểu chép thư mục, mọi đường dẫn tương đối với dự án (mục 4) |
| `--enable q-flow,q-video,q-design:extract` | Bật thêm gói (kể cả gói chưa có khóa khi nâng từ 2.x) hoặc skill tắt mặc định |
| `--manager-folder <thư mục>` | Chuyển cho bộ cài của `q-kb`: ở chế độ `team`, thư mục trong dự án nhận skill `kb-update` |
| `--no-claude-md` | Không ghi khối nhắc mở skill Q Kit vào `CLAUDE.md` |
| `--log <file>` | Nơi ghi log của `plan` (mặc định một file tạm) |

| Mã thoát | Nghĩa |
|---|---|
| 0 | Xong, chạy thử OK, hoặc đã ở bản mới |
| 1 | Từ chối, chưa ghi gì (dòng `DUNG: …` nói lý do): bản không hỗ trợ, file lạ, hai cách cài trùng mà chưa có `--way`. Lỗi giữa chừng đã tự trả lại cũng thoát 1 |
| 2 | Tham số sai; dòng lỗi nêu tên tham số |
| 3 | Đĩa đổi sau `plan` (`--expect`) hoặc trong lúc `apply` |
| 5 | Quay lại không khớp SHA-256 bản trước, hoặc còn sót thứ do lần cài tạo |

## 3. Máy đang có gì, bộ cài làm gì

| Máy đang có | Nhận bằng | Cài | Quay lại |
|---|---|---|---|
| Chưa có Q Kit | không có dấu vết nào | Chép mọi gói vào `.claude/qkit/v<bản>/`; gói có tag `optional` chép nhưng tắt; skill `q-design:extract`, `q-design:liquid-glass` không chép trừ khi `--enable` | Thư mục `.claude` do bộ cài tạo, còn rỗng thì bỏ |
| ai-skills 2.1.0–2.4.0 | marketplace `ai-skills` trỏ một thư mục | Khóa `<gói>@ai-skills` đổi sang `q-<gói>@qkit` (đang tắt vẫn tắt); thêm `q-core` và gói mới không `optional`; bỏ marketplace `ai-skills`; đổi tên file trạng thái; thư mục bản cũ để nguyên | `settings.json` và tên file cũ trở lại đúng byte |
| Q Kit 3.0.1 | marketplace `qkit` trỏ `.claude/ai-skills/v3.0.1` có `qkit-install.json` | Khóa `q-<gói>@qkit` giữ; bí danh `v3.0.1-alias` chuyển vào sao lưu; đổi tên file trạng thái; `v3.0.1` để nguyên | `qkit` trỏ lại `v3.0.1` |
| Q Kit 3.1.0 | marketplace `qkit` trỏ `.claude/qkit/v3.1.0` có `qkit-install.json` | Như 3.0.1; không đổi tên nào | `qkit` trỏ lại `v3.1.0` |
| Q Kit 4.0.0 | marketplace `qkit` trỏ `.claude/qkit/v4.0.0` có `qkit-install.json` | Như 3.1.0 | `qkit` trỏ lại `v4.0.0` |
| Q Kit 4.1.0 | marketplace `qkit` trỏ `.claude/qkit/v4.1.0` có `qkit-install.json` | Như 3.1.0 | `qkit` trỏ lại `v4.1.0` |
| Q Kit 4.2.0 | marketplace `qkit` trỏ `.claude/qkit/v4.2.0` có `qkit-install.json` | Như 3.1.0 | `qkit` trỏ lại `v4.2.0` |
| Bản chép thư mục (`<thư mục trạng thái>/install-record.json` của `q-kb`, `q-flow`, `q-design`) | bản ghi cài | `--way folder`: chạy bộ cài thư mục của từng gói (`q setup plugin <gói>`); script Python đã chép được gỡ, có sao lưu | Từng gói được trả lại; sao lưu riêng của gói trong lần cài (`<thư mục trạng thái>/backup/<mốc>`) chuyển vào `.qkit-backup/<mốc>/rolled-back/` |
| Cài bằng lệnh `claude plugin` | khóa gói trong `settings.json` mà không có marketplace trỏ thư mục | Không cài: thoát 1. Dùng `install-cli.ps1`, rồi `q setup config` | - |
| Bản 1, 2.0.x, 3.0.0 | bản ghi hoặc thư mục bản đó | Không cài: thoát 1, chưa ghi gì. Lên ai-skills 2.3.1 trước bằng bộ cài của bản 2.3.1 | - |

Thêm ở mọi đường:

- **Cấu hình `q-flow`**: có `.workflow/workflow.config.json` thì bộ cài chuyển file đó lên lược đồ 3. Khóa bị bỏ ghi trong log kèm giá trị rút gọn; giá trị cũ nằm nguyên trong sao lưu.
- **Dự án con** dùng chung thư mục gói của dự án cha (marketplace trỏ vào `.claude/…` của thư mục cha) được nhận; `plan` in đường dẫn cha. Dự án cha đã lên bản mới thì dự án con dùng chung thư mục đó; chưa thì dự án con có bản chép riêng.
- **Làm mới bản chép thư mục khi cài kiểu plugin**: dự án có bản ghi cài của `q-kb` (`.qkb/`) hoặc `q-flow` (`.workflow/`) thì bộ cài chạy lại phần của gói đó, giữ tùy chọn đã ghi. Script cũ đã chép (`.qkb/engine/`, `.workflow/scripts/`) được gỡ vào sao lưu, bảng model `.workflow/models.json` lên bản mới, không cần bước tay. Gói có skill hoặc hook bị `--way plugin` gỡ thì không chạy lại; `plan` báo `CANH BAO` kèm lệnh chạy tay.
- **`.gitignore`**: dự án có `.git` thì bộ cài thêm dòng `.qkit-backup/`; bản cài cho máy của mình (không có `--env cloud`) chép gói vào dự án nên thêm cả `.claude/qkit/`. `settings.json` khi đó ghi đường dẫn tuyệt đối của máy: `plan` nhắc đừng commit file này. Dùng `--env cloud` mà `.gitignore` đang có `.claude/qkit/` thì `plan` báo `CANH BAO`: bỏ dòng đó.
- File trạng thái đổi tên khi nâng từ 2.x hoặc 3.0.1: `.claude/ai-skills.auto.json` → `.claude/qkit.auto.json`, `.ai-skills.json` → `.qkit.json`. Có cả hai tên: giữ file mới, báo `CANH BAO`.

## 4. Hai cách cài trùng nhau và cloud project

- Dự án có skill hoặc hook chép thư mục (bản ghi cài của `q-kb`, `q-flow`, `q-design`, `q-write`) cùng lúc với plugin `q-core`: mỗi câu nhắc ra hai lần (doctor D6). `plan` in `HAI CACH CAI TRUNG NHAU`; `apply` từ chối (mã 1) cho tới khi có:
  - `--way plugin`: gỡ khỏi `settings.json` đúng các dòng hook mà bản ghi cài liệt kê và còn nguyên như lúc bộ cài ghi; dòng người dùng đã sửa được giữ. Thư mục skill chép được chuyển vào sao lưu.
  - `--way folder`: khóa plugin của các gói cài chép thư mục đặt `false`; bộ cài của từng gói nâng phần chép thư mục.
  - Gợi ý: máy của mình chọn `plugin`; cloud project chọn `folder`.
- `--env cloud`: repo Q Kit phải nằm trong dự án. Bộ cài chép skill của `q-kb`, `q-flow`, `q-design` vào `.claude/skills/` và chép chương trình vào `.claude/qkit/bin/`; marketplace `qkit` trỏ đường dẫn tương đối (ví dụ `./qkit`) và bật `q-core` cùng các gói không có bộ cài thư mục. Không ghi đường dẫn tuyệt đối của máy vào `settings.json`. Phiên cloud không nạp plugin bật trong `.claude/settings.json`, nên `--env cloud --way plugin` bị từ chối. Máy cloud là máy tạm: commit các file đã cài thì phiên sau mới còn.
- Cài trên Windows cho phiên cloud: chạy `plugins\q-core\bin\q setup fetch --target linux-x64` trước, để bản chép có cả chương trình Linux.

## 5. Sau khi cài

Mở lại Claude Code trong thư mục dự án, rồi gõ `/q-core:doctor`. Claude Code nạp gói từ `settings.json` của dự án.

Sau `rollback --apply`: `settings.json` trỏ lại thư mục bản cũ; mở lại Claude Code.

## 6. Nâng bản cài bằng lệnh `claude plugin`

Dùng khi Q Kit 3.0.1, 3.1.0, 4.0.0, 4.1.0, 4.2.0 hoặc ai-skills 2.1.0–2.4.0 được cài bằng `claude plugin marketplace add` và `claude plugin install`, từ thư mục hoặc từ kho git. Từ 3.0.1 đến 4.2.0 cài từ kho git thì hai lệnh là đủ, trên cả Windows và Linux: `claude plugin marketplace update qkit`, rồi `claude plugin update <gói>@qkit` cho `q-core` và từng gói (`UPGRADING.md`); script dưới đây làm thêm sao lưu và quay lại. Từ 2.x lên thẳng, không cần qua 3.0.1. Bản nằm trong `<dự án>\.claude` do bộ cài script cài thì nâng bằng `q setup`; script này tự nhận ra và dừng. Cần PowerShell 7.2 trở lên.

1. Giải nén hoặc clone bản mới vào một thư mục cố định. Nếu bản cũ cài từ thư mục, giữ cả thư mục cũ: rollback cần nó.
2. Chạy thử từ thư mục bản mới. Lệnh chỉ đọc, in gói nào đổi tên và các lệnh sẽ chạy; phải thấy `KET QUA: DRYRUN OK`.

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1
```

3. Đóng Claude Code, rồi nâng. Phải thấy `KET QUA: CAI OK <bản>`.

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1 -Apply
```

4. Chuyển cấu hình `q-flow` lên lược đồ 3 (chạy thử, rồi thêm `--apply`): `plugins\q-core\bin\q setup config --target <dự án>`, sau khi đã dựng chương trình (mục 1).
5. Mở lại Claude Code, gõ `/q-core:doctor`.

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
