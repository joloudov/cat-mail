# 邮件操作提示音

- 日期：2026-12-22
- 类型：功能

## 背景

用户希望在新邮件到达、发送邮件、删除邮件和归档邮件时听到提示音。

## 决策

- 在应用根中预加载四个内嵌 WAV（nsh 的 `Sound`），新增 Settings › General 的“Play sounds”（`Settings::play_sounds`，默认开启）统一控制；关闭时所有提示音静默。
- 收信音在 1 秒聚合及未读复核后播放，与系统通知开关独立；macOS/Windows 的系统通知设为静音，避免和应用自己的声音重复。只关通知仍保留提示音，只关提示音仍发静默通知。
- 发信音在发送成功后播放；归档/删除音在引擎改动成功后播放，移动进 Trash/Archive 文件夹也算。失败或退回的操作没有声音。
- 各平台使用 nsh 音频后端：Linux 开启 `nsh-platform-linux` 的 `sound` feature（运行时加载 GStreamer，缺失只记日志、不影响启动），Windows 开启 `nsh-platform-windows` 的 `media` feature（Media Foundation 解码、XAudio2 播放），macOS 用 nsh 的平台音频。
- 纯映射（`Change::effect`）放在 frontend 并做测试；GUI 用 nsh-testing 的假音频后端验证加载、播放源与设置开关。未把删除草稿、规则自动移动、CLI/MCP 操作加入提示音。

## 方案

- `crates/catmail-gui/assets/sounds/{new-mail,sent,archived,deleted}.wav`：四个同系短音（48 kHz 单声道 16 位）。
- `crates/catmail-gui/src/system/sound.rs`：预加载并播放；`system/mod.rs`、`main.rs` 接入；`system/new_mail/mod.rs` 收信触发与通知静音。
- `crates/catmail-frontend/src/mailbox/commands.rs`：`Change::effect` / `ChangeEffect` 及测试；`crates/catmail-gui/src/mailbox/listing.rs`、`windows/composer/mod.rs` 触发点。
- `crates/catmail-frontend/src/settings/mod.rs`、`crates/catmail-gui/src/windows/settings/mod.rs`、四种 locale：`play_sounds` 设置与界面开关。
- `Cargo.toml` 平台 feature；`crates/catmail-gui/src/tests/sounds.rs` 无头测试。
- 文档：`docs/architecture/gui.md`、`background.md`、`packaging.md`、`testing.md`。
