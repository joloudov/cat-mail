# Fix signals written in effects

- Date: 2026-12-25
- Type: fix

## Background

A debug build of the desktop app logged `a signal was written in an effect ... it makes the
graph run again from inside a run` about twenty times at startup and in use. nsh reports, in
debug builds only and once per place, a signal written while an effect runs: views build
inside one, so a write as a view builds counts too. Nothing misbehaved, but each of these
ran the graph a second time, and nothing kept new ones from coming in (the always-shown
reading pane added three).

## Decisions

- **What nothing displays is not a signal.** Element refs (`ListRef`, `SearchRef`,
  `AnchorRef`) and the clocks' cache were window-local signals written as their views
  built. `Window::kept::<T>()` is the non-reactive counterpart of `Window::local` (a
  `stored` per type), as nsh's guide asks for such values.
- **A value that follows another is derived.** The rule dialog's "also apply" checkbox and
  the reader header's expanded state were reset by effects; both are `linked_signal`s now,
  which reset when their source changes and can still be set. The header's follows a memo
  of the selected message, not the selection itself: that signal notifies on every write,
  and it is written again with the row it already has.
- **A reaction is marked as one.** The rest are not values but steps taken for a change:
  the reader loading a page, the list's open/close transition, a dialog counting itself as
  open, the rule preview starting its load, the sign-in page opening when the last account
  goes, queued asks handled as the window opens, the sign-in-again dialog starting as it
  opens, the window title handed to nsh. Their effects read what they depend on first and
  do the step in `untracked`, which is how nsh tells a deliberate step from a value copied
  between signals. Deriving the sign-in page from the account list was considered and
  rejected: the page must stay until the sign-in flow leaves it, not vanish when the
  account appears.
- **The tests keep it fixed.** The headless shell collects `nsh_core::reactive` warnings and
  fails the test that produced one, next to what it already does for panics on the engine's
  thread. This needs the `log` crate (what nsh logs with) as a dev-dependency.

## Implementation

- `shell/locals.rs`: `Window::kept`.
- `mailbox/list/{mod.rs,rows.rs}`, `mailbox/listing.rs`, `clock.rs`: refs and the clocks'
  cache through `kept`; `follow_selection` reads the selection and the pinned setting, then
  runs its body untracked.
- `mailbox/reader/{mod.rs,view.rs}`: the load runs untracked; `ShowDetails` is gone, the
  header keeps a `linked_signal` on the selected message.
- `windows/rules/dialog.rs`, `windows/login.rs`, `mailbox/mod.rs`, `form.rs`,
  `shell/chrome.rs`: the cases above.
- `shell/headless.rs`: `GraphWarnings`, checked when a test's `Desktop` drops. Before the
  fixes it failed the GUI tests at twenty places; with them the suite passes.
