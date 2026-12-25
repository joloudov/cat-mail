# Group the message list by conversation

- Date: 2026-12-25
- Type: feature

## Background

The last part of #556, replacing #553: a list row for each conversation rather than each
message. #553 grouped the rows the list had loaded, in the frontend, so the size of a
conversation changed as you scrolled; with conversations stored (#567) the list can page
by them. The open question of #556, whether to group by default, was settled as: on by
default, with a setting to turn it off, as most mail clients do.

## Decisions

- **A row is the newest message of its conversation in the list, carrying the others
  there** (`ListQuery::by_conversation`, `MessageSummary::others`). The paging queries
  get one more condition, "no newer message of this conversation in this list passes the
  filter", so a list by conversation is the same rows in the same order with some left
  out: cursors, the two-seek paging, the sparse indexes and the merge of unified folders
  stay as they are. Rejected: a stored "newest message of the conversation per folder",
  which every store, delete, move and label change would have to maintain.
- **"In the list" is each list's own condition** (a folder, a Gmail label, Starred, the
  flagged or archived messages of an account). A reply in Sent isn't part of the INBOX
  row, so nothing done to the row touches it, as #556 asks.
- **What is done to a row is done to all it stands for**: the hover buttons, the bulk
  commands on checked rows, a drag, and the reader's toolbar and the shortcuts while the
  reader shows the row's own message. A message opened from the reader's lines is acted
  on alone, as in Apple Mail. This takes the place of the separate "Archive conversation
  (3)" command #556 had planned: with rows that stand for conversations it would say the
  same thing twice.
- **The row's identity stays the newest message's id**, so selection, checks, reveals and
  removals keep working on message ids. When a newer message arrives in the conversation
  being read, the selection follows to its row without opening it (`Select::Follow`):
  the reader stays on what was being read, recorded as opened from the reader.
- **A notification's message opens itself**, under the row of its conversation, when it
  is no longer the newest (`Select::OpenUnder`); the row's own message is left unread.
- **The next page of a filtered list is told which rows are shown** (`ListFilter::also`,
  until now sent with refreshes only): a row stays the row of its conversation, or an
  older message that still matches would come back as a second row for the same messages.
- **Searches are not grouped**: results span folders, and a row there is a hit. The CLI
  and MCP don't set the field.
- **Opening a row marks only its own message read**; the row shows unread while any of
  its messages is.

## Implementation

- `crates/catmail-types`: `ListQuery::by_conversation`, `MessageSummary::others` and
  `whole()`.
- `crates/catmail-store/src/messages/lists.rs`: `Page` holds the queries for both ways
  of reading a list and the one that fetches the others of a page's rows.
- `crates/catmail-frontend/src/mailbox/list`: `Row::holds`, `stood_for`, `row_flags`,
  `row_count`; `Listing::checked` / `dragged` / `message` see through a row;
  `Select::Follow`; `ListModel::group_conversations`. `Settings::group_conversations`.
- `crates/catmail-gui`: the count on a row, `opened::acted_on`, `listing::follow`
  (`conversation::Opened::under` has the rule), the switch
  in Settings › Reading, strings in the four locales.
- Tests: store (`a_list_by_conversation_has_a_row_for_each_with_its_newest_message`,
  `every_list_can_be_read_by_conversation`, and the query-plan test now covers the
  by-conversation queries), frontend model tests, and four headless GUI tests in
  `tests/reading.rs`. Docs: `storage.md`, `gui.md`.
