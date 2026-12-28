# Ctrl+A select all and Shift-click range checking

- Date: 2026-12-22
- Type: feature

## Background

Messages could be checked one by one with the avatar or all at once with the heading's
checkbox. There was no key for checking all, and no way to check a run of messages without
clicking each.

## Decisions

- **Ctrl+A (⌘A on macOS) checks every listed message**, the same set as the heading's
  checkbox. While the search box or a message's body has the focus the key still selects
  text: the binding is nsh's default, which leaves editing keys to text inputs and web views.
- **Shift-click checks a range.** The last message checked or unchecked on its own is the
  anchor. Shift-clicking a row or an avatar checks everything from the anchor
  to that message, both included. Shift-clicking a row only checks; it doesn't open the
  message. A range only adds: Shift-clicking nearer the anchor doesn't uncheck the rest.
- **A stale anchor starts over.** If the anchor is no longer listed (archived, filtered out),
  the clicked message alone is checked and becomes the anchor.
- Changing the source, the view or the search clears the checks and the anchor.
- A range covers the rows that are loaded, like the heading's checkbox and the bulk commands.
- **The checks and the anchor are one value, in `catmail-frontend`.** As two window signals in
  the GUI they had to be reset together at every site, and the rules could only be tested
  headless. `Checks` holds both and has unit tests; the GUI's `Checked` signal carries it.

## Implementation

- `catmail-frontend/src/mailbox/list/checks.rs`: `Checks` (`toggle`, `all`, `range_to`), with
  its tests.
- `catmail-gui/src/mailbox/listing.rs`: `Checked` holds a `Checks`; `toggle_checked`,
  `select_all_messages` and `select_range_to` call it.
- `catmail-gui/src/mailbox/list/mod.rs`: the `mod+a` binding; the heading's checkbox uses the
  same helpers. `list/rows.rs`: Shift on a row or avatar press.
- `catmail-gui/src/tests/reading.rs`: headless tests for `mod+a` and for Shift-click on a row
  and on an avatar.
- `docs/architecture/gui.md` updated.
