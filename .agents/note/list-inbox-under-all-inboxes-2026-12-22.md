# All Inboxes 下也显式列出 Inbox 文件夹

- 日期：2026-12-22
- 类型：修复

## 背景

自定义分组下已经显式列出 Inbox 文件夹，但 All Inboxes 展开后仍只有 Drafts、Sent、Archive 等统一文件夹，
没有 Inbox 行，和分组不一致；用户问为什么 All Inboxes 没有 Inbox。

## 决策

- `unified_items` 对 `group = None`（All Inboxes）和 `Some(group)` 一样，先在子项最前面添加
  `UnifiedFolder::Role(FolderRole::Inbox)` 的统一文件夹项：All Inboxes 下是 `Place::Unified(Inbox)`，键
  `unified-role-inbox`；分组下仍是 `Place::GroupUnified`，键带 `group-<id>-`。计数是作用域内各账户 INBOX 未读数
  之和，右键同样有 Mark All as Read，折叠随所属根分组。
- 根行行为不变：All Inboxes 根行仍选中 `Place::Inboxes`，自定义分组根行仍选中 `Place::GroupInboxes`；显式 Inbox
  文件夹提供统一的文件夹入口和悬停/选中计数。

## 方案

- `crates/catmail-frontend/src/mailbox/sidebar.rs`：`unified_items` 无条件先推入 Inbox 项；更新 All Inboxes 与
  路径/角色合并的侧栏模型测试（子项顺序、键、计数）。
- `crates/catmail-gui/src/tests/{groups.rs,folders.rs}`：覆盖 All Inboxes 下的 Inbox 列出、作用域（合并两账户
  Inbox）以及两个 Inbox 行同时存在时选择器按 nth 定位。
- `docs/architecture/gui.md`：更新 All Inboxes/分组子项顺序说明。
