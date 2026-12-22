# 所有邮件文件夹始终显示未读计数

- 日期：2026-12-22
- 类型：功能

## 背景

此前只有 Inbox 文件夹始终显示未读数，其他文件夹（例如 Trash、Junk、自定义文件夹）只在选中或悬停时显示，用户看到 Trash 中有未读邮件却在 All Inboxes 视图看不到侧栏计数。

## 决策

- 所有邮件文件夹行只要有未读邮件，就始终显示未读数，不再要求选中或悬停；未读为 0 时照旧隐藏。
- 账户文件夹与统一/分组文件夹的 `Item.always_count` 都设为 true；Inbox 根行、分组标题和账户标题仍不显示计数。
- Drafts 与 Outbox 的计数分别是草稿数和待发条目数，不是未读数，保持原行为（选中或悬停时显示）。

## 方案

- `crates/catmail-frontend/src/mailbox/sidebar.rs`：`unified_item` 和 `folder_item` 对所有邮件文件夹设置 `always_count = true`，更新 `Item::always_count` 注释并补充单测断言（Projects 与统一 Trash）。
- `crates/catmail-gui/src/tests/folders.rs`：新增 `unread_counts_stay_visible_for_all_folder_rows`，验证 Trash 中有一封未读时，即使选中 Inbox、没有悬停，Inbox 的 3 和 Trash 的 1 两个计数都在侧栏可见。
- 更新 `docs/architecture/gui.md` 的未读数说明。
