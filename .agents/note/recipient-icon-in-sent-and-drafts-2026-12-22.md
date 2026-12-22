# Sent 与 Drafts 收件人名字前显示图标

- 日期：2026-12-22
- 类型：功能

## 背景

Sent 与 Drafts 的邮件行显示收件人而不是发件人，用户要求用图标标明这一列是“收件人”，而不是保留文字前缀。

## 决策

- 在所有显示收件人的列表行（Sent、Drafts 消息行、本机草稿行和发件箱收件人行）名字前放一个小箭头图标 `recipient-icon`；其他文件夹显示发件人时不放图标。
- 图标与名字同一行、在名字左侧，颜色用次要文字色。

## 方案

- `catmail-gui/src/mailbox/list/rows.rs`：消息行在 `shows_recipients` 为真时插入 `ArrowRight` 图标，草稿行和发件箱行同样插入；`tests/rows.rs` 与 `tests/drafts.rs` 断言 Sent/Drafts 有图标、Inbox 没有。
