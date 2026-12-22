# 发送撤销与定时发送

- 日期：2026-12-22
- 类型：功能

## 背景

发送后需要短暂时光撤销误发，并能把邮件安排在将来发送。普通发送若立即进入 SMTP，邮件已经离开就无法撤回。

## 决策

- 复用发件箱队列：`Outbox::queue` 支持可选的 `scheduled_at`，入队时写入 `scheduled_at` 和 `next_attempt_at`，后台发件 worker 在到期前不会发送；取消仍走现有的 `cancel_outbox` 把草稿还给用户。
- 立即发送也安排 5 秒延迟，编辑器关闭后在主窗口显示带 Undo 的通知；Undo 取消发件箱条目并按草稿重新打开写信窗口。定时发送（1 小时、3 小时、明天早上、一周后）复用同一路径并显示已安排通知。
- 为避免时钟回跳修正把远期定时发送提前，`Outbox::bring_forward` 跳过 `scheduled_at IS NOT NULL` 的条目；失败重试的转换会清掉 `scheduled_at`。
- 没有新增发送模式设置：立即发送的延迟固定在 `catmail_frontend::composer::UNDO_SEND_SECONDS`。

## 方案

- `crates/catmail-store/migrations/0003_send_later_and_pins.sql` 为 `outbox` 增加 `scheduled_at`，`Outbox`、`NewOutboxEntry`、`OutboxEntry`、CLI JSON 同步读写该字段。
- `catmail-core`：`MailClient::send_draft_at`、`DraftEditor::send_at`、`send::queue_draft` 接受时间戳；`Steps::run` 透传发送时间并返回入队条目。
- `catmail-gui`：写信窗口添加 Send later 菜单；主窗口通知提供 Undo（`shell::notify_sent`、`toast::notify_offering_for`）；发件箱详情显示 Scheduled。
- 测试：`catmail-core/tests/send.rs` 验证定时条目在到期前不发送且可取消恢复草稿；`catmail-gui/src/tests/features.rs` 验证 Undo 和 Send later 的窗口行为。
