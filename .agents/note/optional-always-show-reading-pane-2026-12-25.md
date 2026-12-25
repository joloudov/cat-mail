# Optional always-visible reading pane

- Date: 2026-12-25
- Type: feature

## Background

The reading pane currently slides in beside a widened single-line list when a message is opened and slides out when the selection is cleared. A permanent three-pane layout was requested, but the existing collapsible layout must stay the default: the reviewer asked for an opt-in toggle in Settings › Reading, keeping the transitions, scroll anchoring, single-line rows, and `motion.rs` intact, and moving geometry persistence to a separate change.

## Decisions

- Add `Settings::always_show_reading_pane`, off by default, with a Reading settings toggle that applies immediately.
- Keep `ListOpen` / `PaneOpen` as the local open state and let `list_open` / `pane_open` return true while the setting is on. `follow_selection` still updates the local flags to match the selection when the mode is enabled so turning the setting off later reflects whether something is selected, but skips the open/close transition and only reveals a newly selected row that is unmounted or outside the list viewport.
- When the mode is enabled, clearing the selection removes a draft or outbox overlay immediately instead of retaining the last overlay for its slide-out, and the reader shows a localized "No Message Selected" prompt with its toolbar hidden. The prompt is not mounted while the setting is off, so clearing selection in the default layout cannot flash it during the slide-out.
- Keep pane-width persistence and window placement out of this change; those need their own review, including `Window::restore_bounds` for placement.

## Implementation

- `crates/catmail-frontend/src/settings/mod.rs`: add the persisted setting and cover it in settings round-trip/default tests.
- `crates/catmail-gui/src/windows/settings/{mod.rs,reading.rs}`: expose the window-followed setting and render the Settings › Reading toggle.
- `crates/catmail-gui/src/mailbox/list/mod.rs`: make `list_open` / `pane_open` honor the setting and branch `follow_selection` to skip transitions while revealing an out-of-view selected row (`reveal`, which shares the row measuring, `row_span`, with the transition). `pane_pinned` is the one place the mailbox reads the setting from.
- `crates/catmail-gui/src/mailbox/list/mod.rs`: `back_button`, the leading button of the reader, draft and outbox toolbars, becomes `close_button` (×, "Close") in both layouts: with the pane always shown there is nothing to go back to, and "Back" never described closing a pane well.
- `crates/catmail-gui/src/mailbox/panes.rs`: clear the retained draft/outbox overlay when selection clears in always-show mode.
- `crates/catmail-gui/src/mailbox/reader/view.rs`: hide the toolbar and show the localized empty prompt only while the setting is enabled and nothing is selected. A selected draft or outbox entry leaves the reader empty as well, but its own pane covers it, so the prompt follows the selection rather than the reader's state. On macOS the hidden toolbar leaves its row behind (`chrome::move_row`), since the window is dragged from there.
- All four locale files gain `settings.reading.always_show_reading_pane` and `reader.no_message_selected`.
- Headless tests cover toggling the setting on and off while running, keeping the list width fixed across open/clear, hiding the default prompt, clearing a draft overlay (with no prompt under the draft), and scrolling to a message opened out of view. `gui.md` and `ROADMAP.md` describe the opt-in mode.
