# Accounts 展开时账户内容左侧缩进

- 日期：2026-12-22
- 类型：功能

## 背景

Accounts 小节标题和展开后的账户标题原先左边对齐，看不出账户属于这个可折叠的 Accounts 分组；用户要求展开
Accounts 时，里面的账户有左侧缩进。

## 决策

- 在 `motion::fold` 的 content（账户分组列表）容器上加 `.pl(px(12.0))`，让每个账户标题及其文件夹整体向右缩进
  12 pt；收起时只显示 Accounts 标题，不受影响。标题与折叠箭头不移动，账户仍可悬停/右键/拖动选择。
- 12 pt 与侧栏其他子层级的视觉缩进接近，无需修改模型或设置。

## 方案

- `crates/catmail-gui/src/mailbox/sidebar.rs`：Accounts 折叠内容容器加 `pl(px(12.0))`。
- `crates/catmail-gui/src/tests/folders.rs`：将 Accounts 折叠测试的坐标断言改为账户比 Accounts 标题右移 12 pt，
  并保留收起/重开恢复测试。
- `docs/architecture/gui.md`：侧栏折叠说明补充缩进。
