Tiếng Việt · [English](CONTRIBUTING.en.md)

# Hướng dẫn đóng góp

Cảm ơn bạn đã quan tâm đến dự án. Issue và pull request có thể viết bằng tiếng Việt, tiếng Anh hoặc tiếng Nhật.

## Trước khi gửi PR

- Mỗi PR chỉ đổi một plugin.
- Chạy `python -I -B tools/check.py` và đảm bảo kết quả thoát với mã 0.
- Không thêm dependency mới, không gọi mạng, không dùng symlink.
- Không sửa tay các file sinh tự động:
  - `MANIFEST.json`: chạy `tools/build_manifest.py --write`.
  - Các bản sao từ `shared/`: chạy `tools/sync_shared.py --write`.

## Commit message

Dùng Conventional Commits bằng tiếng Anh, với scope là tên plugin, ví dụ `fix(kb): …`.

## Mô tả PR

- Nêu thay đổi gì và vì sao.
- Nêu các kiểm tra đã chạy và kết quả.
- Nếu có dùng công cụ AI, ghi rõ model hoặc công cụ nào, và tách phần "quyết định của con người" khỏi phần "đề xuất của AI".

## Quyền riêng tư

Không đưa tên dự án, công ty hoặc cá nhân thật, tên host nội bộ, IP, đường dẫn tuyệt đối, địa chỉ e-mail hay khóa vào code, ví dụ, test, commit message hoặc ảnh chụp màn hình. Hãy dùng ví dụ trung tính (đơn hàng, kho hàng, example.com).

CI chạy bộ quét quyền riêng tư với các mẫu tích hợp sẵn. Người bảo trì còn quét thêm bằng danh sách từ riêng, nên PR có thể được yêu cầu đổi cách diễn đạt mà không nêu từ cụ thể.

Hãy dùng địa chỉ e-mail noreply của GitHub cho commit.

## Cấu trúc repo

| Thư mục | Nội dung |
|---|---|
| `.claude-plugin/marketplace.json` | Danh sách 6 gói của marketplace `ai-skills` |
| `plugins/<gói>/` | Mỗi gói tự đủ: skill, hook, bảng câu `i18n/`, `setup/`, README, CHANGELOG, `MANIFEST.json` |
| `shared/` | Nguồn duy nhất của phần dùng chung (cấu hình, bảng câu, lõi cài đặt, doctor, trình bao hook, `migrate.py`); `tools/sync_shared.py` chép vào từng gói |
| `tools/` | Công cụ kiểm và đóng gói cho người bảo trì; không nằm trong zip của từng gói |
| `docs/maintainers/` | Hướng dẫn cho người bảo trì: quy trình commit, lớp chặn thông tin riêng, phát hành, chuẩn viết (bắt đầu từ `CLAUDE.md` ở gốc) |
| `docs/guide/` | Trang chi tiết của README gốc: tự động, cài, bên trong, so sánh |
| `docs/img/` | Hình của README gốc và `docs/guide/`: file spec JSON / CSV và bản SVG vẽ từ chúng bằng `q-design:diagram` và `q-design:chart` |
| `UPGRADING.md`, `CHANGELOG.md`, `CONTRIBUTING.md` | Cách nâng cấp từ từng bản cũ; thay đổi của cả bộ theo phiên bản; trang này |

## Kiểm trước khi commit

`python -I -B tools/check.py` chạy mọi bước kiểm dưới đây. Mã thoát khác 0 thì không commit.

| Bước | Kiểm gì |
|---|---|
| `frontmatter` | Tên và mô tả trong `SKILL.md` đúng luật |
| `budget` | Ngân sách ký tự (`tools/budget.json`) |
| `layout` | `marketplace.json`, `plugin.json`, cặp README VI / EN |
| `eol` | Không file văn bản nào có ký tự CR: mọi dòng kết thúc bằng LF (từ 2.2.1) |
| `versions`, `readme`, `tag` | Một số phiên bản cho cả bộ; README gốc ghi đúng số gói, tên gói, phiên bản; tag phát hành |
| `refs` | File và lệnh mà `SKILL.md` nhắc tới có thật |
| `manifest`, `sync-shared` | `MANIFEST.json` và bản chép từ `shared/` khớp file thật |
| `rename-map` | Bảng tên cũ → mới |
| `tests`, `tests:<gói>` | Test của `tools/` và của từng gói |
| `privacy` | Quét từ riêng tư theo danh sách từ của người bảo trì |

## Người bảo trì

Xem `docs/maintainers/WORKFLOW.md` (git hook trong `tools/githooks/`, danh sách từ, các bước phát hành). Người đóng góp bên ngoài không cần cài các hook này.

## Giấy phép

Đóng góp của bạn được cấp phép theo Apache-2.0 (giấy phép nhận vào giống giấy phép phát hành ra).
