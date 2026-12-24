# 所有文件夹标题左侧都显示全选与筛选

- 日期：2026-12-24
- 类型：功能

## 背景

消息列表标题左侧的全选复选框和标记筛选漏斗此前只在 `Source::lists_messages` 为真时显示，Drafts、Outbox 等文件夹没有这两个控件；用户要求所有文件夹标题左侧都显示它们。

## 决策

- 无论当前来源是普通文件夹、Drafts 还是 Outbox，标题栏都渲染 `check_all`（全选复选框 + 筛选菜单）；不再用 `Source::lists_messages` 隐藏控件。
- 沿用现有选择和筛选逻辑，不改变各来源的取数语义。

## 方案

- `crates/catmail-gui/src/mailbox/list/mod.rs`：删除 `lists_messages` 条件分支，始终在标题左侧渲染 `check_all(w)`。
- `crates/catmail-gui/src/tests/drafts.rs`：在 Drafts 列表测试中确认 Select all 和 Filter 控件存在。
