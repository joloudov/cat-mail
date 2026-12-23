# Group conversations in the message list

- Date: 2026-12-22
- Type: feature

## Background

The list always showed single messages. Users need a toggle in Settings and a list-header button to switch between single messages and conversation grouping.

## Decisions

- Grouping uses data already stored: Gmail rows merge by `gm_thrid` (`X-GM-THRID`); on other accounts, loaded rows of the same account merge via a union-find over `Message-ID`, `In-Reply-To`, and `References`, with headerless rows standing alone. Grouping runs only in the frontend over the currently loaded rows and does not change storage or sync. `MessageSummary` gains the four thread header fields (`#[serde(skip)]`, leaving JSON output unchanged).
- A conversation is ordered by its newest message (the first in the newest-first page). Only the head row is shown, with a message count and expand/collapse toggle; expanded older messages are indented beneath it without extra date headings. The head count is the number of loaded messages in the conversation.
- Collapsing while a hidden older message is selected selects the head row instead; opening a hidden message from a notification expands its conversation. Select-all and checked counts cover only visible rows.
- `Settings::group_conversations` (default off, persisted in `settings.json`); Settings › Reading shows a two-option "Message view" control, and the list-header button reads/writes the same setting with a filled primary icon when enabled.

## Implementation

- `crates/catmail-types/src/message.rs`, `crates/catmail-store/src/messages/lists.rs`: summaries carry `gm_thrid`, `message_id`, `in_reply_to`, and `references`.
- `crates/catmail-frontend/src/mailbox/list/threads.rs`: conversation keys and union-find grouping; `model.rs` stores conversations, expanded set, and line mapping plus `set_grouped`, `toggle_thread`, `thread_head`, `reveal_row`, and `thread_info`, with frontend tests. `Day`/`Days` formatting moves into `model.rs`.
- `crates/catmail-frontend/src/settings/mod.rs`: `group_conversations` field and settings serialization tests.
- `crates/catmail-gui/src/mailbox/list/{mod,rows}.rs`, `listing.rs`, `mailbox/mod.rs`, `windows/settings/reading.rs`: thread count/toggle on head rows, indentation, header view toggle, settings control and synchronization; new `ChatBubbleLeftRight` icon (outline/solid assets).
- Locale catalogs add the setting, view-toggle, and thread-toggle strings; `tests/threads.rs` headless GUI tests cover icon toggle, collapse/expand, and settings switching.
- Docs updated in `docs/architecture/gui.md`, `storage.md`, and `labels.md`.
