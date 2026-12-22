# 附件快速预览、全部保存与拖出

- 日期：2026-12-22
- 类型：功能

## 背景

附件点击原先只弹保存对话框；需要快速预览、一次保存全部附件，并能把附件拖到 Finder 或其他应用。

## 决策

- 点击附件条打开系统预览：macOS 用 `qlmanage -p`，其他平台用系统默认应用打开；附件条右侧另有保存按钮，保留原来的单个保存功能。
- 附件多于一个时增加“Save all”按钮，选择目标文件夹后逐个下载写入，并自动给重名文件加序号后缀。
- macOS 上通过 AppKit `beginDraggingSessionWithItems:event:source:` 启动原生文件拖动，把临时文件 URL 作为文件拖出；按下附件后开始准备临时文件，移动超过阈值时触发；其他平台保留点击预览/保存（nsh 暂不提供跨窗口/系统拖出）。
- 附件下载和临时文件仍经引擎 `attachment_content` / `hand_off`，不改变读信安全规则。

## 方案

- `catmail-gui/src/mailbox/reader/mod.rs`：`preview_attachment`、`save_all_attachments`、`unique_path`、`AttachmentDrag` 状态与拖动触发；`reader/view.rs` 附件条改为预览区域加保存按钮并显示 Save all。
- `catmail-gui/src/shell/appkit.rs` `/ `shell/mod.rs`：macOS 原生拖出实现和其他平台返回未启动的 `drag_file`。
- `catmail-gui/src/tests/features.rs` 覆盖附件条、预览区域和 Save all 按钮渲染；`reader/mod.rs` 单测覆盖扩展名推断与重名保存路径。
