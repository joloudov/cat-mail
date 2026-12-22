# All Inboxes 下增加可展开的统一文件夹

- 日期：2026-12-22
- 类型：功能

## 背景

多个账户时 All Inboxes 只合并各账户的 INBOX，其他文件夹仍要逐个展开账户查找。需要在 All Inboxes 下直接列出
跨账户合并后的文件夹：默认展开，点一个统一文件夹就能看到所有账户对应文件夹里的邮件；账户分组仍和以前一样默认折叠。

## 决策

- 用户选择了“按所有账户合并的统一文件夹”，而不是在 All Inboxes 内按账户分组或平铺各账户文件夹。
- 统一身份放在 `catmail-types` 的 `UnifiedFolder`：`Role(FolderRole)` 按角色合并；`Path(String)` 用规范化后的
  层级路径合并（去掉各服务器分隔符差异，段间用不可出现在文件夹名里的 `UNIFIED_PATH_SEP`）。有角色的文件夹只按
  角色匹配，不再按路径，避免和同名普通文件夹混淆。
- Inbox 就是 All Inboxes 本身，Drafts 仍是各账户的本机草稿，两者都不在统一列表里重复；其余角色排在前面
  （沿用账户内角色顺序），再按路径树列出其他文件夹和 Gmail 标签，服务器省略的父层补不可选占位行。
- 统一文件夹不保存具体的文件夹 ID，而是在引擎里按当前账户文件夹动态解析（`MailClient::list_unified`，前端
  `Place::folders` / `AccountFolders::unified_folders` 的匹配），这样新建、重命名、删账户后侧栏和列表自动跟上。
  匹配包括每个账户里所有 listed 且 selectable 的对应文件夹（`UnifiedFolder::matches`），与侧栏的匹配规则一致。
- 考虑过只在前端把已有消息合并，但翻页、未读计数、同步和 `shown_in` 都依赖 `Place::folders`；让 `list_unified`
  复用 store 的 `list_merged`，前端所有地方继续通过 `Place` / `Source` 统一处理。
- `Place` / `Source` / `Destination` 不再 `Copy`（路径键是拥有的字符串），调用方按需克隆。
- 统一文件夹不归某个账户，不能重命名/删除，也不能作为拖动目标；写新邮件仍用第一个账户。显示图标按角色或
  是否含 Gmail 用户标签决定（标签或用普通文件夹图标）。

## 方案

- `catmail-types/src/folder.rs`：`UNIFIED_PATH_SEP`、`UnifiedFolder::{of,matches,leaf,key}`、`Folder::path_key`
  及单元测试。
- `catmail-core/src/client/mod.rs`：`MailClient::list_unified` 遍历账户匹配文件夹后调用 `list_merged`；
  `crates/catmail-core/tests/unified.rs` 用两个假服务器（不同分隔符）验证角色、路径、嵌套路径合并与角色不按路径匹配。
- `catmail-frontend`：`mailbox/folders.rs` 的 `unified_folders` / `unified_one` 与角色顺序复用；`mailbox/mod.rs`
  增加 `Place::Unified` / `Source::Unified`；`mailbox/sidebar.rs` 在 All Inboxes 下构建统一角色和路径树、计数、
  默认展开与折叠键；`refresh.rs` 让统一文件夹在成员文件夹邮件变化、账户增删和 `FoldersChanged` 时重读；
  `list/mod.rs` 取数和空状态接入。测试覆盖侧栏树、折叠、`Place` 名称图标与刷新规则。
- `catmail-gui`：侧栏通用渲染已经支持 All Inboxes 的子项，修正失去 `Copy` 后的选择与克隆；`tests/folders.rs`
  新增双账户端到端测试：All Inboxes 默认展开统一文件夹、账户折叠，点统一文件夹列出两账户邮件，收起/展开
  All Inboxes 隐藏/恢复。
- 文档：`docs/architecture/gui.md` 侧栏与刷新、`docs/architecture/storage.md` 合并查询说明。
