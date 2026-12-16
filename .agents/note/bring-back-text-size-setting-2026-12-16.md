# 加回文字大小的设置

- 日期：2026-12-16
- 类型：功能

## 背景

文字大小的设置在 2026-12-03 去掉了（见 `remove-text-size-setting-2026-12-03.md`）：迁到 nsh 的 `run_app` 以后，
nsh 只在嵌入的 `AppView` 上有 `set_font_scale`，设置改了界面不变。nsh 0.10.0 给了应用自己的
`element::set_font_scale`，`run_app` 的应用也能调，于是加回来。

## 决策

- 设置的键和档位沿用以前的（`text_size`，14–18，默认 16）：旧的 `settings.json` 里留着的值直接生效。
- 默认档传 `None`，跟随系统的文字大小；其余各档传档位 ÷ 16，代替系统的。`set_font_scale` 一旦给了值，应用就读不到
  系统的大小了，所以没有做成“在系统的基础上再乘”。
- 现在只缩放文字：间距、图标、固定高度不变（以前是改窗口的 `rem`，整个界面一起缩放）。nsh 给整个界面缩放的
  `set_ui_scale` 只在嵌入的 `AppView` 上，`run_app` 用不了。档位的范围（0.875–1.125）不大，固定高度的行放得下。
- 邮件正文不跟着变：它在 web view 里，用邮件自己的字号。
- 设置那一行不带说明文字（快捷键写在网站的指南里）。

## 方案

- `catmail_frontend::settings`：加回 `text_size`、`TEXT_SIZES`、`DEFAULT_TEXT_SIZE`、`text_size_label`、
  `stepped_text_size`，新加 `Settings::font_scale`（手改出来的档位收到范围内）。
- `catmail-gui`：`shell/app.rs` 的 `restyle` 调 `set_font_scale`；Appearance 多一行下拉；`settings::bind_keys`
  在主窗口和写信窗口都绑 Ctrl + / Ctrl − / Ctrl 0。
- 测试：`text_size_steps_stay_in_range`、`the_default_text_size_follows_the_system_and_the_others_scale_it`；
  GUI 的 `the_text_size_keys_step_it_and_put_it_back` 除了看设置，还看同一行文字排出来变高、再变回去。
- 网站四种语言的设置指南和快捷键表、gui.md、ROADMAP 跟着改。
