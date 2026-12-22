# 会话分组图标移到同步按钮右边

- 日期：2026-12-22
- 类型：重构

## 背景

列表顶部工具栏里会话分组切换图标原先在搜索框右侧，用户要求把它放到同步按钮后面、搜索框前面。

## 决策

- 只调整 `header` 第一行子元素的顺序：同步按钮、分组切换图标、搜索框。

## 方案

- `crates/catmail-gui/src/mailbox/list/mod.rs`：交换 `message_view_button` 与 `search_field` 的顺序。
