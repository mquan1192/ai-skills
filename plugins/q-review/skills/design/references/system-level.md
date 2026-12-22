# System-level checks for a high-level design

Used in step 6 of `SKILL.md`, next to [review-checklist.md](review-checklist.md), when the document is a high-level design (基本設計書, BD, architecture document). For a detailed design use only the lines its upstream documents name.

Go through the list even when the requirements are silent. A silent item that the function clearly needs is a MISSING INFORMATION finding with one question; never write a target of your own. An item the function does not need is "n/a", not a finding.

## Topics

| Topic | Check |
|---|---|
| Context | Every outside system, user role and data feed has a line: direction, owner, protocol, volume |
| Quality targets | Each target has a situation, a trigger and a number a test can measure. Walk the names once: functional suitability, performance efficiency, compatibility, interaction capability, reliability, security, maintainability, flexibility, safety |
| Data | Keys and relations; who creates, reads, updates and deletes each table; history; retention and deletion; growth per year |
| Migration | Source-to-target mapping, rule for bad old data, rehearsal, check of counts and totals, cut-over time, way back |
| Release | Order of deployment; old and new version running together; schema change the old code can live with; rollback step |
| Operations | Start and stop; scheduled jobs with order, time limit and rerun rule; monitoring and alerts with the person who acts; log retention; backup and a tested restore (allowed data loss, allowed downtime) |
| Security | Roles against functions as a table; where login and permission are checked; secrets; personal data: where stored, masked, logged; audit trail |
| Failure | For each outside system: what the user sees when it is down, slow, or answers twice |
| Test | Each requirement names how it will be checked; test data; test environment; what cannot be tested before release |
| Decisions | A decision that is hard to undo has the options considered, the reason and the consequences, good and bad. No reason given: a question, not a finding against the choice |
| Risks | Known risks and open items with an owner and a date |

Threat model or security requirements in depth: `/q-review:security`, only when the user wants it.

## Usual sections of Japanese design documents

This table is common practice, not a quote from a standard: section names differ by company, and the project's template wins. Use it to map a section to a viewpoint and to avoid reporting a section as missing when it only has another name.

| 日本語 | Tiếng Việt | Check with |
|---|---|---|
| 機能一覧, 業務フロー | Danh sách chức năng, luồng nghiệp vụ | completeness, business logic |
| 画面一覧, 画面遷移図, 画面項目定義 | Danh sách màn hình, chuyển màn hình, mục trên màn hình | completeness, validation, diagram vs text |
| 帳票定義 | Mẫu in, báo biểu | completeness: item source, format, page break, zero rows |
| テーブル定義書, ER図, CRUD図 | Định nghĩa bảng, ER, CRUD | SQL / transaction; Data |
| 外部インターフェース仕様 | Giao tiếp với hệ thống ngoài | interface; Context |
| バッチ処理定義, ジョブフロー | Xử lý theo lô, luồng job | exception; Operations |
| メッセージ一覧, コード定義 | Danh sách thông báo, bảng mã | consistency: every ID used and defined |
| 非機能要件 (可用性, 性能・拡張性, 運用・保守性, 移行性, セキュリティ, システム環境・エコロジー) | Yêu cầu phi chức năng | non-functional; Quality targets, Migration, Operations, Security |
| 処理詳細, IPO, 状態遷移表 | Xử lý chi tiết, bảng trạng thái | business logic: every state and event pair has a cell |
| 改版履歴 | Lịch sử sửa đổi | document form |

## Where this comes from

- Topics: ideas from the arc42 template (context, deployment, cross-cutting concepts, decisions, quality scenarios, risks) and from the MADR template (options, reason, consequences), in this plugin's own words.
- The nine quality names follow ISO/IEC 25010:2023 and the six 非機能要件 groups follow the grade table of IPA (非機能要求グレード). Both lists were not checked against the original: do not cite them as a quote.
