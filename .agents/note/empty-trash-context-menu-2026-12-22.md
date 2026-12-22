# Trash 右键菜单增加 Empty Trash

- 日期：2026-12-22
- 类型：功能

## 背景

侧栏的 Trash 文件夹右键菜单只有 Mark All as Read（及其他文件夹的常规操作），没有办法一次性清空废纸篓，
用户希望 Trash 的上下文菜单里有 Empty Trash 项。

## 决策

- **按文件夹角色识别 Trash**：账户的服务器文件夹看 `Folder::role == Some(FolderRole::Trash)`；统一文件夹看
  `Place::Unified(UnifiedFolder::Role(Trash))` 或 `Place::GroupUnified { folder: Role(Trash), .. }`。这样账户
  Trash、All Inboxes 下的统一 Trash、分组里的 Trash 都提供该菜单项；本机 Drafts/Outbox 和非 Trash 文件夹不提供。
- **确认后永久删除邮件，不删除文件夹**：复用 `form::confirmed` 确认（标题 `folder.empty_trash_title`、说明
  `folder.empty_trash_desc`、危险动作按钮 `folder.menu.empty_trash`），确认后用 `list_messages` 以
  `u32::MAX` 取出目标文件夹的全部本机邮件，再调用 `delete_messages(ids, DeleteMode::Permanent)`；删除操作
  按既有队列回放服务器，Trash 文件夹本身保留。列表为空时确认后直接结束。
- 错误用单独的 `error.empty_trash` 提示；四种语言目录同步加入文案，键与占位符由 i18n 单测检查。

## 方案

- `crates/catmail-gui/src/mailbox/folder_commands.rs`：`folder_menu` 在 Trash 角色文件夹后追加 Empty Trash；
  `unified_menu` 用 `is_trash_place` 对统一/分组 Trash 追加；新增 `empty_trash` 生成确认并删除全部邮件。
- `crates/catmail-gui/locales/{en,ja,zh-Hans,zh-Hant}.json`：新增菜单、确认和错误文案。
- `crates/catmail-gui/src/tests/folders.rs`：无头测试覆盖账户 Trash 和统一 Trash 的 Empty Trash：右键菜单出现该项、
  确认后服务器 Trash 清空且文件夹保留。
- `docs/architecture/folders.md`、`docs/architecture/gui.md`：更新侧栏菜单说明。
