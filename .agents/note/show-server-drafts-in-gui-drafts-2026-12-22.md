# 在 GUI 的 Drafts 中显示服务器上的其他草稿

- 日期：2026-12-22
- 类型：功能

## 背景

GUI 侧栏的 Drafts 原先只列本机 `drafts` 表的可编辑草稿，其他客户端写在服务器 Drafts 文件夹里的草稿（可能有数百封）
完全看不到，列表看起来是空的；只有 `catmail ls Drafts` 能列出。

## 决策

- **合并两种草稿**：本机草稿仍是可编辑的草稿行，服务器上不是本机副本的邮件是普通邮件行，按时间倒序排在一起。
- **不导入** `drafts` 表：那要转换内容并取得编辑权，超出这次范围；它们先以普通邮件查看、移动和删除。
- **副本的判断只有一处**（`Drafts::copies`），列表和计数共用：
  - 普通账户按位置认。不统一按 Message-ID：其他客户端以同一个 Message-ID 存下的修改版应当列出来。
  - Gmail 的 Drafts 是标签，邮件存在 All Mail，草稿记的 UID 对不上，按 Message-ID 认。
  - 待结算的上传按 Message-ID 认：删除或发出的草稿已经没有 `drafts` 行，副本要等下一轮上传才删，离线时会一直
    作为"别处写的草稿"留在列表里。
- **Gmail 上被替换或删除的副本**：结算后没有任何记录指向它，而 All Mail 里的行要等同步才消失。结算时在本地去掉它的
  草稿标签，和普通账户排队删除时当场移除本地行一致。放弃的方案：另建一张表记住旧的 Message-ID，要多一次迁移和清理。
- **`AccountOverview` 分成两个数**：`drafts` 仍是本机草稿（MCP 的 `list_accounts` 要与 `list_drafts` 一致），新增
  `server_drafts`；GUI 显示两者之和。
- **`Place::folders` 对 Drafts 返回服务器的 Drafts 文件夹**：选中时同步、`MessagesChanged` 时重读列表都沿用其他文件夹
  的规则，不为 Drafts 另写。`Source::shown_in` 同样返回它，否则在 Gmail 上移动只加目标标签，邮件还留在 Drafts。
- **侧栏开始读取时，还没返回的单独计数作废**：计数含服务器草稿后，自动保存触发的计数可能早于一次同步开始、晚于侧栏
  读完返回，用旧数盖掉新数。放弃的方案：本机与服务器两部分分开计数，要多一套先后判断。

## 方案

- `catmail-store`：`Drafts::copies`、`Drafts::count_from_elsewhere`（文件夹的 `total_count` 减去副本数，不扫描邮件）；
  `Drafts::uploaded` 一并返回不再是任何草稿副本的 Message-ID，`Db::settle_draft_upload` 据此去标签
  （`Messages::take_label_off`）。
- `catmail-core`：`MailClient::list_server_drafts`；`overview` 与 `count_drafts` 计入服务器草稿。
- `catmail-frontend`：`Source::Drafts` 合并两种行；`Place::folders`、`Source::shown_in`；`SidebarModel::start_read`。
- 测试：`tests/drafts.rs`（副本不重复、删除和发出后不重现）、`tests/gmail.rs`（标签、替换后的旧副本），都核对列表与计数
  一致；`Refresh`、`Place::folders` 与 `Source::shown_in` 的表驱动测试，Gmail 上移出 Drafts 和
  计数先后的模型测试；GUI 无头测试覆盖合并显示和显示期间新到的草稿。
