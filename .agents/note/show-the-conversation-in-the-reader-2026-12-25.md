# Show the conversation in the reader

- Date: 2026-12-25
- Type: feature

## Background

Step 3 of the conversation view design (#556). The store groups messages into
conversations (step 2) and nothing showed them: the reader had one message, and your own
reply in Sent was a folder away.

## Decisions

- **One message open, the others as lines.** Earlier messages sit behind a single
  "N earlier messages" line under the subject, so the open message starts where a message
  alone would; later ones are listed below the body. Pressing a line opens that message in
  the same place, in the one web view the reader has (another web view is another
  renderer process). Rejected: every message as a card with its own body (#550), which
  pushed the open message off screen in a long conversation.
- **What is shown is picked in `catmail-frontend`** (`mailbox::conversation`), from every
  row the engine returns: copies of one Message-ID once (the open one, else one that was
  kept, else the one in the open message's folder), and nothing from Trash, Junk or Drafts
  unless the open message is there. `MailClient::conversation` now returns
  `ConversationMessage` (the summary and its Message-ID): putting the header on every
  `MessageSummary` would have added it to every list row.
- **The open message is kept apart from the selection** (`mailbox/opened.rs`): a reply in
  Sent has no row in the list of INBOX. Whatever acts on "this message" (toolbar,
  shortcuts without checked rows, reply, forward, Labels, filter, block) asks for the open
  message, and never for the whole conversation. Selecting a row, or the open message
  being deleted or moved to another folder, goes back to the selected row's message.
- **Read again on any `MessagesChanged` of the account** (`conversation::reads_again`), as
  #566 settled; one read at a time.
- **Left for later**: commands on the whole conversation ("Archive conversation (3)"), and
  the list grouped by conversation (#553).

- **Opening a row always opens that row's message**, also the row that is selected
  already: the reader's own choice ends there (`listing::open` clears it), not only when
  the conversation is read again.
- **A Gmail draft is known by its Drafts label**, as its row is in All Mail; Trash and
  Junk are locations on both kinds of account.
- **A move looks at the open message where it is.** The folder the list shows is the
  source of a move only if every message moved is there (`commands::moving`): a reply in
  Sent read from the list of INBOX can be moved to INBOX, and no label comes off it.

## Implementation

- `catmail-types`: `ConversationMessage`; `Messages::conversation` and
  `MailClient::conversation` return it.
- `crates/catmail-frontend/src/mailbox/conversation.rs`: `Conversation`, `Opened` (which
  message is open: under which selected row, in which folder), `Line`, `earlier_label`,
  `reads_again`, with unit tests (order, copies, Trash/Junk/Drafts, Gmail, what stays
  open, events).
- `crates/catmail-gui/src/mailbox/opened.rs`: the window's signals for it. Only the rows
  as read are stored; what is shown is computed from them, the open message and the
  accounts' folders. Shortcuts take the checked rows or else the open message
  (`opened::keyed`, replacing `Listing::keyed`).
  `reader/`, `compose.rs`, `commands.rs`, `picker.rs`, `rules.rs` and the list's
  shortcuts use it instead of the list's selection.
- `reader/view.rs`: the earlier line, the lines, the later block; strings in the four
  locales.
- Headless tests in `catmail-gui/src/tests/reading.rs`:
  `the_reader_shows_the_conversation_around_the_open_message`,
  `shortcuts_act_on_the_open_message_of_a_conversation`.
- `docs/architecture/gui.md` (读信, 读与改), `storage.md`.
