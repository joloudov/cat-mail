# Inbox 常显未读计数并随阅读刷新

- 日期：2026-12-22
- 类型：功能

## 背景

侧栏只在选中或悬停文件夹时显示未读数，Inbox（All Inboxes、各组和账户下的 Inbox）在浏览列表时看不到新邮件数。
用户要求 Inbox 的计数始终显示，并且阅读邮件时计数和 Dock/任务栏角标同步减少，全部读完时都隐藏/清除。

## 决策

- **按条目区分**：`Item` 新增 `always_count`，只有 Inbox 类型的条目为 true：统一 Inbox（All Inboxes 和每个自定义
  分组）和账户下的 INBOX 文件夹；根分组标题和账户标题仍不显示计数，其他文件夹保持选中/悬停才显示。计数为 0 时
  依旧隐藏。
- **计数刷新沿用事件链**：打开未读邮件标为已读会更新 `folders.unread_count` 并发出 `MessagesChanged`；侧栏重读
  `overview` 后各 Inbox 计数改变。托盘按 `Refresh::after(..).sidebar` 重新调用 `count_unread_in_inboxes`，并把
  结果交给 `set_badge`；结果为 0 时 `set_badge(0)` 清除应用图标角标，托盘标题也隐藏。未改引擎查询，补 GUI 测试
  验证阅读时引擎未读数和侧栏计数下降。

## 方案

- `crates/catmail-frontend/src/mailbox/sidebar.rs`：`Item::always_count`，在 `unified_item` 和 `folder_item` 标记
  Inbox；前端单测断言 All Inboxes/自定义分组/账户 Inbox 的标记。
- `crates/catmail-gui/src/mailbox/sidebar.rs`：计数可见条件加入 `i.always_count`。
- `crates/catmail-gui/src/tests/groups.rs`：更新分组/计数测试，新增逐封打开邮件时 Inbox 计数 3→2→1→消失的测试，
  并验证 `count_unread_in_inboxes` 同步降到 0。
- `docs/architecture/gui.md`、`background.md`：更新计数显示和角标清除说明。
