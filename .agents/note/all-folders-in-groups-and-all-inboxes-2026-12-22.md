# 分组和 All Inboxes 列出账户的全部文件夹（含合并 Drafts/Outbox）

- 日期：2026-12-22
- 类型：功能

## 背景

用户发现分组和 All Inboxes 展开后少了部分账户文件夹：以前只列出服务器文件夹的统一文件夹，Inbox 是根分组本身，
Drafts 只出现在单个账户下，Outbox 也没有合并项。用户要求分组（包括 All Inboxes）里显示组内账户的全部文件夹。

## 决策

- **合并本地 Drafts 和 Outbox**：在 `Place` 增加 `UnifiedDrafts(Option<GroupId>)` /
  `UnifiedOutbox(Option<GroupId>)`（`None` 是 All Inboxes，`Some` 是自定义分组）；分组/All Inboxes 的子项顺序变为
  Drafts、Outbox（仅组内有待发条目时）、其余统一角色文件夹、路径树。Drafts 数量是组内账户草稿数之和，Outbox
  数量/警告是组内账户发件箱之和/任一需要用户处理。Inbox 仍是根分组本身，Drafts/Outbox 作为合并的本地文件夹。
- **Source 统一按账户列表取草稿/发件箱**：把 `Source::Drafts(AccountId)` / `Source::Outbox(AccountId)` 改成
  `Source::Drafts(Vec<AccountId>)` / `Source::Outbox(Vec<AccountId>)`；单个账户就是只含该账户的列表，All Inboxes/
  分组就是组内账户。`fetch` 合并后按草稿 `updated_at DESC, id DESC`、发件箱 `id DESC` 排序（与单账户原顺序一致）。
  `Refresh::after` 按事件账户是否在该列表里决定是否重读列表；侧栏草稿数量仍按账户独立更新。
- **`Place::source` 接收账户列表**：合并 Drafts/Outbox 需要知道实际账户 id；`Place::source(accounts, sidebar)`
  解析作用域账户。`ListModel::paused` 改为接收恢复后的 `Option<Source>`，由 GUI 在搜索清空时解析。
- **Outbox 只在有待发条目时出现**，与账户内行为一致；`is_in` 只看作用域是否有账户，因此选中的 Outbox 清空后停留
  在空列表，不突然跳走。

## 方案

- `crates/catmail-frontend/src/mailbox/mod.rs`：新 `Place`、`scope_accounts`/`scope_has_accounts`、`Source` 合并账户
  列表、`list_note` 按账户列表判断发件箱等待连接。
- `crates/catmail-frontend/src/mailbox/sidebar.rs`：统一子树先构建合并 Drafts/Outbox 项（键、计数、警告），更新
  模型测试。
- `crates/catmail-frontend/src/mailbox/list/{mod.rs,model.rs}`：合并读取草稿/发件箱并排序；`paused` 接收恢复来源。
- `crates/catmail-frontend/src/mailbox/refresh.rs`：草稿/发件箱事件按账户是否在当前来源列表里刷新列表。
- `crates/catmail-gui/src/{mailbox/mod.rs,mailbox/sidebar.rs,mailbox/listing.rs}`：来源随账户列表重算，恢复来源解析。
- `crates/catmail-gui/src/tests/{groups.rs,folders.rs}`：更新 All Inboxes 现应显示 Drafts；新增两个账户各有草稿时
  All Inboxes 的 Drafts 合并两封、Work 的 Drafts 只列组内账户那封。
- `docs/architecture/gui.md`、`crates/catmail-gui/ROADMAP.md`：更新分组目录内容和来源说明。
