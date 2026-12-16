# 把邮件拖到侧栏的文件夹上

- 日期：2026-12-16
- 类型：功能

## 背景

移动邮件只能走"Move to"对话框（Ctrl+Shift+M 或按钮）。nsh 0.10.0 有了视图之间的拖放
（`drag_value`、`drag_preview`、`can_drop`、`on_drop`，longbridge/nsh#5474），由核心跑，不经平台的拖放，
三个平台和无头测试行为一致，于是可以把邮件直接拖到侧栏的文件夹上。

## 决策

- 拖放就是"Move to"：能不能放（`can_drop`）和放下后的改动都用 `commands::movable`，不另写一套规则。所以跨账户
  的文件夹、邮件已经在的文件夹不收；Gmail 上拖到标签由引擎的 `MovePlan` 决定成改标签。
- 拖一行带哪些邮件：这一行勾选着就带所有勾选的，否则只有它自己，不动别的勾选（`Listing::dragged`，和文件管理器
  一样）。
- 拖动的值只放起点那一行的 id。nsh 对每个目标只在拖动开始时问一次 `can_drop`，值也是那时的；带的邮件在问的时候和
  放下的时候各从列表读一次，放下时列表里已经没有的邮件就不会被移动。
- 目标的高亮用窗口里的一个 signal（`drag::Over`）加 `on_drag_enter` / `on_drag_leave`：nsh 的
  `data-drag-over:` 只能写在 class 里，Rust 的样式构造器没有。亮起来的样子和选中的行相同。
- 没做：拖动经过折叠的文件夹时自动展开、拖到别的窗口或应用外、拖草稿和发件箱的行、拖动时源行变淡
  （`data-dragging:` 同样只有 class 写法）。

## 方案

- `catmail_frontend::mailbox::list`：`Listing::dragged`、`dragged_label`（一封是主题，多封是数量，
  `list.dragged_count` 四种语言）。
- `catmail-gui` 的 `mailbox/drag.rs`：`source`（列表的邮件行，`list/rows.rs`）、`destination`（侧栏的行，
  `sidebar.rs` 的 `place_row`）、`over`、预览。`listing::dragged` 读窗口的列表和勾选。
- 测试：frontend 的 `a_drag_carries_its_row_or_every_checked_message_when_the_row_is_checked`；GUI 无头的
  `a_message_dragged_onto_a_folder_moves_there`、`a_checked_message_is_dragged_with_the_others_checked`（拖到一半时
  预览写着数量）、`a_message_dropped_on_its_own_folder_stays`，都对着假 IMAP 服务器看结果。
