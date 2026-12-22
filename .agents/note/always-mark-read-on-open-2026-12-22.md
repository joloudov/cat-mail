# 打开邮件总是标为已读

- 日期：2026-12-22
- 类型：修复

## 背景

Settings › Reading 里有“Mark messages as read when opened”开关，关掉后打开邮件不会更新已读状态；用户要求这是
默认且固定的行为，不需要开关。

## 决策

- 删掉 `Settings::mark_read_on_open` 设置及设置页开关；`listing::open` 打开尚未读的邮件时总是通过
  `run_change(mark_read(id))` 标记已读（唯一入口仍是用户打开行或移走后打开下一封，刷新恢复选中不会触发）。
- 旧的 `settings.json` 里残留的 `mark_read_on_open` 键由设置文件保留未知字段的机制忽略/保留，不影响行为。
- 同步移除四种语言的开关文案。

## 方案

- `crates/catmail-frontend/src/settings/mod.rs`：移除字段、默认值和相关单测断言。
- `crates/catmail-gui/src/mailbox/listing.rs`：`open` 不再检查设置，直接标记已读。
- `crates/catmail-gui/src/windows/settings/reading.rs`、`locales/*.json`：移除开关和文案。
- `docs/architecture/gui.md`：更新“打开即已读”和设置列表说明。
