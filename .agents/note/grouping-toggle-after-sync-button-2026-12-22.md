# Move the view toggle after Sync

- Date: 2026-12-22
- Type: refactor

## Background

The conversation-grouping toggle initially sat to the right of the search box. Users asked for it directly after the Sync button and before the search field.

## Decisions

- Only reorder the children of the first header row: Sync button, view toggle button, search field.

## Implementation

- `crates/catmail-gui/src/mailbox/list/mod.rs`: `header` renders `sync_button`, then `message_view_button`, then `search_field`.
