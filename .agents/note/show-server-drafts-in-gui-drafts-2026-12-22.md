# 在 GUI 的 Drafts 中显示服务器上的其他草稿

- 日期：2026-12-22
- 类型：修复

## 背景

GUI 侧栏的 Drafts 原先只列本机 `drafts` 表的可编辑草稿，而账户服务器 Drafts 文件夹里由其他客户端写入的草稿
（在外层 IMAP 账户上可能有数百封）被完全隐藏，点击 Drafts 时列表看起来是空的。本机 `catmail ls Drafts` 能列出
服务器文件夹，但 GUI 看不到，用户因此认为 Drafts 里没有任何邮件。

## 决策

- **合并本机草稿与服务器上的非副本草稿**：Drafts 列表继续列出可编辑的本机草稿（`Row::Draft`，可打开右侧 Edit /
  Delete 面板），同时列出服务器 Drafts 文件夹中不是本机草稿副本的邮件（`Row::Message`），按时间倒序合并。
- **按服务器位置精确去重**：`drafts` 表已经记录了每个已上传草稿的 `(remote_folder_id, remote_uidvalidity,
  remote_uid)`；`Drafts::server_copy_message_ids` 用这个位置找出对应的 messages 行并排除，因此本机草稿上传的
  副本不会重复显示。未上传或上传中的本机草稿仍只有本机行。
- **计数与列表一致**：`Drafts::visible_count` = 本机可编辑草稿数 + 服务器上非副本的草稿邮件数；`overview` 和
  `MailClient::count_drafts` 都改用它，侧栏 Drafts 的数字与列表里的行数相符（`DraftsChanged` 和同步
  `MessagesChanged` 分别刷新这两种变化）。
- 没有把其他客户端的服务器草稿导入本机 `drafts` 表：那需要转换并取得编辑权，超出这次修复范围；它们先以普通
  邮件行可查看、处理和删除。

## 方案

- `crates/catmail-store/src/drafts.rs`：新增 `Drafts::server_copy_message_ids(account, folder)` 与
  `Drafts::visible_count(account)`。
- `crates/catmail-core/src/client/mod.rs`：新增 `MailClient::list_server_drafts(account)`（取服务器 Drafts 文件夹
  邮件并排除本机副本，使用 `special_folder` 找角色文件夹）。`overview` 与 `count_drafts` 使用 `visible_count`。
- `crates/catmail-frontend/src/mailbox/list/mod.rs`：`Source::Drafts` 的取数合并 `list_drafts` 与
  `list_server_drafts`，按 `Row::date()` 倒序（时间相同保持本机草稿原顺序）。
- 测试：`crates/catmail-core/tests/drafts.rs` 覆盖服务器外部草稿可见、上传后的本机副本不重复、计数与 overview；
  `crates/catmail-gui/src/tests/drafts.rs` 覆盖 GUI Drafts 同时显示服务器起草与本机草稿。
- 文档：`docs/architecture/gui.md`、`docs/architecture/sending.md` 更新 Drafts 说明。
