[English](README.md) · Tiếng Việt

# Gói skill thiết kế giao diện web

Cho Claude Code một cách làm thống nhất khi thiết kế, rà soát và hoàn thiện giao diện: dashboard, màn hình ứng dụng, landing page, theme sáng / tối, responsive, hiệu ứng kính (glass) và chuyển động. Giữ nguyên design system và logic nghiệp vụ của dự án.

Phiên bản 1.2.1 · Giấy phép: Apache License 2.0; ý tưởng từ tài liệu công khai và các dự án MIT / Apache, xem `THIRD-PARTY-NOTICES.md` · Repo: https://github.com/mquan1192/ai-skills

Đây là một trong bốn gói độc lập của repo ([tổng quan](../README_VN.md)). Có thể cài riêng.

---

## Phần 1. Tóm tắt (cho mọi người)

### Hình dung: một người review thiết kế hiểu quy ước của nhà

Không có hướng dẫn, Claude hay làm ra cùng một kiểu giao diện chung chung: card quá to, blur quá nhiều, chữ mờ ở chế độ tối, chỗ nào cũng có animation. Skill `q-webdesign` cho Claude một quy trình ngắn: đọc dự án trước, chỉ sửa phần được nhờ, rồi kiểm cả hai theme, màn hình nhỏ, bàn phím và chế độ giảm chuyển động trước khi báo xong.

| Bạn nhờ | Claude làm |
|---|---|
| `/q-webdesign audit` bảng đơn hàng | Liệt kê lỗi kèm bằng chứng, chưa sửa code |
| `/q-webdesign design` dashboard sáng / tối | Dùng stack và token của dự án; chỉ dùng token mẫu khi dự án chưa có |
| `/q-webdesign responsive` sửa tràn ngang ở 390 px | Sửa bố cục, giữ thao tác và handler của bảng |
| `/q-webdesign theme` sửa tương phản modal ở chế độ tối | Đo tương phản bằng số, kiểm lại chế độ sáng |

### Cài trong 3 bước

1. Tải `WebDesign-Skill-Bundle_v1.2.1_<ngày>.zip` ở trang [Releases](https://github.com/mquan1192/ai-skills/releases), giải nén ra **ngoài** dự án.
2. Chạy thử (chưa ghi gì): `python install.py --target <thư mục dự án>`. macOS / Linux dùng `python3`; Windows chỉ có launcher thì dùng `py -3`.
3. Cài: `python install.py --target <thư mục dự án> --apply`. Muốn dùng cho mọi dự án trên máy: thay `--target` bằng `--personal`.

Mở phiên Claude Code mới rồi gõ `/q-webdesign`.

---

## Phần 2. Chi tiết

### Cài những gì

| Ở đâu | Gì |
|---|---|
| `.claude/skills/q-webdesign/` (hoặc `~/.claude/skills/q-webdesign/` khi `--personal`) | `SKILL.md`, 24 file tham khảo, 11 pattern, token mẫu, ví dụ, `scripts/ui_lint.py`, `scripts/contrast_gate.py` |
| `.webdesign/` | Bản ghi cài đặt, bản sao lưu, tài liệu này |

Bộ cài không sửa `CLAUDE.md`, `settings.json` hay cấu hình Claude nào; không dùng mạng, không cài gói Python.

### Tùy chọn của bộ cài

| Tùy chọn | Tác dụng |
|---|---|
| `--target <thư mục>` / `--personal` | Skill của dự án, hoặc skill cá nhân trong `CLAUDE_CONFIG_DIR` (mặc định `~/.claude`) |
| `--apply`, `--yes` | Ghi thật; `--yes` bỏ câu hỏi xác nhận khi không có bàn phím |
| `--python <lệnh>` | Lệnh Python ghi vào hướng dẫn chạy script (mặc định: lệnh đầu tiên chạy được trong `python`, `python3`, `py -3`) |
| `--adopt` | Thay skill `q-webdesign` không do gói cài (sao lưu trước) |
| `--uninstall` | Gỡ những gì gói đã cài; file bạn đã sửa được giữ lại |
| `--components skills,docs` | Chỉ cài một phần |

Nâng cấp từ zip 1.2.0: bộ cài cũ chép skill vào `~/.claude/skills/q-webdesign/` mà không có bản ghi. Chạy `python install.py --personal` để xem khác biệt, rồi `--personal --apply --adopt`.

### Python

Python 3.8 trở lên, chỉ thư viện chuẩn. Hai script là tùy chọn: skill vẫn dùng được khi không có Python. Bản Python nào còn được python.org hỗ trợ đều dùng được.

### Chạy test

```bash
python -B tests/test_install.py
python -B tests/test_skill_structure.py
python -B tools/test_scan_terms.py
```

### Giới hạn

Mọi token mẫu, giá trị hover / focus / pressed và giá trị landing đều là đề xuất (PROPOSED), không phải số đo. Chưa thử trên thiết bị thật, chưa đo hiệu năng, chưa audit đầy đủ khả năng tiếp cận. Chi tiết: [LIMITATIONS.md](LIMITATIONS.md).
