# 自定义账户分组下显式列出 Inbox 文件夹

- 日期：2026-12-22
- 类型：修复

## 背景

自定义账户分组的根行本身代表组内收件箱，展开后只列 Drafts、Outbox 和其他统一文件夹，没有名为 Inbox 的文件夹行；
用户看到分组展开后找不到 Inbox，以为遗漏了收件箱。

## 决策

- 只在自定义分组下增加显式的 `Place::GroupUnified { group, folder: UnifiedFolder::Role(Inbox) }` 项，排在
  Drafts/Outbox 和其他统一文件夹之前；点击它得到仅组内账户的 Inbox 列表和未读数。分组根行仍保持原来的
  `Place::GroupInboxes` 行为，All Inboxes 根行本身仍代表收件箱，不额外重复 Inbox 子项。
- 复用已有的统一文件夹解析、计数、图标、`Mark All as Read` 和刷新路径，不新增 `Place`/`Source` 变体。

## 方案

- `crates/catmail-frontend/src/mailbox/sidebar.rs`：`unified_items` 在 `group` 为 `Some` 时先添加
  `UnifiedFolder::Role(FolderRole::Inbox)` 项；更新分组侧栏模型测试，验证组内 Inbox 的键、计数和范围。
- `crates/catmail-gui/src/tests/groups.rs`：无头测试点击分组下的 Inbox，确认只列出组内账户的收件箱邮件。
- `docs/architecture/gui.md`：更新分组目录说明。
