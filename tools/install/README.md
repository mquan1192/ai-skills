# tools/install - cài và nâng Q Kit (Windows, Linux, cloud project)

English summary: `qkit_setup.py` installs Q Kit into one project folder or upgrades it from ai-skills 2.1.0–2.4.0 or Q Kit
3.0.1 / 3.1.0, with the same command on Windows and Linux (Python 3.8+, standard library only, no network). `plan` is a
dry run, `apply` writes after a backup in `<project>/.qkit-backup/<stamp>/`, `rollback --apply` puts every changed path
back byte for byte and moves what the run created into that backup: no file is deleted. A Q Kit installed with the
`claude plugin` command uses `install-cli.ps1` (Windows), then `qkit_setup.py config` for the q-flow configuration.

## 1. Các file

| File | Việc |
|---|---|
| `qkit_setup.py` | Cài mới, nâng, quay lại, liệt kê sao lưu, chuyển cấu hình `q-flow`; một chương trình cho hai hệ điều hành |
| `install-cli.ps1` | Nâng bản cài bằng lệnh `claude plugin` (2.1.0–2.4.0, 3.0.1, 3.1.0) lên bản của repo (mục 6); chỉ Windows, PowerShell 7.2+ |
| `sha-3.0.1.txt`, `sha-3.1.0.txt` | SHA-256 từng file gói của bản phát hành: file người dùng đã sửa trong thư mục bản cũ được báo `CANH BAO` |
| `tests/test_qkit_setup.py`, `tests/red_proof.py` | Test của `qkit_setup.py` và test đỏ (mỗi kiểm quan trọng phải hỏng khi bị gỡ) |

Bốn file PowerShell của 3.1.0 (`install-i3.ps1`, `rollback-i3.ps1`, `i3-lib.ps1`, `upgrade.ps1`) không còn: `qkit_setup.py`
làm việc của cả bốn.

Bản cài lấy theo `version` trong `plugins/q-core/.claude-plugin/plugin.json` của repo chứa script (`--source` để đổi).

## 2. Lệnh

Trên Windows thay `python3` bằng `python` hoặc `py -3`.

```bash
python3 tools/install/qkit_setup.py plan --target <thư mục dự án>
```

```bash
python3 tools/install/qkit_setup.py apply --target <thư mục dự án> --expect <12 ký tự digest plan in ra>
```

```bash
python3 tools/install/qkit_setup.py rollback --target <thư mục dự án> --apply
```

| Lệnh | Việc |
|---|---|
| `plan` | Chạy thử: không ghi gì vào dự án. In một dòng tổng `qkit_setup: PLAN OK - 42 thay doi - 3 khoa bo - digest <12 ký tự> - log <file>`; bảng chi tiết nằm trong file log |
| `apply` | Sao lưu rồi ghi. `--expect <digest>`: từ chối (mã 3) nếu đĩa hoặc tham số khác lúc `plan`. Lỗi giữa chừng thì tự trả lại |
| `rollback` | Mặc định lần cài mới nhất chưa trả lại; `--backup <mốc>` để chọn. Không có `--apply` thì chỉ in việc sẽ làm |
| `backups` | Liệt kê sao lưu trong `<dự án>/.qkit-backup/` |
| `config` | Chỉ chuyển `.workflow/workflow.config.json` lên lược đồ 3 (người cài bằng `claude plugin`); có sao lưu và `rollback` |

| Tham số (`plan`, `apply`) | Nghĩa |
|---|---|
| `--from auto\|fresh\|2.1.0\|…\|3.1.0` | Bản đang có; `auto` (mặc định) tự nhận |
| `--way plugin\|folder` | Cách cài; mặc định `plugin` khi `--env local`, `folder` khi `--env cloud` hoặc dự án chỉ có bản chép thư mục |
| `--env local\|cloud` | `cloud`: cài kiểu chép thư mục, mọi đường dẫn tương đối với dự án (mục 4) |
| `--enable q-flow,q-video,q-design:extract` | Bật thêm gói (kể cả gói chưa có khóa khi nâng từ 2.x) hoặc skill tắt mặc định |
| `--router auto\|go\|python` | Router của `q-core` trên Windows; `auto` chạy `q.exe --selftest` (giới hạn `--selftest-timeout-ms`, mặc định 10000) |
| `--log <file>` | Nơi ghi log của `plan` (mặc định một file tạm) |

| Mã thoát | Nghĩa |
|---|---|
| 0 | Xong, chạy thử OK, hoặc đã ở bản mới |
| 1 | Từ chối, chưa ghi gì (dòng `DUNG: …` nói lý do): bản không hỗ trợ, file lạ, hai cách cài trùng mà chưa có `--way`. Lỗi giữa chừng đã tự trả lại cũng thoát 1 |
| 2 | Tham số sai; dòng lỗi nêu tên tham số |
| 3 | Đĩa đổi sau `plan` (`--expect`) hoặc trong lúc `apply` |
| 5 | Quay lại không khớp SHA-256 bản trước, hoặc còn sót thứ do lần cài tạo (ví dụ sao lưu riêng `<thư mục trạng thái>/backup/<mốc>`) |

## 3. Máy đang có gì, bộ cài làm gì

| Máy đang có | Nhận bằng | Cài | Quay lại |
|---|---|---|---|
| Chưa có Q Kit | không có dấu vết nào | Chép mọi gói vào `.claude/qkit/v<bản>/`; gói có tag `optional` chép nhưng tắt; skill `q-design:extract`, `q-design:liquid-glass` không chép trừ khi `--enable` | Thư mục `.claude` do bộ cài tạo, còn rỗng thì bỏ |
| ai-skills 2.1.0–2.4.0 | marketplace `ai-skills` trỏ một thư mục | Khóa `<gói>@ai-skills` đổi sang `q-<gói>@qkit` (đang tắt vẫn tắt); thêm `q-core` và gói mới không `optional`; bỏ marketplace `ai-skills`; đổi tên file trạng thái; thư mục bản cũ để nguyên | `settings.json` và tên file cũ trở lại đúng byte |
| Q Kit 3.0.1 | marketplace `qkit` trỏ `.claude/ai-skills/v3.0.1` có `qkit-install.json` | Khóa `q-<gói>@qkit` giữ; router `python` của 3.0.1 giữ; bí danh `v3.0.1-alias` chuyển vào sao lưu; đổi tên file trạng thái; `v3.0.1` để nguyên | `qkit` trỏ lại `v3.0.1` |
| Q Kit 3.1.0 | marketplace `qkit` trỏ `.claude/qkit/v3.1.0` có `qkit-install.json` | Như 3.0.1; không đổi tên nào | `qkit` trỏ lại `v3.1.0` |
| Bản chép thư mục (`<thư mục trạng thái>/install-record.json` của `q-kb`, `q-flow`, `q-design`) | bản ghi cài | `--way folder`: chạy `plugins/<gói>/setup/install.py` của repo | Từng gói qua `install.py --rollback <mốc>`; sao lưu riêng của gói trong lần cài (`<thư mục trạng thái>/backup/<mốc>`) chuyển vào `.qkit-backup/<mốc>/rolled-back/` |
| Cài bằng lệnh `claude plugin` | khóa gói trong `settings.json` mà không có marketplace trỏ thư mục | Không cài: thoát 1. Dùng `install-cli.ps1`, rồi `qkit_setup.py config` | - |
| Bản 1, 2.0.x, 3.0.0 | bản ghi hoặc thư mục bản đó | Không cài: thoát 1, chưa ghi gì. Lên 3.0.1 trước bằng bộ cài của bản 3.0.1 | - |

Thêm ở mọi đường:

- **Cấu hình `q-flow`**: có `.workflow/workflow.config.json` thì bộ cài gọi `plugins/q-flow/setup/install.py --migrate-only` để chuyển lên lược đồ 3. Khóa bị bỏ ghi trong log kèm giá trị rút gọn; giá trị cũ nằm nguyên trong sao lưu.
- **Dự án con** dùng chung thư mục gói của dự án cha (marketplace trỏ vào `.claude/…` của thư mục cha) được nhận; `plan` in đường dẫn cha. Dự án cha đã lên bản mới thì dự án con dùng chung thư mục đó; chưa thì dự án con có bản chép riêng.
- **Làm mới bản chép thư mục khi cài kiểu plugin**: dự án có bản ghi cài của `q-kb` (`.qkb/`) hoặc `q-flow` (`.workflow/`) thì bộ cài chạy lại `install.py` của gói đó trong repo, giữ tùy chọn đã ghi (`q-kb` không có skill chép thư mục: `--init-data`). Script đã chép (`.qkb/engine/`, `.workflow/scripts/`) và bảng model `.workflow/models.json` lên bản mới, không cần bước tay. Gói có skill hoặc hook bị `--way plugin` gỡ thì không chạy lại; `plan` báo `CANH BAO` kèm lệnh chạy tay. Quay lại qua `install.py --rollback <mốc>` như dòng bản chép thư mục.
- **`.gitignore`**: dự án có `.git` thì bộ cài thêm dòng `.qkit-backup/`.
- File trạng thái đổi tên khi nâng từ 2.x hoặc 3.0.1: `.claude/ai-skills.auto.json` → `.claude/qkit.auto.json`, `.ai-skills.json` → `.qkit.json`. Có cả hai tên: giữ file mới, báo `CANH BAO`.

## 4. Hai cách cài trùng nhau và cloud project

- Dự án có skill hoặc hook chép thư mục (bản ghi cài của `q-kb`, `q-flow`, `q-design`, `q-write`) cùng lúc với plugin `q-core`: mỗi câu nhắc ra hai lần (doctor D6). `plan` in `HAI CACH CAI TRUNG NHAU`; `apply` từ chối (mã 1) cho tới khi có:
  - `--way plugin`: gỡ khỏi `settings.json` đúng các dòng hook mà bản ghi cài liệt kê và còn nguyên như lúc bộ cài ghi; dòng người dùng đã sửa được giữ. Thư mục skill chép được chuyển vào sao lưu.
  - `--way folder`: khóa plugin của các gói cài chép thư mục đặt `false`; `install.py` của từng gói nâng phần chép thư mục.
  - Gợi ý: máy của mình chọn `plugin`; cloud project chọn `folder`.
- `--env cloud`: repo Q Kit phải nằm trong dự án. Bộ cài chạy `install.py` của `q-kb`, `q-flow` (`--folder`), `q-design`; marketplace `qkit` trỏ đường dẫn tương đối (ví dụ `./qkit`) và bật `q-core` cùng các gói không có bộ cài thư mục. Không ghi đường dẫn tuyệt đối của máy vào `settings.json`. Skill của plugin trong phiên cloud chưa kiểm, nên `--env cloud --way plugin` bị từ chối.

## 5. Sau khi cài

Mở lại Claude Code trong thư mục dự án, rồi gõ `/q-core:doctor`. Claude Code nạp gói từ `settings.json` của dự án. Router đã chọn ghi ở `<dự án>/.claude/qkit/v<bản>/qkit-install.json`, khóa `router`; `python` thì có file `go/bin/q.exe.off` (xóa file đó để bật lại router Go).

Sau `rollback --apply`: `settings.json` trỏ lại thư mục bản cũ; mở lại Claude Code.

## 6. Nâng bản cài bằng lệnh `claude plugin`

Dùng khi Q Kit 3.0.1, 3.1.0 hoặc ai-skills 2.1.0–2.4.0 được cài bằng `claude plugin marketplace add` và `claude plugin install`, từ thư mục hoặc từ kho git. Từ 2.x lên thẳng, không cần qua 3.0.1. Bản nằm trong `<dự án>\.claude` do bộ cài script cài thì nâng bằng `qkit_setup.py`; script này tự nhận ra và dừng. Cần PowerShell 7.2 trở lên.

1. Giải nén hoặc clone bản mới vào một thư mục cố định. Nếu bản cũ cài từ thư mục, giữ cả thư mục cũ: rollback cần nó.
2. Chạy thử từ thư mục bản mới. Lệnh chỉ đọc, in gói nào đổi tên và các lệnh sẽ chạy; phải thấy `KET QUA: DRYRUN OK`.

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1
```

3. Đóng Claude Code, rồi nâng. Phải thấy `KET QUA: CAI OK <bản>`.

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1 -Apply
```

4. Chuyển cấu hình `q-flow` lên lược đồ 3 (chạy thử, rồi thêm `--apply`): `python tools\install\qkit_setup.py config --target <dự án>`.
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
