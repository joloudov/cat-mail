# Threaded reader view and collapsible quotes

- Date: 2026-12-22
- Type: feature

## Background

The reading pane only showed one message at a time, so following a conversation meant jumping back to the list. Long replies also spent most of the body on expanded quoted blocks.

## Decisions

- The reader shows every loaded message in the same conversation, oldest first: the current message is expanded and the others become clickable collapsed cards. A "Message x of y" indicator and previous/next buttons switch messages.
- Archive, delete, move, read/unread, and flag actions in the reader toolbar apply to the whole conversation; reply/forward, labels, and blocking still target the open message.
- Quote collapsing runs in the page script: HTML `blockquote` elements get a show/hide button and start hidden; plain-text runs of consecutive `>` lines render as closed `<details>` sections. Toggle labels are injected from the GUI's current language.
- Conversation membership reuses the thread headers needed for list grouping: `MessageSummary` carries `gm_thrid`, `message_id`, `in_reply_to`, and `references` from storage (skipped in serialization), and grouping happens in the frontend over loaded rows without changing the database.

## Implementation

- `catmail-types/src/message.rs`, `catmail-store/src/messages/lists.rs`: summaries include `ThreadHeaders` (`#[serde(skip)]`, leaving JSON output unchanged).
- `catmail-frontend/src/mailbox/list/threads.rs` and `model.rs` add `Listing::thread_messages`; `catmail-gui/src/mailbox/listing.rs` exposes `thread_messages`, and `reader/view.rs` renders conversation navigation and collapsed cards.
- `catmail-frontend/src/html/page.rs` adds `plain_text_html`, quote toggle styling/script; `catmail-gui/src/web/mod.rs` injects localized toggle labels.
- All four locale catalogs include conversation and quote strings; new `arrow-right` icon.
- Tests: `catmail-gui/src/tests/reading.rs` covers collapsed cards, previous/next navigation, and marking the thread read; `html/page.rs` covers plain-text `>` collapsing into `<details>` and the script markers.
