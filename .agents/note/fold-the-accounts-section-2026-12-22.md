# Accounts 小节标题加折叠箭头

- 日期：2026-12-22
- 类型：功能

## 背景

用户在侧栏看到 All Inboxes、自定义分组都有右侧的展开/折叠箭头，希望 Accounts 小节标题右侧也有同样的箭头，
可以整节收起或展开账户列表；之前标题只是不可点的纯文字，账户只能逐个折叠。

## 决策

- **折叠状态存设置**：在 `SidebarSettings` 增加 `accounts_open`（默认 `true`），与 `all_inboxes_open`、分组折叠
  一样写进 `settings.json`，重开窗口后保持。
- **标题独立于账户 Heading**：前端模型保留 `Heading.first` 只用于首个账户的上间距；GUI 在根分组之后单独渲染
  Accounts 标题行，右侧放与账户/文件夹相同的 `fold_button`（标签随状态为 Collapse / Expand Accounts），点击
  标题整行也能切换。账户分组仍从 `sidebar_groups` 取，通过 `motion::fold` 整体展开/收起，账户自己的折叠
  状态（`Folds`）不受影响。
- **范围**：收起后隐藏账户标题、文件夹和标签，根分组（All Inboxes、自定义分组）保持可见。

## 方案

- `crates/catmail-frontend/src/settings/sidebar.rs`：新增 `accounts_open` 字段、默认值及默认值测试。
- `crates/catmail-frontend/src/settings/mod.rs`：设置读写测试补上该字段。
- `crates/catmail-frontend/src/mailbox/sidebar.rs`：更新 `Heading::first` 注释。
- `crates/catmail-gui/src/mailbox/sidebar.rs`：拆分根分组与账户分组；新增 `accounts_header`（标题 + 右侧箭头），
  用 `motion::fold` 控制账户列表整体显隐；移除账户 heading 内的旧标题。
- `crates/catmail-gui/src/tests/folders.rs`：无头测试覆盖箭头折叠、重开窗口后保持、再展开。
- `docs/architecture/gui.md`、`crates/catmail-gui/ROADMAP.md`：记录 Accounts 箭头和 `accounts_open` 设置。
