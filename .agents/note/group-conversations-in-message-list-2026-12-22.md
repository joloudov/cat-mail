# 邮件列表按会话分组与单封切换

- 日期：2026-12-22
- 类型：功能

## 背景

列表一直只按单封邮件显示；用户要求可以在 Settings 里并点击列表顶部图标，在“单封邮件”和“会话分组”之间切换。

## 决策

- **分组依据**：Gmail 行用已存的 `X-GM-THRID`（`gm_thrid`）合并；其他账户在已加载的行里按同一账户的
  `Message-ID` / `In-Reply-To` / `References` 做并查集合并，无头的行各自单独。只在列表前端按当前已加载的行分组，
  不改存储或同步；`MessageSummary` 新增四个线程头字段（`#[serde(skip)]`，不改变 JSON 输出）。
- **呈现**：会话按最新一封（队列首行）排序，只显示主行，带头部上的数量与展开/收起按钮；展开后较旧的邮件缩进列在
  主行下，不另插日期标题。主行数量等于已加载的会话邮件数。折叠时若选中的是隐藏的旧邮件，改选主行；通知打开隐藏
  邮件时自动展开其会话。勾选全部只作用于当前可见行。
- **设置**：`Settings::group_conversations`（默认关闭，保存到 `settings.json`）；Settings › Reading 用两段控件
  显示“单封邮件 / 会话分组”，列表顶部图标同步读写该设置，开启时图标填充主色。

## 方案

- `crates/catmail-types/src/message.rs`、`crates/catmail-store/src/messages/lists.rs`：摘要包含 `gm_thrid`、
  `message_id`、`in_reply_to`、`references`。
- `crates/catmail-frontend/src/mailbox/list/threads.rs`：会话键与并查集分组；`model.rs` 的 `Listing` 保存会话、
  展开集合和行映射，`set_grouped` / `toggle_thread` / `thread_head` / `reveal_row` / `thread_info` 及前端测试。
- `crates/catmail-frontend/src/settings/mod.rs`：新增 `group_conversations` 字段与设置测试。
- `crates/catmail-gui/src/mailbox/list/rows.rs`、`mod.rs`、`listing.rs`、`mailbox/mod.rs`、`windows/settings/reading.rs`：
  主行上的会话数量/展开按钮、行缩进、顶部列表视图切换图标、设置项与同步逻辑；新增 `ChatBubbleLeftRight` 图标。
- 四种语言目录新增设置、图标与线程按钮文案；`tests/threads.rs` 无头 GUI 测试覆盖图标切换、折叠/展开和设置切换。
- 文档：`docs/architecture/gui.md`、`storage.md`、`labels.md`。
