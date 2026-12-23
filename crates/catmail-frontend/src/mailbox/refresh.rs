//! Maps engine events to mailbox refreshes and throttles bursts.

use catmail_core::{Event, FolderId};

use crate::mailbox::{Place, Source};

/// Panes and datasets that need to reload after an engine event.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Refresh {
    /// Accounts, folders, unread counts, drafts, and outbox entries.
    pub sidebar: bool,
    pub list: bool,
    /// Rules for every account (used by Settings and proposed-rule notifications).
    pub rules: bool,
    /// Blocked sender entries (used by Settings and the reading pane).
    pub blocked: bool,
}

impl Refresh {
    pub const ALL: Self = Self {
        sidebar: true,
        list: true,
        rules: true,
        blocked: true,
    };

    /// Computes which parts of the UI to reload for `event`.
    ///
    /// `shown` is the current list source and `folders` are its displayed folder IDs.
    /// Pass `None` for `event` when events were missed, which reloads everything.
    pub fn after(event: Option<&Event>, shown: Option<&Source>, folders: &[FolderId]) -> Self {
        let Some(event) = event else {
            return Self::ALL;
        };
        let sidebar = |list| Self {
            sidebar: true,
            list,
            ..Self::default()
        };
        let any_folder = shown.is_some_and(Source::spans_folders);
        match *event {
            // What is listed may include a removed account or folder, or miss a new one.
            Event::AccountAdded { .. }
            | Event::AccountRemoved { .. }
            | Event::FoldersChanged { .. } => sidebar(shown.is_some_and(Source::spans_accounts)),
            // Reloaded with accounts for Settings.
            Event::AccountChanged { .. } => sidebar(false),
            // Reload the sidebar too because unread and total counts may have changed.
            Event::MessagesChanged { folder, .. } => sidebar(any_folder || folders.contains(&folder)),
            // Only refresh the draft count (via `Mailbox::count_drafts`) because typing
            // saves drafts frequently.
            Event::DraftsChanged { account } => Self {
                list: matches!(shown, Some(Source::Place(Place::Drafts(of))) if of.is_none_or(|a| a == account)),
                ..Self::default()
            },
            Event::OutboxChanged { account } => sidebar(
                matches!(shown, Some(Source::Place(Place::Outbox(of))) if of.is_none_or(|a| a == account)),
            ),
            // Reload rules regardless of cause (user edit, folder/account deletion, or hits).
            Event::RulesChanged { .. } => Self {
                rules: true,
                ..Self::default()
            },
            Event::BlockedChanged => Self {
                blocked: true,
                ..Self::default()
            },
            Event::AccountStatusChanged { .. }
            | Event::PendingOpsChanged { .. }
            | Event::ChangesRefused { .. }
            | Event::MessageSent { .. }
            // Paired with `MessagesChanged`.
            | Event::NewMail { .. } => Self::default(),
        }
    }

    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    fn and(self, other: Self) -> Self {
        Self {
            sidebar: self.sidebar || other.sidebar,
            list: self.list || other.list,
            rules: self.rules || other.rules,
            blocked: self.blocked || other.blocked,
        }
    }
}

/// Coalesces rapid refresh requests so a sync burst reloads once per interval while an
/// isolated change applies immediately.
#[derive(Debug, Default)]
pub struct Throttle {
    /// Refreshes queued during the active cooldown interval.
    held: Refresh,
    /// Whether a cooldown interval is currently running.
    waiting: bool,
}

impl Throttle {
    /// Requests `refresh` now, starting a cooldown interval if non-empty, or queues it
    /// until [`elapsed`](Self::elapsed) when an interval is already active.
    pub fn ask(&mut self, refresh: Refresh) -> Refresh {
        if self.waiting {
            self.held = self.held.and(refresh);
            return Refresh::default();
        }
        self.waiting = !refresh.is_empty();
        refresh
    }

    /// Ends the cooldown interval and returns any queued refreshes, starting a new
    /// interval if the returned [`Refresh`] is non-empty.
    pub fn elapsed(&mut self) -> Refresh {
        let held = std::mem::take(&mut self.held);
        self.waiting = !held.is_empty();
        held
    }
}

#[cfg(test)]
mod tests {
    use catmail_core::{AccountId, FolderId, FolderRole, UnifiedFolder};

    use super::*;

    const NOTHING: Refresh = Refresh {
        sidebar: false,
        list: false,
        rules: false,
        blocked: false,
    };
    const SIDEBAR: Refresh = Refresh {
        sidebar: true,
        ..NOTHING
    };
    const LIST: Refresh = Refresh {
        list: true,
        ..NOTHING
    };
    /// Both sidebar and list.
    const BOTH: Refresh = Refresh {
        sidebar: true,
        list: true,
        ..NOTHING
    };
    const RULES: Refresh = Refresh {
        rules: true,
        ..NOTHING
    };
    const BLOCKED: Refresh = Refresh {
        blocked: true,
        ..NOTHING
    };

    #[test]
    fn events_read_again_what_they_change() {
        let (account, other) = (AccountId(1), AccountId(2));
        let (folder, elsewhere, inbox) = (FolderId(1), FolderId(2), FolderId(3));
        let messages = Event::MessagesChanged { account, folder };
        let search = Source::Search("lunch".into());
        let unified = Source::Place(Place::Unified(UnifiedFolder::Role(FolderRole::Sent)));
        #[rustfmt::skip]
        let cases = [
            (None, None, Refresh::ALL),
            (None, Some(Source::Place(Place::Folder(folder))), Refresh::ALL),
            (Some(Event::AccountAdded { account }), Some(Source::Place(Place::Folder(folder))), SIDEBAR),
            (Some(Event::AccountRemoved { account }), None, SIDEBAR),
            (Some(Event::FoldersChanged { account }), Some(Source::Place(Place::Folder(folder))), SIDEBAR),
            // Search results may contain messages from a removed account or folder.
            (Some(Event::AccountRemoved { account }), Some(search.clone()), BOTH),
            (Some(Event::FoldersChanged { account }), Some(search.clone()), BOTH),
            (Some(messages.clone()), Some(Source::Place(Place::Folder(folder))), BOTH),
            (Some(messages.clone()), Some(Source::Place(Place::Folder(elsewhere))), SIDEBAR),
            // Drafts other clients left on the server are listed with the local ones.
            (Some(messages.clone()), Some(Source::Place(Place::Drafts(Some(account)))), BOTH),
            (Some(messages.clone()), Some(Source::Place(Place::Drafts(None))), BOTH),
            (Some(Event::MessagesChanged { account, folder: elsewhere }), Some(Source::Place(Place::Drafts(Some(account)))), SIDEBAR),
            (Some(messages.clone()), None, SIDEBAR),
            // Search results include every account.
            (Some(Event::MessagesChanged { account: other, folder: elsewhere }), Some(search.clone()), BOTH),
            // Unified folders span matching folders in every account and adapt as accounts change.
            (Some(Event::MessagesChanged { account: other, folder }), Some(unified.clone()), BOTH),
            (Some(Event::MessagesChanged { account: other, folder: elsewhere }), Some(unified.clone()), SIDEBAR),
            (Some(Event::AccountAdded { account: other }), Some(unified.clone()), BOTH),
            (Some(Event::AccountRemoved { account }), Some(unified.clone()), BOTH),
            (Some(Event::FoldersChanged { account }), Some(unified.clone()), BOTH),
            (Some(Event::DraftsChanged { account }), Some(unified.clone()), NOTHING),
            // Flagged messages may be in any folder.
            (Some(Event::MessagesChanged { account, folder: elsewhere }), Some(Source::Place(Place::Unified(UnifiedFolder::FLAGGED))), BOTH),
            // Draft count is fetched independently of the full sidebar reload.
            (Some(Event::DraftsChanged { account }), Some(Source::Place(Place::Drafts(Some(account)))), LIST),
            (Some(Event::DraftsChanged { account }), Some(Source::Place(Place::Drafts(Some(other)))), NOTHING),
            (Some(Event::DraftsChanged { account }), Some(Source::Place(Place::Drafts(None))), LIST),
            (Some(Event::AccountRemoved { account }), Some(Source::Place(Place::Drafts(None))), BOTH),
            (Some(Event::AccountRemoved { account }), Some(Source::Place(Place::Drafts(Some(other)))), SIDEBAR),
            (Some(Event::DraftsChanged { account }), Some(search.clone()), NOTHING),
            (Some(Event::OutboxChanged { account }), Some(Source::Place(Place::Outbox(Some(account)))), BOTH),
            (Some(Event::OutboxChanged { account }), Some(Source::Place(Place::Outbox(Some(other)))), SIDEBAR),
            (Some(Event::OutboxChanged { account }), Some(Source::Place(Place::Outbox(None))), BOTH),
            (Some(Event::AccountStatusChanged { account }), Some(Source::Place(Place::Folder(folder))), NOTHING),
            (Some(Event::PendingOpsChanged { account }), Some(search.clone()), NOTHING),
            (Some(Event::ChangesRefused { account }), Some(search.clone()), NOTHING),
            // Only refresh rules; folder/account deletions cascade in the store.
            (Some(Event::RulesChanged { account }), Some(search.clone()), RULES),
            (Some(Event::BlockedChanged), Some(search), BLOCKED),
            (Some(Event::FoldersChanged { account }), None, SIDEBAR),
        ];
        for (event, shown, expected) in cases {
            let folders = match shown {
                Some(Source::Place(Place::Folder(id))) => vec![id],
                Some(Source::Place(Place::Unified(_))) => vec![folder, inbox],
                Some(Source::Place(Place::Drafts(_))) => vec![folder],
                _ => Vec::new(),
            };
            assert_eq!(
                Refresh::after(event.as_ref(), shown.as_ref(), &folders),
                expected,
                "{event:?} {shown:?}"
            );
        }
    }

    #[test]
    fn a_burst_is_read_at_once_then_once_per_interval() {
        let mut throttle = Throttle::default();
        // Empty refresh does not start a cooldown interval.
        assert_eq!(throttle.ask(NOTHING), NOTHING);
        assert_eq!(throttle.ask(SIDEBAR), SIDEBAR);
        assert_eq!(throttle.ask(SIDEBAR), NOTHING);
        assert_eq!(throttle.ask(LIST), NOTHING);
        assert_eq!(throttle.ask(NOTHING), NOTHING);
        // Queued refreshes flush together when the interval ends.
        assert_eq!(throttle.elapsed(), BOTH);
        assert_eq!(throttle.ask(SIDEBAR), NOTHING);
        assert_eq!(throttle.elapsed(), SIDEBAR);
        // Quiet interval clears the cooldown so the next change runs immediately.
        assert_eq!(throttle.elapsed(), NOTHING);
        assert_eq!(throttle.ask(LIST), LIST);
        assert_eq!(throttle.elapsed(), NOTHING);
        assert_eq!(throttle.ask(SIDEBAR), SIDEBAR);
        // Rule hits during sync also coalesce per interval.
        assert_eq!(throttle.ask(RULES), NOTHING);
        assert_eq!(throttle.ask(BLOCKED), NOTHING);
        assert_eq!(throttle.ask(RULES), NOTHING);
        assert_eq!(
            throttle.elapsed(),
            Refresh {
                rules: true,
                blocked: true,
                ..NOTHING
            }
        );
    }
}
