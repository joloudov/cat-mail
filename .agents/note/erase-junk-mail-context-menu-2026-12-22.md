# Junk 右键菜单增加 Erase Junk mail

- 日期：2026-12-22
- 类型：功能

## 背景

Trash 已经有右键菜单 "Empty Trash"，但 Junk 文件夹只有 "Mark All as Read"，没有一次清空垃圾邮件的动作。用户要求为 Junk 的上下文菜单增加 "Erase Junk mail"。

## 决策

- **与 Empty Trash 同样的确认与永久删除**：Junk 角色文件夹（账户的 Junk 文件夹和统一/分组 Junk）菜单里追加 "Erase Junk mail"；弹出确认框，确认后对 Junk 中全部邮件调用 `delete_messages(..., DeleteMode::Permanent)` 永久删除（排队回放服务器），不删除 Junk 文件夹本身。
- **共用实现**：把 Empty Trash 的确认和删除流程泛化为 `EraseFolder`（角色、菜单、标题、说明、错误文案键），Trash 与 Junk 各自传入自己的键；`is_role_place(w, &Place, role)` 判断统一/分组/账户文件夹是否属于该角色，`is_trash_place` 复用它供列表工具栏使用。
- 四种语言的 GUI 文案补齐 `folder.menu.erase_junk`、`folder.erase_junk_title`、`folder.erase_junk_desc`、`error.erase_junk`。

## 方案

- `crates/catmail-gui/src/mailbox/folder_commands.rs`：新增 `EraseFolder` 常量和 `ERASE_TRASH` / `ERASE_JUNK`；`folder_menu` 按角色追加菜单；`unified_menu` 对两种角色都追加；`erase_messages` 共享受确认后逐文件夹列出并永久删除的逻辑。
- `crates/catmail-gui/locales/{en,ja,zh-Hans,zh-Hant}.json`：补齐四种语言文案。
- `crates/catmail-gui/src/tests/folders.rs`：新增 `erase_junk_mail_permanently_deletes_the_junk_messages`（账户 Junk）和 `erase_junk_mail_on_unified_junk_clears_every_accounts_junk`（统一 Junk 清空两个账户），验证右键菜单、确认框和服务器/本地清空结果。
- 更新 `docs/architecture/gui.md`、`docs/architecture/folders.md` 的右键菜单说明。
