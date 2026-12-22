# 邮件列表行：发件人 favicon、三行正文与可配置预览行数

- 日期：2026-12-22
- 类型：功能

## 背景

邮件列表每行原先只有两行（发件人和时间、主题），看不出正文开头，也难以一眼区分发件人。需求是把每行改成
左侧圆形头像（有发件人 favicon 时显示 favicon，否则保留首字）、三行文本（发件人、主题、正文第一段/预览）
以及右侧两行日期和时间；同时在设置 › Reading 中允许选择正文预览显示 1、2 或 3 行，默认 1 行。

## 决策

- **预览直接复用 `MessageSummary.snippet`**：引擎已经从 RFC 8970 `PREVIEW`（同步时补取）和下载的正文里生成
  200 字以内的规范预览，不再在 GUI 里重复解析或下载未读邮件正文。
- **预览行数存为 `Settings::preview_lines`**：`u8`，默认 `DEFAULT_PREVIEW_LINES = 1`，使用时钳制到
  `PREVIEW_LINES = [1, 2, 3]`；设置页用与外观分段控件一致的三段按钮。
- **日期短格式**：`Calendar::list_date` 对当天返回 `format.today`（Today），其余返回 `日 + 月份短名`
  （`20 Dec`），跨年再带年份；英文、日文、简体和繁体四个语言目录都加短月份键。时间仍用 `format::time`，
  日期与时间在行右侧竖排。
- **favicon 经引擎远程图片缓存懒加载**：`list::sender_domain` 取首个 `From` 地址的纯 ASCII 主机名
  （去掉 `www.`，跳过本地地址/非 ASCII/带路径的），`mailbox/list/favicons.rs` 为每个域名只启动一次请求；
  走 `MailClient::fetch_remote_images`（自带磁盘缓存与大小上限），用 `image` crate 解码 ICO/PNG 并转 RGBA，
  超过 128 px 的缩到 64 px。正常构建请求 DuckDuckGo 的 `icons.duckduckgo.com/ip3/<domain>.ico`；测试
  通过 `set_favicon_endpoint` 指向假 HTTP 服务。结果（包括成功图片和缺失/失败的 `None`）在窗口内按域名
  记住，失败不会在每次重绘时重试，加载中/失败时保留首字圆。勾选状态仍显示勾号，点击头像仍切换勾选。
- 考虑过直接请求发件人域名的 `/favicon.ico`，但很多域名没有该路径或返回网页；统一用图标服务并按域名去重。
  隐私上这会把发件人域名发给图标服务，已在 `docs/architecture/gui.md` 写明。

## 方案

- `crates/catmail-frontend/src/settings/mod.rs`：新增 `PREVIEW_LINES`、`DEFAULT_PREVIEW_LINES`、
  `Settings::preview_lines` / `preview_line_count()`，保存、部分读取默认值与钳制单测。
- `crates/catmail-frontend/src/format.rs`：新增 `Calendar::list_date` 与短月份键，加时区/跨年单测。
- `crates/catmail-frontend/src/mailbox/list/mod.rs`：新增 `sender_domain` 及邮箱格式单测。
- `crates/catmail-gui/locales/{en,ja,zh-Hans,zh-Hant}.json`：新增 `format.day_short*`、`month.short.*`、
  `settings.reading.preview_lines*`，保持四个目录键一致。
- `crates/catmail-gui/src/windows/settings/reading.rs`：Settings › Reading 增加 1/2/3 行预览分段控件。
- `crates/catmail-gui/src/mailbox/list/rows.rs`：邮件行改为头像圆 + 发件人/主题/预览三行 + 右侧日期/时间两行，
  主题行保留标签/附件/旗标；`mod.rs` 虚拟列表估算行高调到 72。
- `crates/catmail-gui/src/mailbox/list/favicons.rs`：按窗口缓存 favicon 域名结果、异步抓取解码、测试端点；
  头像加载失败/未加载时回退 `row-initial`，成功显示 `row-favicon`。
- `crates/catmail-gui/Cargo.toml`：为 GUI 启用 `image` 的 `png` 特性和工作区已有的 `ico` 特性。
- 验证：`crates/catmail-gui/src/tests/rows.rs` 新增三个无头 GUI 测试：假 HTTP 图标成功并只请求一次、缺失
  favicon 保留首字且不重试、预览行数 1→2→3 逐级变高且日期在时间上方并位于正文右侧；`favicons.rs` 单测
  解码/拒绝非图片/缩放大图；`format`、`settings`、i18n 目录完整性单测。
- 文档：`docs/architecture/gui.md` 邮件列表与设置说明、`crates/catmail-gui/ROADMAP.md` P0/P3。
