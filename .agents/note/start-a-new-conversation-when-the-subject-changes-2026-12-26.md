# Start a new conversation when the subject changes

- Date: 2026-12-26
- Type: feature

## Background

Issue #571. On a standard IMAP account a conversation was whatever `References` /
`In-Reply-To` joined. Someone answers an old "Lunch" message, changes the subject to
"Dinner" and starts a new topic: the new topic landed in the old conversation. Since the
list has one row for a conversation, archiving or deleting that row took the unrelated
messages along. Gmail accounts follow `X-GM-THRID` and were not affected.

## Decisions

- **Two messages are in one conversation when they share a Message-ID and are about the
  same subject.** This is what RFC 8621 (JMAP), section 3, suggests, and what Gmail does.
- **The subject is part of the conversation, nothing is ever split.** `threads.subject`
  holds what the conversation is about, and a Message-ID can belong to one conversation
  for each subject. A message looks for conversations of its IDs that are about its own
  subject. So the result still doesn't depend on the order of arrival, answers to the new
  topic follow it without anyone looking for a parent, and a merge can't bring back
  together what a subject set apart. Rejected: splitting at the message whose subject
  differs from its parent's and moving what answers it. That needs the parent to be
  stored, depends on the order of arrival, and needs a real split.
- **What a subject is about** follows the base subject of RFC 5256: reply and forward
  prefixes go (in more languages than the RFC's, with counts and either colon), tags in
  brackets before the text go (`[list]`, `[EXTERNAL]`), a trailing `(fwd)` goes, spaces
  collapse, case is ignored. Without dropping the tags, the user's own post to a mailing
  list (in Sent, no tag) would be apart from the list's answers. "Dinner (was: Lunch)"
  needs nothing special: it differs from "Lunch", and its answers carry the same text.
- **No subject is a subject like any other** (the empty string). An answer with no
  subject to a message that has one is apart; that is rare, and a wrong split costs a row.
- **An answer that goes back to the old subject goes back to the old conversation**, as
  long as it still names the old messages.
- **Migration 0003 was changed in place.** It had not been released (v0.1.7 ships 0001
  and 0002), so no numbered migration rebuilds `thread_refs`. A database that ran the
  earlier 0003 from a build of `main` has to be fixed by hand: nothing checks a
  migration's text.
- **One list of prefixes**, in `catmail-types` (pure functions; the store and the engine
  both reach it). Writing a reply or a forward asks it whether the subject has a prefix
  already, so "AW: ..." no longer becomes "Re: AW: ...".

## Implementation

- `crates/catmail-types/src/subject.rs`: `base_subject`, `has_reply_prefix`,
  `has_forward_prefix`, with tests.
- `crates/catmail-store/migrations/0003_threads.sql`: `threads.subject`; the primary key
  of `thread_refs` is `(account_id, message_id_hdr, thread_id)`.
- `crates/catmail-store/src/messages/threads.rs`: `thread_of` only finds conversations
  about the message's subject; `group_some` reads the stored subject. `join` is unchanged.
- `crates/catmail-core/src/drafts/answer.rs`: `reply_subject` and `forward_subject` use
  the shared list.
- `docs/architecture/storage.md`: the conversations section.
- Tests: `threads.rs` (a new subject starts a conversation, its answers follow in either
  order of arrival, naming both merges nothing, no subject); the messages of the existing
  tests now share a subject and are told apart by their Message-ID. A fake-server test in
  `catmail-core` (`tests/sync/main.rs`); the conversation of the GUI tests
  (`tests/reading.rs`) is one subject with "Re:" before the answers.
