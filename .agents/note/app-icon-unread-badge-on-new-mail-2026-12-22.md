# 新邮件到达时刷新图标未读角标

- 日期：2026-12-22
- 类型：功能

## 背景

托盘已经显示未收件箱未读数（macOS 菜单栏标题、Linux/Windows 托盘图标上的角标），但应用图标本身只在 macOS
收到 Dock 角标，且计数刷新依赖侧栏刷新事件；用户希望 Inbox 收到新邮件时，macOS Dock 或 Windows/Linux
面板/任务栏上的应用图标也显示带数量的角标。

## 决策

- **所有平台都调用 nsh 的 `set_badge(unread)`**：macOS 设 `NSDockTile` 角标，Windows 设任务栏按钮覆盖图标，
  Linux 发 Unity LauncherEntry 计数；不支持的桌面环境会忽略。托盘图标原有的数字（macOS 菜单栏标题、
  其他平台 SVG 角标）保留，两处用同一个未收件箱未读数。
- **明确在 `Event::NewMail` 上重新计数**：虽然新邮件与 `MessagesChanged` 成对发出、后者已被
  `Refresh::after(..., None, &[]).sidebar` 覆盖，仍在 `tray::recount_after` 里单独把 `NewMail` 算作触发，
  避免只有其中一个事件或节流合并时漏刷；事件队列溢出 (`None`) 也重新计数。
- 计数仍用 `MailClient::count_unread_in_inboxes`，通过 `Coalesce` 合并并发请求；读到 0 时调用
  `set_badge(0)` 清除角标。未选“只统计新到邮件”，沿用邮箱客户端惯例显示 Inbox 当前未读数。

## 方案

- `crates/catmail-gui/src/system/tray/mod.rs`：新增 `recount_after(event)`，事件循环按它触发 `count`；
  `show` 不再只给 `Panel::MenuBar` 调 `set_badge`，改为每次更新托盘同时设置应用图标角标；更新模块说明，
  新增 `recounts_when_new_mail_or_unread_counts_change` 单测覆盖 `NewMail`、`MessagesChanged`、文件夹/账户
  变化、事件缺失以及状态变化等不触发事件。
- `docs/architecture/background.md`：托盘一节说明 `NewMail` 触发刷新以及三平台 `set_badge` 行为。
- `crates/catmail-gui/ROADMAP.md`：P9 托盘项补充应用图标角标。
