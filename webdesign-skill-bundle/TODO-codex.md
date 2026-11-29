# TODO — việc còn lại cho gói thiết kế web (1.2.1)

Bản 1.2.1 đã theo chuẩn repo (cấu trúc, bộ cài, MANIFEST, test, README, bỏ thông tin riêng). Các việc dưới đây chưa làm; làm xong việc nào thì xóa dòng đó, chạy lại `python -B tools/make_manifest.py <bản>` và các test trong README.

1. **Test của `ui_lint.py`**: CHANGELOG 1.2.0 ghi 67 test (`tests/test_ui_lint.py`, `tests/UiLint.Tests.ps1`) nhưng zip gốc không có. Khi có bản gốc: chép vào `tests/`, sửa đường dẫn sang `skills/q-webdesign/scripts/ui_lint.py`, chạy bằng `python -B`.
2. **Mã bằng chứng nội bộ**: `tokens/*.json` còn khóa `"evidence": "M-07, ..."`, `references/effects-catalog.md` và `references/source-findings.md` còn đường dẫn trong gói Research (không công khai). Cân nhắc đổi thành mô tả ngắn hoặc bỏ, giữ nhãn OBSERVED / PROPOSED.
3. **Test PowerShell** cho đủ bộ như các gói khác (`tests/install.Tests.ps1`, `evals/structure.Tests.ps1`): chưa có; máy cloud không có PowerShell 7.
4. **Demo**: gói Demo 1.2.0 (`index.html` + bản inline của `examples/`) chưa đưa vào. Nếu cần, thêm `demo/` ngoài thư mục skill (không cài vào dự án).
5. **Kiểm thật chưa chạy**: gọi skill qua Claude Code thật (`/q-webdesign`), bộ cài trên Windows / macOS gốc, `--personal` trên máy có `~/.claude` thật.
6. **Giấy phép**: kiểm lại giấy phép UI-UX-Pro-Max, Impeccable, font trong `style-directions.md` và trang licence của các demo nguồn trước khi chép nguyên văn bất kỳ đoạn nào.
