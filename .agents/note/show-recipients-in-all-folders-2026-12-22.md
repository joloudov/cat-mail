# 所有邮件行第一行显示收件人

- 日期：2026-12-22
- 类型：功能

## 背景

之前只在 Drafts 里把服务器草稿行的第一行改成“To …”收件人；用户要求所有文件夹/分组/统一视图/搜索结果里也都显示
“кому”（收件人），而不是“от кого”（发件人）。

## 决策

- 所有 `Row::Message` 的第一行统一用 `list::message_recipients`：按 `To`、`Cc` 显示名字并加 “To ” 前缀，为空时显示
  `No recipients`；本机草稿行原本就显示收件人。头像仍按发件人取 favicon/首字。
- 读屏的 `list::message_label` 也把收件人作为第一项，保持界面与辅助信息一致。
- 行左侧未读竖条仍按第一行文字（现在是收件人名字）的顶部对齐。

## 方案

- `crates/catmail-frontend/src/mailbox/list/mod.rs`：`server_draft_recipients` 改为通用的 `message_recipients`，
  更新单测和 `message_label`。
- `crates/catmail-gui/src/mailbox/list/rows.rs`：去掉按来源区分 Drafts 的分支，所有邮件行第一行都用
  `message_recipients`；删除不再需要的 `Rows::is_drafts` 和 `Source` 导入。
- `crates/catmail-gui/src/tests/rows.rs`：竖条对齐测试改用第一行收件人文字；原有 Drafts 测试继续验证收件人显示。
- `docs/architecture/gui.md`：更新邮件行说明。
