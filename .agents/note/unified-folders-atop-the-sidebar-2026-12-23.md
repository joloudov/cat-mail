# 侧栏顶部列出跨账户的统一文件夹

- 日期：2026-12-23
- 类型：功能

## 背景

多个账户时侧栏只有 All Inboxes 合并各账户的 INBOX，其他文件夹仍要逐个展开账户查找。

## 决策

- 顶部一组先是全部角色文件夹（顺序和账户里一样，Outbox 有待发的邮件时才出现），然后是 Folders 和 Labels 两行，默认
  收起；账户分组不变。
  最初的做法是把统一文件夹挂在 All Inboxes 下面，放弃了：All Inboxes 是收件箱，挂上子项后成了文件夹树的根。
  `Place::Inboxes` / `Source::Inboxes` 也随之去掉，Inbox 就是按角色合并的一个统一文件夹。
- Gmail 的 All Mail 不并进 Archive：它包含收件箱和已发送的邮件，归档只是去掉 `\Inbox`，所以单独一行。Gmail 上
  “已归档”没有对应的文件夹，Archive 里列的是 All Mail 中不带 INBOX、Sent、Drafts 标签的邮件。
- Flagged 按 `\Flagged` 标记列所有账户的邮件，而不是合并带 Flagged 角色的文件夹：普通 IMAP 服务器几乎都没有这种文件夹，
  只合并文件夹等于只列 Gmail 的星标。不含 Trash 和 Junk，和 Gmail 的星标一致。
- 这两样的未读数在读侧栏时现数，不加触发器和计数列：那要一次迁移，还让每次改标签多做事。10 万封都在收件箱、一半未读
  的最坏情况下，数一次约 14 ms，取一页约 38 ms，都不在界面线程上。
- Drafts 列所有账户的草稿（`Place::Drafts(None)`），和账户里的一样合并本机草稿和其他客户端留在服务器上的；Outbox 同样合并各账户的
  （`Place::Outbox(None)`），账户折叠时也看得到发送失败的提示。
- 统一身份放在 `catmail-types` 的 `UnifiedFolder`：`Role` 按角色合并；`Path` 用“最近的角色祖先 + 相对路径”合并，
  路径按段存，与各服务器的分隔符无关；`Label` 是 Gmail 用户标签，单独收在 Labels 下，不和同名文件夹合并。只用
  完整路径的话，`Archive/2026` 会多出一个不可选的 Archive，`INBOX.` 前缀的服务器上的文件夹也无法和其他账户合并。
- 不保存具体的文件夹 ID，按当前账户文件夹动态解析，新建、重命名、删账户后侧栏和列表自动跟上。
- `Place` / `Source` / `Destination` 不再 `Copy`（路径是拥有的字符串），调用方按需克隆。
- 统一文件夹不归某个账户，不能重命名、删除，也不能作为拖动目标；写新邮件仍用第一个账户。

## 方案

- `catmail-types/src/folder.rs`：`UnifiedFolder::{each,parts_in,parent,leaf,key}`、`UnifiedPart`（整个文件夹、Gmail 已归档的、
  带旗标的）及单元测试。
- `catmail-store/src/messages/lists.rs`：`list_part`、`count_unread`，`list_merged` 改收 `UnifiedPart`；测试核对各种过滤下
  逐页与整页一致。
- `catmail-core/src/client/mod.rs`：`list_unified`（复用 store 的 `list_merged`）；`list_drafts`、
  `list_server_drafts` 和 `list_outbox` 一样收 `Option<AccountId>`；`tests/folders.rs`
  用两个分隔符不同的假服务器验证合并，`tests/drafts.rs` 验证所有账户的草稿排在一起，
  `tests/gmail.rs` 验证归档、加旗标之后两行的内容、未读数和事件。
- `catmail-frontend`：`mailbox/sidebar.rs` 的 `Merged` 把所有账户的文件夹扫描一遍、按身份分组，`row_above` 一处决定
  每个统一文件夹列在哪一行下面，建树和 `Folds::reveal`（跳转时展开所在的账户或各级行）都用它；`refresh.rs` 让统一
  文件夹和所有草稿在账户增删时重读。
- `catmail-gui`：不能选中的行单击即展开或收起；`tests/folders.rs` 新增双账户端到端测试。文案去掉 `folder.all_inboxes`，
  新增 `sidebar.folders`。
- 文档：`docs/architecture/gui.md` 侧栏与刷新、`storage.md` 合并查询说明。
