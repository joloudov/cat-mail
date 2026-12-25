# Group conversations in the store

- Date: 2026-12-25
- Type: feature

## Background

Step 2 of the conversation view design (#556). The reader (#550) and the message list (#553)
each grouped messages in the frontend, over the rows the list had loaded: a conversation
missed whatever was in another folder (the user's own replies in Sent), and its size changed
with scrolling. The headers needed were already stored (`gm_thrid`, `message_id_hdr`,
`in_reply_to_hdr`, `references_hdr`) and nothing read them.

## Decisions

- **A stored conversation id** (`messages.thread_id` → `threads`), given in the write that
  stores the message. The list needs a stored id to page by conversation; computing the
  group at read time would redo the joining on every read.
- **Gmail follows `X-GM-THRID`**, not the headers: Gmail splits and merges conversations
  itself, and the app should agree with the web UI.
- **Standard accounts join by Message-ID** (`thread_refs`: Message-ID → conversation, for a
  message's own ID and each one it names in In-Reply-To / References). A message naming IDs
  of several conversations merges them into the oldest, so the result doesn't depend on the
  order of arrival or the folder. Conversations are merged, never split.
- **A `threads` table rather than a bare number in `messages`**: ids are never reused
  (AUTOINCREMENT, as other ids that leave the store), Gmail's mapping has a home, and
  `thread_refs` goes with its conversation by foreign key. A trigger drops a conversation
  with its last message, whoever deletes it.
- **Existing messages are grouped when the store opens, not inside the migration.** The
  joining can't be written in SQL, and Rust run from a numbered migration is today's code
  against that migration's schema, which breaks once the tables change. `Store::open` runs
  the same code as sync on rows without a conversation, in batches that commit as they go;
  afterwards it costs one index lookup per open. Rejected: grouping in the background in
  the engine (readers would have to cope with ungrouped rows).
- **Left open, as in #556**: subject changes don't split a conversation, and `THREADID`
  (RFC 8474) isn't used.
- **The call returns every row** of the conversation (Trash, Spam, copies included). What
  the reader hides and shows once is for step 3, in the frontend.
- No event of its own: a conversation can change when mail arrives in any folder of the
  account, so whoever shows one reads it again on the account's folder events. Having the store
  report the folders a merge reaches is #566, to settle before the list groups.

## Implementation

- `crates/catmail-store/migrations/0003_threads.sql`: `threads`, `thread_refs`,
  `messages.thread_id`, the `messages_thread` index (also finds ungrouped rows: NULL sorts
  first) and the `messages_thread_delete` trigger. Both tables are `CACHE` for backups.
- `crates/catmail-store/src/messages/threads.rs`: grouping (`group_new` from
  `Messages::upsert`, `group_some` in batches from `Store::open`) and
  `Messages::conversation`.
- `catmail-types`: `ThreadId`, `MessageSummary.thread_id` (not optional: every stored row
  has one, and a row without is an error rather than a case for each frontend to handle).
- `catmail-core`: `MailClient::conversation`.
- `docs/architecture/storage.md`: the new section.
- Tests: unit tests in `threads.rs` (joining across folders, order of arrival, merging,
  accounts apart, Gmail, deletion by each path, grouping on open after a stopped batch);
  fake-server tests in `catmail-core` (`tests/sync/main.rs`, `tests/gmail.rs`).
- Measured (release, 200,000 messages): grouping existing rows on open takes about 4.4 s,
  once; about 20 µs per message when storing; an open with nothing to group is unchanged.
