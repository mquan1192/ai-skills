Tiếng Việt · [English](README.en.md)

# gsap: viết hoạt hình web bằng GSAP, có kiểm bằng máy

Gói `q-motion` · có từ phiên bản 3.1.0 · chỉ chạy khi người dùng gõ `/q-motion:gsap` · chạy như nhau ở `solo` và `team`

## 1. Skill làm gì, khi nào dùng

`gsap` hướng dẫn Claude viết hoạt hình bằng GSAP cho HTML / JS thuần và React: tween, timeline, ScrollTrigger, easing, xử lý
giảm chuyển động, dọn dẹp khi gỡ component, hiệu năng (chỉ transform và opacity). Quyết định có nên làm hiệu ứng hay
không thuộc `q-design:web`; hiệu ứng CSS đơn giản không cần GSAP.

**Dùng khi** cần chuỗi hoạt hình phối hợp, cảnh cuộn trang, hoặc soát một file hoạt hình có sẵn. Ví dụ (từ
`evals/gsap.triggers.json`):

- "Viết hoạt hình xuất hiện lần lượt cho danh sách thẻ bằng GSAP timeline, có xử lý giảm chuyển động."
- "Add a ScrollTrigger reveal to each section of this landing page."
- "GSAPでReactコンポーネントのフェードインを実装して、アンマウント時に片付けてください。"

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-motion@qkit`) | `/q-motion:gsap write \| scroll \| react \| audit [file]` |

## 2. Cách hoạt động

1. Đọc dự án: framework, cách cài gsap, token chuyển động, quy tắc thiết kế đang dùng.
2. Viết phần nhỏ nhất: tween trước, timeline sau, cảnh cuộn sau cùng; chỉ animate transform và opacity.
3. Luôn thêm hai phần an toàn: `gsap.matchMedia` cho giảm chuyển động và dọn dẹp (`revert` / `kill`).
4. Chạy `q motion gsap-lint`, sửa mọi FAIL, xem từng CHECK, rồi bàn giao kèm phần chưa đo.

gsap luôn lấy từ gói đã cài trong dự án; skill không dùng CDN, `@latest` hay cài qua mạng. Thư viện GSAP có giấy phép riêng
(https://gsap.com/standard-license), không phải MIT; bộ này không kèm mã của GSAP. Một hiệu ứng hiện dần hay thanh tiến độ khi
cuộn thì ưu tiên làm bằng CSS.

## 3. Kiểm bằng máy

`q motion gsap-lint` (không mạng, không ghi file) kiểm 8 luật G01–G08: animate thuộc tính bố
cục, thiếu xử lý giảm chuyển động, ScrollTrigger chưa đăng ký, effect React không dọn dẹp, tải gsap từ CDN hoặc
`@latest`, lặp vô hạn không dừng được, thời lượng quá 2 giây, `markers: true` còn sót. Mã thoát 1 khi có FAIL. Bảng luật:
`references/lint-rules.md`.

## 4. Kiểm thử

Các file này kiểm bản Python trước đây của lint và phần chữ của skill.

- `python -I -B tests/test_gsap.py`: frontmatter, file tham chiếu, từng luật nổ trên mẫu xấu và im trên mẫu tốt; thử nhanh
  với gsap trong `node_modules` nếu có Node (bỏ qua nếu không có).
- `python -I -B tests/red_proof_gsap_lint.py`: 10 bản đột biến của script, mỗi bản phải làm test FAIL.
