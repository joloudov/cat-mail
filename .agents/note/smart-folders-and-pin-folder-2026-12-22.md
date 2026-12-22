# 智能文件夹与 Pin 文件夹

- 日期：2026-12-22
- 类型：功能

## 背景

需要保存常用筛选条件作为侧栏虚拟文件夹，同时提供一个单独存放本地置顶邮件的 Pin 文件夹。

## 决策

- 智能文件夹存在侧栏设置 `smart_folders`（名称、搜索文本、标记过滤、仅附件、最近 N 天），作为固定虚拟文件夹列在侧栏根分组之后；不移动邮件，也不写引擎数据库。
- 搜索引擎的 `SearchQuery` 增加 `has_attachments` 与 `since`，并允许空文本搜索配合标记/附件/时间条件（空文本且无任何条件时仍返回空）。
- Pin 是本地消息状态，不属于服务器：`pinned_messages` 表（随消息级联删除）和 `MessageSummary::pinned`；引擎提供 `set_pinned` / `list_pinned`，Pin 文件夹汇总所有账户的本地置顶邮件；读信区工具栏可置顶/取消。
- 设置对话框新增独立的 Smart folders 分区管理命名和筛选条件。

## 方案

- 迁移 `0003_send_later_and_pins.sql` 建 `pinned_messages`；`schema/backup.rs` 将 `pinned_messages` 归入缓存表（不随设置备份保留）。
- `catmail-frontend`：`Place::Pinned`/`Place::Smart`、`Source::Pinned`/`Source::Smart`、侧栏项目与 Pin/Smart 图标；智能文件夹增删改辅助方法和摘要文案。
- `catmail-gui`：`windows/settings/smart.rs` 设置页；`mailbox/reader/view.rs` 置顶按钮与行内标记；`tests/features.rs` 覆盖智能文件夹过滤和 Pin 文件夹增删，存储单测覆盖空文本筛选与置顶列表。
