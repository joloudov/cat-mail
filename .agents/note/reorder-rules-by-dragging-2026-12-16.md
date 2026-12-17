# 拖动排序规则

- 日期：2026-12-16
- 类型：功能

## 背景

Settings › Rules 里规则的顺序就是执行顺序（去向按第一条生效），以前只能用每行菜单的 Move up / Move down 一格一格挪，
因为 nsh 没有可排序的列表。nsh 0.10.0 有了视图之间的拖放（`drag_value`、`can_drop`、`on_drag_over`、`on_drop`），
`on_drag_over` 和 `on_drop` 带指针在目标里的位置和目标的大小，够判断插到一行的前面还是后面。引擎的
`MailClient::move_rule(id, position)` 本来就接受任意位置。

## 决策

- 整行都是拖动源：行本身没有点按动作，按钮和开关照常工作（拖动要移动 4 pt 才开始）。行尾原来打开菜单的下拉箭头换成拖动手柄的图标
  （两条横线，Heroicons 的 `bars-2`），提示这一行可以拖；点它仍是菜单，`buttons::menu_button` 为此多了图标参数。
- 落在一行的上半排到它前面，下半排到它后面；一条 2 pt 的主色线画在那一行的上沿或下沿。
- 只在同一账户的生效规则之间：顺序是按账户的。别的账户的行、草稿、以及不会改变位置的落点（它自己两侧）不显示线，
  也不接收。
- 位置在放下时按窗口当时的规则列表再算一次（`rules::dropped`），拖动途中列表被刷新也按新的算。
- 菜单的 Move up / Move down 保留，作为键盘可用的方式。
- Escape 由 nsh 先交给进行中的拖动，只取消拖动，不会关掉 Settings（有测试）。
- 没做：拖到别的账户（那是另一条规则，不是排序）、被拖的行变淡（nsh 的 `data-dragging:` 只有 class 写法）。

## 方案

- `catmail_frontend::mailbox::rules::dropped(rules, rule, onto, after)`：算出 `move_rule` 要的位置；往下拖时中间的规则
  各上移一位，所以是落点的缝减一。测试 `a_rule_dropped_on_another_takes_the_place_before_or_after_it`。
- `catmail-gui` 的 `windows/settings/rule_order.rs`：`orderable` 给 `rule_row` 加拖动源、放置目标、插入线（窗口的
  `Gap`）和跟着指针的预览（规则的标题）。
- 无头测试（`tests/rules.rs`）：`a_rule_dragged_onto_another_runs_before_or_after_it`、
  `a_line_shows_where_a_dragged_rule_would_go_and_only_where_it_would_move`、
  `escape_ends_a_drag_of_a_rule_and_leaves_settings_open`。
- 文档：`docs/architecture/rules.md` 的 GUI 一节、ROADMAP、网站规则指南四种语言。
