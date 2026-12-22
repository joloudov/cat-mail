# Drafts 与 Sent 行第一行显示收件人，其余文件夹显示发件人

- 日期：2026-12-22
- 类型：功能

## 背景

Drafts 里的服务器草稿行原先显示发件人，用户要求改成收件人；随后确认范围：只有 Sent 和 Drafts（含统一/分组视图、
Gmail 的 Sent 标签和全部 Drafts 视图）第一行显示收件人名字，其他文件夹和搜索仍显示发件人；不保留 “To ” 前缀。

## 决策

- `Rows::shows_recipients` 按当前来源判断：`Source::Drafts`、`Source::Unified(Role(Sent))`、
  `Source::GroupUnified { folder: Role(Sent), .. }` 以及角色为 Sent 的普通文件夹为 true；其余为 false。
- 收件人名字由 `list::message_recipients` 给出（`To`、`Cc` 的显示名，无前缀；为空显示 `No recipients`），发件人继续用
  `format::sender`；读屏的 `message_label` 也按同一个布尔选择第一项。发件箱行的收件人也同样不带 “To ” 前缀。
- 行左侧未读竖条对齐第一行文字的顶部（内容区 8 pt 上内边距）。

## 方案

- `crates/catmail-frontend/src/mailbox/list/mod.rs`：`server_draft_recipients` 改名 `message_recipients` 并去掉前缀，
  `message_label` 增加 `recipients: bool` 参数，移除 `list.to_recipients` 文案键（四种语言目录同步删除）。
- `crates/catmail-gui/src/mailbox/list/rows.rs`：新增 `Rows::shows_recipients`，按来源切换第一行显示。
- `crates/catmail-gui/src/tests/rows.rs`：新增 Sent 显示收件人 / Inbox 仍显示发件人的无头测试；`tests/drafts.rs`
  断言 Drafts 行显示收件人名字。
- `docs/architecture/gui.md`：更新邮件行与 Drafts 说明。
