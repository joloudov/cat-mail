# 存下在 IMAP 中隐藏的 Gmail 系统标签

- 日期：2026-12-23
- 类型：修复

## 背景

#530：统一的 Archive 列的是 All Mail 里不带 INBOX、Sent、Drafts 标签的邮件。添加账户前就在 Gmail 设置里对 IMAP 隐藏
Sent 或 Drafts（或隐藏时没有邮件带着它）时，`X-GM-LABELS` 仍给出 `\Sent` / `\Draft`，但找不到对应角色的文件夹，标签被
忽略，已发送的邮件和草稿就被列进 Archive，未读数也算上了它们。

## 决策

- 像隐藏的用户标签一样建一行 `listed = 0` 的标签，带角色。查询和计数不用改。放弃在邮件上另存标记：要加列，只为这一种
  情况。
- 占位的 `remote_name` 用反斜杠加角色名（`\sent`）：真名随界面语言变化，猜不出；`X-GM-LABELS` 里只有系统标签以反斜杠
  开头，不会撞上用户标签。
- 重新显示时把占位行改成真名，而不是新建一行再搬标签：行 id 和计数都不变。换界面语言后邮箱改名是同一个
  问题（旧行会留作隐藏标签，出现两行同角色的），一并解决。
- `Folders::by_role` 不再返回未列出的标签：它的调用方都要拿邮箱名发命令，占位名不能发出去，隐藏的真名服务器也会拒绝。
  Drafts 隐藏时草稿因此只留在本地，不再反复上传失败。`special_folder` 不变，隐藏的 Drafts 里其他客户端的草稿仍列在
  Drafts 里。
- 已同步过的账户不主动补：旧邮件缺的标签要等邮箱重新显示时才补回来（对账清空 `HIGHESTMODSEQ`，全量拉一次 flags 和
  标签，占位行得到真名时也清）。考虑过用迁移清空一次，放弃了：很少有人隐藏系统标签，不值得为这点旧数据加迁移。

## 方案

- `catmail-store/src/folders.rs`：`label` 建占位行，`name_hidden_labels` 在对账开头改名，`by_role` 只看列出的文件夹。
- 测试：`catmail-core/tests/gmail.rs` 用假服务器从一开始就隐藏 Sent 和 Drafts，核对 Archive 的内容和未读数、草稿不上传、
  重新显示后恢复；`folders.rs` 核对占位、改名始终是同一行，重新显示时重拉标签。没有在真实 Gmail 账户上试过。
- 文档：`labels.md`、`gui.md`、`sending.md`。
