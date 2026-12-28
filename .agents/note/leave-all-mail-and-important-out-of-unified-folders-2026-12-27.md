# 统一文件夹不再列 All Mail 和 Important

- 日期：2026-12-27
- 类型：功能

## 背景

有多个账户时，侧栏最上面一组把各账户的文件夹合在一起。其中有一行 All Mail，实际只有 Gmail 账户有这个文件夹，
所以这一行就是“Gmail 的全部邮件”。而同一组里的 Archive 对 Gmail 列的是 All Mail 里已归档的那部分，两行的内容
重叠：一封 Gmail 的归档邮件在 Archive 和 All Mail 里各出现一次。Important 同样只有 Gmail 有。

另外这一组没有标题，下面的账户分组却有（Accounts）；Folders 和 Labels 下合并出来的行也看不出来自哪些账户。

## 决策

- All Mail 和 Important 不进统一的一组，只留在各自的账户里。All Mail 里的每封邮件在别的行里都找得到：收件箱、
  已发送、草稿各在各的行，其余的在 Archive，带用户标签的还在 Labels 下。合并的意思是“各账户的同一种邮件放在
  一起”，只有一家有的不算合并。
- `\All` 角色本身不动：Gmail 的位置模型、Archive 里“已归档”的查询、账户里的 All Mail 行都靠它。
- 这一组的标题叫 Unified Folders（聚合文件夹）。先用过 All Accounts（所有账户），放弃了：它说的是范围，不是这
  一组里的东西，又和下面的 Accounts 太像。
- Folders、Labels 下面的行，以及角色文件夹下的子文件夹，指针停留时提示来自哪些账户，一行一个地址。角色文件夹
  自己的行不提示：各账户基本都有，提示只是重复。只是一个层级、没有账户直接列出的行，提示它下面的文件夹所在的
  账户，这样这类行总有内容可提示，不会出现空的提示框。

## 方案

- `catmail-types/src/folder.rs`：`whole_folders` 和 `role_folders` 跳过 All、Important 角色的文件夹
  （`stays_in_account`），所以 `UnifiedFolder::each` / `parts_in` 不再给出这两种身份，它们下面的文件夹按没有
  角色的算。
- `catmail-frontend/src/mailbox/sidebar.rs`：`Merged` 记下每个无角色文件夹、标签及其各级上层来自哪些账户，放进
  `Item::listed_by`。
- `catmail-gui/src/mailbox/sidebar.rs`：没有账户标题的一组显示标题 `sidebar.unified_folders`（四种语言）；
  `listed_by` 不为空的行挂提示。
- 测试：types 的 `archived_and_flagged_messages_are_gathered_without_a_folder_for_them`、frontend 的
  `unified_folders_lead_several_accounts_folded`、GUI 的 `unified_folders_lead_the_sidebar_and_fold`（标题、悬停后的
  提示）。
- 文档：`docs/architecture/gui.md` 侧栏一节。
