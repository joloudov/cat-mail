# 侧栏账户分组、统一文件夹读信与未读计数

- 日期：2026-12-22
- 类型：功能

## 背景

用户希望像 Apple Mail 的大文件夹一样，在侧栏创建自己的账户分组（例如 Work、Contacts），把若干完整账户放进去，
组内像 All Inboxes 一样展开统一的角色文件夹和路径文件夹；同一账户可以在多个组里。分组和 All Inboxes 可以自由
拖动排序，账户固定在下面。还需要分组/文件夹右键的新建、改名、删除，账户右键的加入分组；文件夹右键的
"Mark All as Read"（不移动邮件，在服务器标记已读，只对服务器文件夹开放）；未读数只在选中或悬停文件夹时显示，
0 不显示，分组标题不显示。

## 决策

- **分组是纯本机偏好**：保存在 `settings.json` 的 `sidebar` 下（`SidebarSettings`：有序的 `AccountGroup`、
  All Inboxes 前的分组数、All Inboxes 与自定义分组的折叠状态），不进入引擎数据库，也没有跨设备同步。
- **根顺序用 `all_inboxes_before` + 分组顺序表示**：All Inboxes 固定在账户列表上方可重排的根集合里，新分组追加到
  分组数组末尾，保持 `all_inboxes_before` 不变即可落在所有根的最后；`SidebarSettings::dropped` 是纯函数，便于
  单测拖动前后/边界和无效 drop。
- **地点与来源显式带分组 id**：`Place::{GroupInboxes, GroupUnified}`、`Source::{GroupInboxes, GroupUnified}`；
  `Place::source`/`folders`/`is_in` 等接收 `SidebarSettings` 以按组成员和名称解析。分组统一文件夹的侧栏键带
  `group-<id>-` 前缀，折叠状态与 All Inboxes 的同名文件夹独立。
- **`MailClient::list_unified` 增加可选账户过滤**：和 `list_inboxes` 的 `Option<Vec<AccountId>>` 对齐；分组内的
  统一列表只从组内账户合并分页，避免客户端二次过滤破坏分页。
- **未读计数只在该文件夹被选中或悬停时显示**：`Item.count` 对文件夹取服务器计数（`Folder::unread_count`，包括
  Sent/Junk/Trash），视图用悬停信号按条目键控制行尾文本；组/账户标题计数为 0；列表副标题仍用 `folders::unread`
  的可显示未读口径。草稿/发件箱计数沿用条目数。
- **Mark All as Read 用现有队列**：对地点解析出的服务器文件夹（`Place::Folder`、统一文件夹）用
  `list_messages(..., Unread, u32::MAX)` 取本机未读 id，去重后一次 `set_flags(..., \Seen, ..)`，和普通已读一样
  排队由后台同步回放；组标题、账户标题、本机草稿/发件箱不提供。
- **分组删除/成员变化后的选区**：窗口里的 `SelectedPlace` 按当前 `Prefs` 检查 `is_in`，组被删或统一文件夹不再
  匹配时回到默认起始处；组顺序变化只改 `sidebar`，来源比较不变时不重读列表。
- **账户清理**：侧栏读到账户列表后 `retain_accounts` 从分组中移除已删除账户；界面与设置单测覆盖。

## 方案

- `crates/catmail-frontend/src/settings/sidebar.rs`：新增 `GroupId`、`AccountGroup`、`RootSection`、
  `SidebarSettings`（创建/删除/改名/账户切换/保留现有账户/拖动重排/折叠状态）和单测。
- `crates/catmail-frontend/src/settings/mod.rs`：`Settings.sidebar` 默认值与读写/损坏字段回退测试。
- `crates/catmail-core/src/client/mod.rs`、`tests/unified.rs`：`list_unified` 增加账户过滤参数与按账户限定的测试。
- `crates/catmail-frontend/src/mailbox/{mod.rs,sidebar.rs,list/mod.rs,list/model.rs,refresh.rs}`：分组地点/来源、
  按组过滤文件夹、组内统一文件夹树、`SidebarModel`/`ListModel::paused` 接收侧栏设置、分组刷新测试和
  `sidebar_groups` 分组/排序/计数模型测试。
- `crates/catmail-gui/src/mailbox/sidebar.rs`：按设置渲染根分组和统一文件夹；分组/标题右键菜单；条目悬停计数；
  根行拖放重排（`RootDrag`/`RootGap`、`group-gap` 插入线）与提醒；折叠写入设置。
- `crates/catmail-gui/src/mailbox/group_commands.rs`：新建/改名/删除分组和切换成员。
- `crates/catmail-gui/src/mailbox/folder_commands.rs`：账户 "Add to group" 子菜单、Mark All as Read、统一文件夹菜单
  与批量已读操作。
- `crates/catmail-gui/src/mailbox/{mod.rs,listing.rs,list/mod.rs}`：选中来源随设置重算、失效选区回退、列表标题和
  搜索恢复使用分组设置。
- `crates/catmail-gui/locales/*.json`：四种语言加入分组菜单、Mark All as Read 和错误文案。
- `crates/catmail-gui/src/tests/groups.rs`：无头测试覆盖新建/加入/重命名/删除/折叠重开、只合并组内账户及文件夹、
  计数显隐、账户与组内文件夹的 Mark All as Read、拖动重排及账户仍在下。
- `docs/architecture/gui.md`、`crates/catmail-gui/ROADMAP.md`：更新侧栏、设置与刷新文档。
