# 读信区会话视图与折叠引文

- 日期：2026-12-22
- 类型：功能

## 背景

列表已经按会话分组，但读信区只显示一封邮件；同时长回复里的引用块占据了大部分正文空间。

## 决策

- 读信区读取列表里同一会话的全部已加载邮件（按时间从旧到新），当前邮件展开，其余显示为可点击的折叠卡片；顶部显示“Message x of y”和上一封/下一封切换。
- 读信区工具栏的归档、删除、移动、已读、旗标操作作用于整个会话的邮件；回复/转发/屏蔽仍针对当前打开的那封。
- 引文折叠在页面脚本层完成：HTML 正文里的 `blockquote` 前插入可点击的显示/隐藏引用按钮并默认隐藏；纯文本正文里连续的 `>` 行直接渲染为关闭的 `<details>`。标签文案从 GUI 当前语言注入 web view。

## 方案

- `catmail-frontend/src/mailbox/list/model.rs` 增加 `Listing::thread_messages`；`catmail-gui/src/mailbox/listing.rs` 暴露 `thread_messages`，`reader/view.rs` 渲染会话导航和折叠卡片。
- `catmail-frontend/src/html/page.rs` 增加 `plain_text_html`、引用块按钮脚本和样式；`catmail-gui/src/web/mod.rs` 注入本地化的引用按钮文案。
- `catmail-frontend/src/format.rs` 增加定时发送选项辅助；四种语言补齐会话和引用文案。
- 测试：`catmail-gui/src/tests/features.rs` 覆盖折叠卡片、上一封/下一封、整段会话已读切换；`html/page.rs` 覆盖纯文本 `>` 转折叠 `<details>` 与脚本标记。
