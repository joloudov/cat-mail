# Sent 与 Drafts 的头像取收件人

- 日期：2026-12-22
- 类型：功能

## 背景

Sent 与 Drafts 的邮件行第一行显示收件人名字，但左侧圆形头像（favicon/首字/颜色）仍按发件人计算；用户要求“кому”对应的图标也显示收件人。最初误加的小箭头图标已移除。

## 决策

- Sent 与 Drafts 的消息行头像、本地草稿行头像都取第一个收件人（`to` 为空时回退 `cc`，本机草稿取 `DraftSummary::recipients()` 第一个），favicon 域名、首字、颜色都基于该地址；其他文件夹仍取发件人。
- 不再使用额外的小箭头图标，避免重复表达。

## 方案

- `catmail-frontend/src/mailbox/list/mod.rs`：新增 `address_domain(&Address)`，`sender_domain` 复用它。
- `catmail-gui/src/mailbox/list/rows.rs`：`avatar_person` 按 `Rows::shows_recipients()` 选收件人或发件人；消息行与草稿行都渲染收件人头像，草稿行补齐头像布局。
- `catmail-gui/src/tests/rows.rs` 与 `tests/drafts.rs` 断言 Sent/Drafts 头像首字是收件人的 `B`、不是发件人的 `A`；同步更新 `docs/architecture/gui.md`。
