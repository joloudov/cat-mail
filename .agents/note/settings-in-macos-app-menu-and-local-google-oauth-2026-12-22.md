# macOS 应用菜单加入 Settings… 与本地构建启用 Google 登录

- 日期：2026-12-22
- 类型：功能

## 背景

macOS 惯例是在应用名称菜单里有 Settings…（⌘,），方便直接从顶部菜单打开设置；此前只有主窗口的 `mod+,` 快捷键和侧栏齿轮按钮。另外，本地构建此前没有带 Google 的 OAuth client secret，添加账户页只显示 Microsoft 和密码，用户要求增加 “Sign in with Gmail”。

## 决策

- 在 `appkit::menu_bar` 的应用菜单里 About / Check for Updates… 之后、Hide 之前加入分隔线和 `menu.settings`（“Settings…”），绑定 ⌘, 并调用 `shell::show_settings`。
- `show_settings` 通过现有 `Asks` 队列发送新的 `Ask::Settings`，再 `open`/聚焦主窗口；主窗口的邮箱处理 `Ask::Settings` 调用 `settings::open(w)`；若确认/通知对话框正开着就忽略，避免设置盖住必须回答的对话框（macOS 应用菜单的 ⌘, 会绕过窗口层的快捷键守卫）。主窗口未打开时请求留在队列里，窗口打开后照样弹设置，窗口已打开时直接显示。
- 四种语言的 `menu.settings` 文案同步补齐。
- Google OAuth 登录本身已在代码里，只是本地构建需要构建时的 client secret。遵守 secret 不进仓库的决定：`build-dmg.sh` 在未设置 `CATMAIL_GOOGLE_CLIENT_SECRET` 时从本地私有文件 `$HOME/Library/Application Support/Catmail-Local-Build/google-client-secret` 读取；发布 workflow 仍用 Actions secret。本机重新构建后，添加账户页出现 “Sign in with Google” 按钮。

## 方案

- `crates/catmail-frontend/src/mailbox/asks.rs`：`Ask::Settings`。
- `crates/catmail-gui/src/shell/mod.rs`：`show_settings()`；`crates/catmail-gui/src/mailbox/mod.rs`：处理 `Ask::Settings`；`crates/catmail-gui/src/shell/appkit.rs`：应用菜单项与快捷键。
- `crates/catmail-gui/src/tests/settings.rs`：`the_app_menu_settings_command_opens_settings` 验证菜单命令打开设置对话框。
- `packaging/macos/build-dmg.sh`、`docs/architecture/packaging.md`：本地 Google OAuth 构建配置。
- 更新 `docs/architecture/gui.md`。
