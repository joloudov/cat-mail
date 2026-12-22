# Drafts 列表的服务器草稿显示收件人

- 日期：2026-12-22
- 类型：修复

## 背景

Drafts 列表里本机草稿行已经显示 “To …” 收件人，但服务器 Drafts 文件夹里由其他客户端写的草稿是普通邮件行，
第一行仍显示发件人（通常是账户自己）；用户要求 Drafts 里显示“给谁”而不是“谁发的”。

## 决策

- 列表行根据当前来源识别 Drafts：`Source::Drafts` 下普通邮件行第一行改用收件人（`To` 的名字，`To` 为空回退到
  `Cc`，再空显示 `No recipients`），与 `DraftSummary` 的 `draft_recipients` 保持一致；其他来源仍是发件人。
- 不改数据类型或引擎查询：服务器草稿已是带 `to`/`cc` 的 `MessageSummary`。

## 方案

- `crates/catmail-frontend/src/mailbox/list/mod.rs`：新增 `server_draft_recipients` 并让 `draft_recipients` 复用
  同一个格式化辅助，补前端测试。
- `crates/catmail-gui/src/mailbox/list/rows.rs`：`Rows::is_drafts` 按来源分支渲染行首文本。
- `crates/catmail-gui/src/tests/drafts.rs`：断言服务器草稿行显示 `To bob@example.com`，不再显示发件人名字。
- 文档：`docs/architecture/gui.md`。
