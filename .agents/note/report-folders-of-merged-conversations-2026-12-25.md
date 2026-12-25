# Report the folders of merged conversations

- Date: 2026-12-25
- Type: fix

## Background

Follow-up to the store grouping of #556 (#566). On a standard account, a message naming
two conversations merges them: rows in other folders get another `thread_id`. Sync
emitted `MessagesChanged` for the folder the message arrived in only, so a list of
another folder that groups by `MessageSummary.thread_id` would keep the old id until
something else made it read again. To reproduce: `answer` in Sent and `kept` in another
folder, each a conversation; a message in INBOX with both in `References`.

## Decisions

- **The store reports it through `touched_folders`**, as #566 proposed: `Messages::join`
  notes the folders of the rows it moves, and the event path sync already has for Gmail
  labels carries them. `touched_folders` now means "folders that show something that
  changed, besides the one the change was made in", on any account.
- **A plain join reports nothing.** No row elsewhere changes. A list row stands for the
  conversation's messages in the folder being viewed (#556: its actions are limited to
  that folder), so one more message elsewhere doesn't change it. Touching every folder of
  a conversation on each reply would also cost a query per stored message.
- **No event of its own for a conversation.** The reader shows the whole conversation and
  reads it again on any folder event of the account, which also covers deletions, moves to
  Trash and flag changes; a `ThreadId` can go away in a merge, so such an event would have
  to list messages. The rule belongs in `catmail_frontend`'s refresh rules with the reader
  (step 3 of #556).
- Nothing relied on a folder's sync emitting for that folder only: Gmail labels already
  made it emit for others, and the consumers (`Refresh::after`, the prefetch loop,
  `catmail watch`) match on the account or the folder they show.

## Implementation

- `crates/catmail-store/src/messages/threads.rs`: `join` collects the folders with
  `UPDATE … RETURNING folder_id`.
- `Messages::touched_labels` is renamed `touched_folders`, with the bindings at its call
  sites in `catmail-core`: it is no longer only about Gmail labels.
- Docs: `touched_folders`, `MailClient::conversation`, `docs/architecture/storage.md`.
- Tests: `a_merge_reports_the_folders_whose_rows_change_conversation` (store) and
  `joining_two_conversations_tells_the_folders_of_the_rows_that_moved` (fake server,
  `catmail-core/tests/sync/main.rs`); both fail without the change.
