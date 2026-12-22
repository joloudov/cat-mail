//! Mailbox window state and pane models.
//!
//! Defines the navigation targets ([`Place`], [`Destination`], [`Source`]), account
//! entries, connection notes, and user-requested actions ([`Asks`]):
//! - [`folders`]: sidebar folder tree built from flat engine folders
//! - [`sidebar`]: account loading, selection preservation, and draft counts
//! - [`list`]: message rows, paging, day grouping, and selection tracking
//! - [`commands`]: message actions, applicability, and confirmation prompts
//! - [`reader`]: message header formatting and attachment metadata
//! - [`rules`]: rule editor forms, review diffs, and block-list formatting
//! - [`refresh`]: mapping engine events to UI refreshes and throttling

mod asks;
pub mod commands;
pub mod folders;
pub mod list;
pub mod reader;
pub mod refresh;
pub mod rules;
pub mod sidebar;

use std::collections::HashMap;
use std::time::Duration;

use catmail_core::{
    Account, AccountId, AccountMode, AccountOverview, AccountStatus, ErrorKind, Folder, FolderId,
    FolderRole, Identity, MessageId, OutboxEntry, UnifiedFolder,
};

use crate::confirm::Confirm;
use crate::i18n::{self, Text};
use crate::login::PasswordOf;
use crate::settings::sidebar::{GroupId, SidebarSettings, SmartFolder};
use folders::{AccountFolders, FolderIcon};

pub use asks::{Ask, Asks};

/// Triggers a sync when opening a folder whose last sync is older than this.
/// Background sync only keeps INBOX current between full syncs because the server
/// does not push updates for other folders.
pub const SYNC_ON_OPEN_AFTER: Duration = Duration::from_secs(60);

/// Debounce window for coalescing engine events before refreshing the sidebar or list.
/// A sync emits one event per batch of messages.
pub const REFRESH_INTERVAL: Duration = Duration::from_millis(200);

/// A destination selectable in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Unified view combining every account's INBOX.
    Inboxes,
    /// Unified INBOX of accounts belonging to the custom group (`GroupId`).
    GroupInboxes(GroupId),
    /// Unified view combining matching folders of every account (filed under All Inboxes).
    Unified(UnifiedFolder),
    /// Matching folders across the accounts belonging to a custom group.
    GroupUnified {
        group: GroupId,
        folder: UnifiedFolder,
    },
    Folder(FolderId),
    /// Local drafts for an account (the server's Drafts folder holds synced copies).
    Drafts(AccountId),
    Outbox(AccountId),
    /// Combined local drafts of every account (`None`) or of a custom group.
    UnifiedDrafts(Option<GroupId>),
    /// Combined outbox entries of every account (`None`) or of a custom group.
    UnifiedOutbox(Option<GroupId>),
    /// Locally pinned messages across all accounts.
    Pinned,
    /// Saved local search shown as a virtual folder.
    Smart(u64),
}

impl Place {
    pub fn source(&self, accounts: &[AccountEntry], sidebar: &SidebarSettings) -> Source {
        match self {
            Place::Inboxes => Source::Inboxes,
            Place::GroupInboxes(group) => Source::GroupInboxes {
                group: *group,
                accounts: sidebar.accounts_of(*group),
            },
            Place::Unified(folder) => Source::Unified(folder.clone()),
            Place::GroupUnified { group, folder } => Source::GroupUnified {
                group: *group,
                folder: folder.clone(),
                accounts: sidebar.accounts_of(*group),
            },
            Place::Folder(id) => Source::Folder(*id),
            Place::Drafts(account) => Source::Drafts(vec![*account]),
            Place::Outbox(account) => Source::Outbox(vec![*account]),
            Place::UnifiedDrafts(group) => {
                Source::Drafts(scope_accounts(accounts, sidebar, *group))
            }
            Place::UnifiedOutbox(group) => {
                Source::Outbox(scope_accounts(accounts, sidebar, *group))
            }
            Place::Pinned => Source::Pinned,
            Place::Smart(id) => Source::Smart(sidebar.smart(*id).cloned().unwrap_or_default()),
        }
    }

    /// Returns the account that owns this place, or `None` for unified places.
    pub fn account_in<'a>(&self, accounts: &'a [AccountEntry]) -> Option<&'a AccountEntry> {
        accounts.iter().find(|a| match self {
            Place::Inboxes
            | Place::GroupInboxes(_)
            | Place::Unified(_)
            | Place::GroupUnified { .. }
            | Place::UnifiedDrafts(_)
            | Place::UnifiedOutbox(_)
            | Place::Pinned
            | Place::Smart(_) => false,
            Place::Folder(id) => a.folders.find(*id).is_some(),
            Place::Drafts(account) | Place::Outbox(account) => a.account.id == *account,
        })
    }

    /// Returns whether this place exists among `accounts` and `sidebar` settings.
    /// Global unified places only apply when there are multiple accounts.
    pub fn is_in(&self, accounts: &[AccountEntry], sidebar: &SidebarSettings) -> bool {
        match self {
            Place::Inboxes => accounts.len() > 1,
            Place::GroupInboxes(group) => sidebar.group(*group).is_some(),
            Place::Unified(unified) => {
                accounts.len() > 1
                    && accounts
                        .iter()
                        .any(|a| !a.folders.unified_folders(unified).is_empty())
            }
            Place::GroupUnified { group, folder } => {
                sidebar.group(*group).is_some()
                    && accounts.iter().any(|a| {
                        sidebar.includes(*group, a.account.id)
                            && !a.folders.unified_folders(folder).is_empty()
                    })
            }
            Place::UnifiedDrafts(group) | Place::UnifiedOutbox(group) => {
                scope_has_accounts(accounts, sidebar, *group)
            }
            Place::Pinned => !accounts.is_empty(),
            Place::Smart(id) => sidebar.smart(*id).is_some(),
            _ => self.account_in(accounts).is_some(),
        }
    }

    /// Returns the default starting place: All Inboxes if available, otherwise the first
    /// INBOX or selectable folder.
    pub fn start(accounts: &[AccountEntry]) -> Option<Place> {
        (accounts.len() > 1).then_some(Place::Inboxes).or_else(|| {
            accounts.iter().find_map(|a| {
                a.folders
                    .with_role(FolderRole::Inbox)
                    .or_else(|| a.folders.nodes().find_map(|n| n.selectable()))
                    .map(|f| Place::Folder(f.id))
            })
        })
    }

    /// Returns the folders whose messages this place lists (empty for Drafts and Outbox).
    pub fn folders<'a>(
        &self,
        accounts: &'a [AccountEntry],
        sidebar: &SidebarSettings,
    ) -> Vec<&'a Folder> {
        match self {
            Place::Inboxes => accounts
                .iter()
                .filter_map(|a| a.folders.with_role(FolderRole::Inbox))
                .collect(),
            Place::GroupInboxes(group) => accounts
                .iter()
                .filter(|a| sidebar.includes(*group, a.account.id))
                .filter_map(|a| a.folders.with_role(FolderRole::Inbox))
                .collect(),
            Place::Unified(unified) => accounts
                .iter()
                .flat_map(|a| a.folders.unified_folders(unified))
                .collect(),
            Place::GroupUnified { group, folder } => accounts
                .iter()
                .filter(|a| sidebar.includes(*group, a.account.id))
                .flat_map(|a| a.folders.unified_folders(folder))
                .collect(),
            Place::Folder(id) => accounts
                .iter()
                .find_map(|a| a.folders.find(*id)?.selectable())
                .into_iter()
                .collect(),
            Place::Drafts(_)
            | Place::Outbox(_)
            | Place::UnifiedDrafts(_)
            | Place::UnifiedOutbox(_)
            | Place::Pinned
            | Place::Smart(_) => Vec::new(),
        }
    }

    pub fn label(&self, accounts: &[AccountEntry], sidebar: &SidebarSettings) -> Option<Text> {
        Some(match self {
            Place::Inboxes => Text::key("folder.all_inboxes"),
            Place::GroupInboxes(group) => sidebar
                .group(*group)
                .map(|group| group.name.clone())
                .unwrap_or_default()
                .into(),
            Place::Unified(unified) => unified_label(unified),
            Place::GroupUnified { folder, .. } => unified_label(folder),
            Place::Folder(id) => {
                let folders = &self.account_in(accounts)?.folders;
                folders.node_label(folders.find(*id)?)
            }
            Place::Drafts(_) | Place::UnifiedDrafts(_) => i18n::folder_role(FolderRole::Drafts),
            Place::Outbox(_) | Place::UnifiedOutbox(_) => Text::key("folder.outbox"),
            Place::Pinned => Text::key("folder.pinned"),
            Place::Smart(id) => sidebar
                .smart(*id)
                .map(|folder| folder.name.clone().into())
                .unwrap_or_default(),
        })
    }

    pub fn icon(&self, accounts: &[AccountEntry], sidebar: &SidebarSettings) -> FolderIcon {
        match self {
            Place::Inboxes => FolderIcon::Inboxes,
            Place::GroupInboxes(_) => FolderIcon::Folder,
            Place::Unified(unified) => unified_icon(self, accounts, sidebar, unified),
            Place::GroupUnified { folder, .. } => unified_icon(self, accounts, sidebar, folder),
            Place::Folder(id) => {
                let node = self.account_in(accounts).and_then(|a| a.folders.find(*id));
                folders::icon(node.and_then(|n| n.folder.as_ref()))
            }
            Place::Drafts(_) | Place::UnifiedDrafts(_) => FolderIcon::Role(FolderRole::Drafts),
            Place::Outbox(_) | Place::UnifiedOutbox(_) => FolderIcon::Outbox,
            Place::Pinned => FolderIcon::Pinned,
            Place::Smart(_) => FolderIcon::Smart,
        }
    }
}

/// Account ids in `group`, or every account when `group` is `None`.
fn scope_accounts(
    accounts: &[AccountEntry],
    sidebar: &SidebarSettings,
    group: Option<GroupId>,
) -> Vec<AccountId> {
    accounts
        .iter()
        .filter(|entry| group.is_none_or(|id| sidebar.includes(id, entry.account.id)))
        .map(|entry| entry.account.id)
        .collect()
}

/// Whether the scope has accounts to show local folders for: multiple accounts for All Inboxes,
/// or an existing custom group with at least one member account.
fn scope_has_accounts(
    accounts: &[AccountEntry],
    sidebar: &SidebarSettings,
    group: Option<GroupId>,
) -> bool {
    match group {
        None => accounts.len() > 1,
        Some(group) => {
            sidebar.group(group).is_some()
                && accounts
                    .iter()
                    .any(|entry| sidebar.includes(group, entry.account.id))
        }
    }
}

fn unified_label(unified: &UnifiedFolder) -> Text {
    match unified {
        UnifiedFolder::Role(role) => i18n::folder_role(*role),
        UnifiedFolder::Path(_) => unified.leaf().unwrap_or_default().into(),
    }
}

fn unified_icon(
    place: &Place,
    accounts: &[AccountEntry],
    sidebar: &SidebarSettings,
    unified: &UnifiedFolder,
) -> FolderIcon {
    match unified {
        UnifiedFolder::Role(role) => FolderIcon::Role(*role),
        UnifiedFolder::Path(_) => {
            if place
                .folders(accounts, sidebar)
                .iter()
                .any(|f| f.is_user_label())
            {
                FolderIcon::Label
            } else {
                FolderIcon::Folder
            }
        }
    }
}

/// Target location for navigating the mailbox: a [`Place`], or an account's INBOX with
/// a specific message to open. Notifications target the account's INBOX rather than All
/// Inboxes because the message may be too far down to be loaded in All Inboxes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Place(Place),
    Inbox {
        account: AccountId,
        message: Option<MessageId>,
    },
}

impl Destination {
    /// Resolves this destination to a [`Place`] in `accounts` and an optional message ID to open.
    pub fn find(
        self,
        accounts: &[AccountEntry],
        sidebar: &SidebarSettings,
    ) -> Option<(Place, Option<MessageId>)> {
        match self {
            Destination::Place(place) => place.is_in(accounts, sidebar).then_some((place, None)),
            Destination::Inbox { account, message } => {
                let inbox = AccountEntry::find(accounts, account)?
                    .folders
                    .with_role(FolderRole::Inbox)?;
                Some((Place::Folder(inbox.id), message))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Every account's INBOX combined.
    Inboxes,
    /// INBOX of the accounts in a custom group (account ids captured for fetching).
    GroupInboxes {
        group: GroupId,
        accounts: Vec<AccountId>,
    },
    /// Matching folders of every account combined.
    Unified(UnifiedFolder),
    /// Matching folders in a custom group's accounts.
    GroupUnified {
        group: GroupId,
        folder: UnifiedFolder,
        accounts: Vec<AccountId>,
    },
    Folder(FolderId),
    Search(String),
    Drafts(Vec<AccountId>),
    Outbox(Vec<AccountId>),
    /// Locally pinned messages across all accounts.
    Pinned,
    /// Saved local search shown as a virtual folder.
    Smart(SmartFolder),
}

impl Source {
    /// Returns whether this source lists messages (rather than drafts or outbox entries).
    pub fn lists_messages(&self) -> bool {
        matches!(
            self,
            Source::Inboxes
                | Source::GroupInboxes { .. }
                | Source::Unified(_)
                | Source::GroupUnified { .. }
                | Source::Folder(_)
                | Source::Search(_)
                | Source::Pinned
                | Source::Smart(_)
        )
    }

    /// Returns the folder context in which `entry`'s messages are viewed from this source.
    /// On Gmail, moving a message to another label removes this label, and message rows
    /// omit it from their label pills. Returns `None` for searches, drafts, and outbox.
    pub fn shown_in(&self, entry: &AccountEntry) -> Option<FolderId> {
        match self {
            Source::Inboxes => entry.folders.with_role(FolderRole::Inbox).map(|f| f.id),
            Source::GroupInboxes { accounts, .. } => accounts
                .contains(&entry.account.id)
                .then(|| entry.folders.with_role(FolderRole::Inbox).map(|f| f.id))
                .flatten(),
            Source::Unified(unified) => entry.folders.unified_one(unified).map(|f| f.id),
            Source::GroupUnified {
                folder, accounts, ..
            } => accounts
                .contains(&entry.account.id)
                .then(|| entry.folders.unified_one(folder).map(|f| f.id))
                .flatten(),
            Source::Folder(id) => entry.folders.get(*id).map(|f| f.id),
            Source::Search(_)
            | Source::Drafts(_)
            | Source::Outbox(_)
            | Source::Pinned
            | Source::Smart(_) => None,
        }
    }

    /// Computes [`shown_in`](Self::shown_in) once for each account so message rows can look
    /// up their viewed folder.
    pub fn shown_in_each(&self, accounts: &[AccountEntry]) -> HashMap<AccountId, FolderId> {
        let shown_in = |entry: &AccountEntry| Some((entry.account.id, self.shown_in(entry)?));
        accounts.iter().filter_map(shown_in).collect()
    }
}

/// Returns the heading for the message list (the place name or search query).
pub fn list_title(
    source: Option<&Source>,
    place: Option<Place>,
    accounts: &[AccountEntry],
    sidebar: &SidebarSettings,
) -> Text {
    match source {
        Some(Source::Search(text)) => Text::key("list.results_for").arg("query", text),
        Some(Source::Smart(folder)) => folder.name.clone().into(),
        _ => place
            .and_then(|place| place.label(accounts, sidebar))
            .unwrap_or_default(),
    }
}

/// Returns the subtitle for the message list (unread count or outbox waiting status).
pub fn list_note(
    source: Option<&Source>,
    place: Option<Place>,
    accounts: &[AccountEntry],
    sidebar: &SidebarSettings,
) -> Option<Text> {
    match source? {
        Source::Inboxes
        | Source::GroupInboxes { .. }
        | Source::Unified(_)
        | Source::GroupUnified { .. }
        | Source::Folder(_) => {
            let unread = crate::mailbox::folders::unread(place?.folders(accounts, sidebar));
            (unread > 0).then(|| Text::key("list.unread_count").arg("count", unread))
        }
        Source::Outbox(scope) => scope
            .iter()
            .filter_map(|account| AccountEntry::find(accounts, *account))
            .any(|entry| !entry.status.send.is_empty() || entry.status.sync.is_some())
            .then(|| Text::key("list.outbox_waiting_connection")),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccountEntry {
    pub account: Account,
    /// Sender identities for this account, with the default identity first.
    pub identities: Vec<Identity>,
    pub folders: AccountFolders,
    pub drafts: usize,
    /// Messages waiting to be sent (sent entries are removed from the outbox).
    pub outbox: Vec<OutboxEntry>,
    pub status: AccountStatus,
}

impl AccountEntry {
    pub fn new(overview: AccountOverview, status: AccountStatus) -> Self {
        Self {
            account: overview.account,
            identities: overview.identities,
            folders: AccountFolders::new(overview.folders),
            drafts: overview.drafts,
            outbox: overview.outbox,
            status,
        }
    }

    pub fn find(accounts: &[AccountEntry], id: AccountId) -> Option<&AccountEntry> {
        accounts.iter().find(|e| e.account.id == id)
    }

    pub fn outbox_needs_user(&self) -> bool {
        self.outbox.iter().any(|e| e.status.needs_user())
    }

    /// Returns whether this account uses Gmail labels instead of standard IMAP folders.
    pub fn has_labels(&self) -> bool {
        self.account.mode == Some(AccountMode::Gmail)
    }

    pub fn folder_noun(&self) -> &'static str {
        if self.has_labels() { "label" } else { "folder" }
    }

    /// Returns the context menu actions for `folder` (or the account heading when `folder`
    /// is `None`). New creates a child under the target (or at the top level) when
    /// [`can_create_in`](catmail_core::can_create_in) allows it; Rename and Delete appear
    /// only for mutable folders.
    pub fn folder_menu_entries(&self, folder: Option<FolderId>) -> Vec<FolderMenuEntry> {
        let Some(id) = folder else {
            return vec![FolderMenuEntry::New(None)];
        };
        let mut entries = Vec::new();
        if self.folders.can_create_in(id) {
            entries.push(FolderMenuEntry::New(Some(id)));
        }
        if self.folders.can_change(id) {
            entries.extend([FolderMenuEntry::Rename(id), FolderMenuEntry::Delete(id)]);
        }
        entries
    }

    pub fn folder_menu_label(&self, entry: FolderMenuEntry) -> Text {
        Text::key(match entry {
            FolderMenuEntry::New(_) if self.has_labels() => "folder.menu.new_label",
            FolderMenuEntry::New(_) => "folder.menu.new_folder",
            FolderMenuEntry::Rename(_) => "common.rename",
            FolderMenuEntry::Delete(_) => "common.delete",
        })
    }

    /// Returns the dialog title for creating a new folder or label under `parent` (or at
    /// the top level).
    pub fn new_folder_title(&self, parent: Option<FolderId>) -> Text {
        let (in_parent, at_top) = if self.has_labels() {
            ("folder.new_label_in_title", "folder.new_label_title")
        } else {
            ("folder.new_folder_in_title", "folder.new_folder_title")
        };
        match parent.and_then(|id| self.folders.get(id)) {
            Some(parent) => Text::key(in_parent).arg("parent", parent.leaf_name()),
            None => Text::key(at_top),
        }
    }

    /// Returns the folder (including non-selectable hierarchy nodes) if the user can
    /// rename or delete it.
    pub fn changeable_folder(&self, id: FolderId) -> Option<&Folder> {
        self.folders.get(id).filter(|_| self.folders.can_change(id))
    }

    /// Builds the confirmation prompt and error summary for deleting `id`, if the user can
    /// delete it. Folder deletion cannot be undone; deleting a Gmail label only removes the
    /// label from its messages.
    pub fn folder_deletion(&self, id: FolderId) -> Option<FolderDeletion> {
        let folder = self.changeable_folder(id)?;
        // On Gmail, every mutable folder is a user label.
        let label = self.has_labels();
        let consequence = Text::key(match (label, self.folders.has_subfolders(id)) {
            (true, false) => "folder.delete.label_desc",
            (true, true) => "folder.delete.nested_label_desc",
            (false, false) => "folder.delete.folder_desc",
            (false, true) => "folder.delete.nested_folder_desc",
        });
        Some(FolderDeletion {
            confirm: Confirm {
                title: Text::key("folder.delete_title").arg("name", folder.leaf_name()),
                description: consequence,
                action: Text::key("common.delete"),
            },
            failure: Text::key(if label {
                "error.delete_label"
            } else {
                "error.delete_folder"
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderMenuEntry {
    /// Create a new subfolder under the given parent, or at the top level if `None`.
    New(Option<FolderId>),
    Rename(FolderId),
    Delete(FolderId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderDeletion {
    /// Confirmation prompt describing the deletion impact.
    pub confirm: Confirm,
    /// Error summary shown if deletion fails (for example, "Couldn't delete the folder").
    pub failure: Text,
}

/// Single-line connection error summary for the first account that cannot sync or send.
/// Active sync progress is shown by the Sync button rather than this note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionNote {
    text: Text,
    remedy: Option<Remedy>,
}

/// User action that resolves a [`ConnectionNote`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remedy {
    /// Re-authorize the account in the browser because its OAuth session expired.
    SignInAgain(AccountId),
    /// Prompt for a new password because the stored password is missing or rejected.
    Password(PasswordOf),
}

impl Remedy {
    /// Returns the button label for this remedy.
    pub fn label(self) -> Text {
        Text::key(match self {
            Self::SignInAgain(_) => "sidebar.sign_in_again",
            Self::Password(_) => "sidebar.enter_password",
        })
    }
}

impl ConnectionNote {
    pub fn text(&self) -> &Text {
        &self.text
    }

    /// Returns the user action that resolves this problem, if one is available.
    pub fn remedy(&self) -> Option<Remedy> {
        self.remedy
    }
}

/// Returns a password remedy for an account-level auth failure, or `None` for OAuth accounts.
fn account_password(entry: &AccountEntry) -> Option<Remedy> {
    PasswordOf::of_account(&entry.account).map(Remedy::Password)
}

pub fn connection_note(accounts: &[AccountEntry]) -> Option<ConnectionNote> {
    accounts.iter().find_map(|entry| {
        let email = &entry.account.email;
        let status = &entry.status;
        if let Some(problem) = &status.sync {
            let text = match problem.error.kind {
                ErrorKind::Auth => Text::key("connection.cant_sign_in").arg("email", email),
                ErrorKind::Reauthorize => crate::login::sign_in_again_title(email),
                ErrorKind::Network => Text::key("connection.cant_reach").arg("email", email),
                ErrorKind::OverLimit => Text::key("connection.over_limit").arg("email", email),
                _ => Text::key("connection.cant_sync").arg("email", email),
            };
            let remedy = match problem.error.kind {
                ErrorKind::Reauthorize => Some(Remedy::SignInAgain(entry.account.id)),
                // A rejected OAuth access token cannot be fixed by entering a password.
                ErrorKind::Auth => account_password(entry),
                _ => None,
            };
            return Some(ConnectionNote { text, remedy });
        }
        // SMTP may detect an expired OAuth session while the IMAP connection is still open.
        if status.send.iter().any(|p| p.problem.needs_sign_in()) {
            return Some(ConnectionNote {
                text: crate::login::sign_in_again_title(email),
                remedy: Some(Remedy::SignInAgain(entry.account.id)),
            });
        }
        // List all sender addresses whose SMTP server failed.
        (!status.send.is_empty()).then(|| {
            let addresses = Text::list(status.send.iter().map(|p| p.email.as_str()));
            // Offer a password prompt for the first failed identity with a password (falling
            // back to the account password), skipping OAuth failures.
            let mut rejected = status.send.iter().filter(|p| p.problem.login_rejected());
            let remedy = rejected.find_map(|p| {
                let identity = entry.identities.iter().find(|i| i.id == p.identity)?;
                PasswordOf::sending(&entry.account, identity).map(Remedy::Password)
            });
            ConnectionNote {
                text: Text::key("connection.cant_send_from").arg("addresses", addresses),
                remedy,
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use catmail_core::{FolderRole, UNIFIED_PATH_SEP};

    use super::*;
    use crate::fixtures::{account, folder, gmail, gmail_folder, identity, standard};
    use crate::settings::sidebar::SidebarSettings;

    fn problem(kind: ErrorKind) -> catmail_core::ServerProblem {
        catmail_core::ServerProblem {
            error: catmail_core::ReportedError {
                kind,
                message: "no".into(),
                transient: false,
            },
            since: 0,
            failures: 1,
        }
    }

    #[test]
    fn a_sign_in_over_is_offered_again_whichever_found_it() {
        use catmail_core::{IdentityId, SendProblem};
        let mut entry = standard(1);
        let email = entry.account.email.clone();
        let send = |kind| SendProblem {
            identity: IdentityId(1),
            email: email.clone(),
            problem: problem(kind),
        };

        entry.status.send = vec![send(ErrorKind::Network)];
        let note = connection_note(std::slice::from_ref(&entry)).unwrap();
        assert_eq!(
            note.text(),
            &Text::key("connection.cant_send_from").arg("addresses", Text::list([&email]))
        );
        assert_eq!(note.remedy(), None);

        let again = Some(Remedy::SignInAgain(AccountId(1)));
        entry.status.send = vec![send(ErrorKind::Reauthorize)];
        let note = connection_note(std::slice::from_ref(&entry)).unwrap();
        assert_eq!(note.text(), &crate::login::sign_in_again_title(&email));
        assert_eq!(note.remedy(), again);

        entry.status.send.clear();
        entry.status.sync = Some(problem(ErrorKind::Reauthorize));
        let note = connection_note(std::slice::from_ref(&entry)).unwrap();
        assert_eq!(note.remedy(), again);
    }

    #[test]
    fn a_rejected_password_is_asked_for_again_of_whose_login_it_is() {
        use catmail_core::{AccountAuth, IdentityId, OAuthProvider, SendProblem};
        let send = |id, kind| SendProblem {
            identity: IdentityId(id),
            email: format!("address{id}@example.com"),
            problem: problem(kind),
        };
        let mut entry = standard(1);
        // Identity 1 shares the account login; identity 2 has its own SMTP credentials.
        entry.identities = vec![
            identity(1, 1, "address1@example.com"),
            identity(2, 1, "address2@example.com"),
        ];
        let remedy = |entry: &AccountEntry| {
            let note = connection_note(std::slice::from_ref(entry)).unwrap();
            note.remedy()
        };
        let of_account = Remedy::Password(PasswordOf::Account(AccountId(1)));
        let account = Some(of_account);

        entry.status.sync = Some(problem(ErrorKind::Auth));
        assert_eq!(remedy(&entry), account);
        assert_eq!(of_account.label(), Text::key("sidebar.enter_password"));
        entry.status.sync = Some(problem(ErrorKind::Network));
        assert_eq!(remedy(&entry), None);

        // SMTP auth failure on identity 2 prompts for identity 2's password.
        entry.status.sync = None;
        entry.status.send = vec![send(1, ErrorKind::Network), send(2, ErrorKind::Auth)];
        let own = PasswordOf::Identity(AccountId(1), IdentityId(2));
        let email = |of: PasswordOf| of.email(&entry.account, &entry.identities);
        assert_eq!(email(own), Some("address2@example.com"));
        assert_eq!(
            email(PasswordOf::Account(AccountId(1))),
            Some("user1@example.com")
        );
        let of_account_login = PasswordOf::Identity(AccountId(1), IdentityId(1));
        assert_eq!(email(of_account_login), None, "it has none of its own");
        let own = Remedy::Password(own);
        assert_eq!(remedy(&entry), Some(own));
        entry.status.send = vec![send(1, ErrorKind::Auth)];
        assert_eq!(remedy(&entry), account, "it sends with the account's login");

        // Rejected OAuth credentials do not offer a password prompt.
        entry.account.auth = AccountAuth::OAuth(OAuthProvider::Google);
        assert_eq!(remedy(&entry), None);
        entry.status.sync = Some(problem(ErrorKind::Auth));
        assert_eq!(remedy(&entry), None);
        // Custom SMTP identities on an OAuth account still use their own passwords.
        entry.status.sync = None;
        entry.status.send = vec![send(2, ErrorKind::Auth)];
        assert_eq!(remedy(&entry), Some(own));
        // An account-level SMTP failure before a custom identity must not hide the
        // identity's password prompt.
        entry.status.send = vec![send(1, ErrorKind::Auth), send(2, ErrorKind::Auth)];
        assert_eq!(remedy(&entry), Some(own));
    }

    #[test]
    fn a_place_is_named_and_drawn_as_the_sidebar_shows_it() {
        let accounts = [
            standard(1),
            gmail(
                2,
                vec![gmail_folder(21, 2, "INBOX"), gmail_folder(22, 2, "Work")],
            ),
            account(3, vec![folder(31, 3, "Projects/2026")]),
        ];
        let mut sidebar = SidebarSettings::default();
        let work = sidebar.create_group("Work".into());
        sidebar.toggle_account(work, AccountId(2));
        let (inbox, sent) = (FolderId(11), FolderId(12));
        let unified_sent = UnifiedFolder::Role(FolderRole::Sent);
        let unified_work = UnifiedFolder::Path("Work".into());
        let unified_2026 = UnifiedFolder::Path(format!("Projects{UNIFIED_PATH_SEP}2026"));
        #[rustfmt::skip]
        let cases = [
            (Place::Inboxes, Text::key("folder.all_inboxes"), FolderIcon::Inboxes),
            (Place::GroupInboxes(work), "Work".into(), FolderIcon::Folder),
            (Place::Unified(unified_sent.clone()), i18n::folder_role(FolderRole::Sent), FolderIcon::Role(FolderRole::Sent)),
            (Place::GroupUnified { group: work, folder: unified_sent.clone() }, i18n::folder_role(FolderRole::Sent), FolderIcon::Role(FolderRole::Sent)),
            (Place::Unified(unified_work.clone()), "Work".into(), FolderIcon::Label),
            (Place::Unified(unified_2026.clone()), "2026".into(), FolderIcon::Folder),
            (Place::Folder(inbox), i18n::folder_role(FolderRole::Inbox), FolderIcon::Role(FolderRole::Inbox)),
            (Place::Folder(sent), i18n::folder_role(FolderRole::Sent), FolderIcon::Role(FolderRole::Sent)),
            (Place::Folder(FolderId(22)), "Work".into(), FolderIcon::Label),
            (Place::Folder(FolderId(31)), "2026".into(), FolderIcon::Folder),
            (Place::Drafts(AccountId(1)), i18n::folder_role(FolderRole::Drafts), FolderIcon::Role(FolderRole::Drafts)),
            (Place::Outbox(AccountId(1)), Text::key("folder.outbox"), FolderIcon::Outbox),
            (Place::UnifiedDrafts(None), i18n::folder_role(FolderRole::Drafts), FolderIcon::Role(FolderRole::Drafts)),
            (Place::UnifiedOutbox(Some(work)), Text::key("folder.outbox"), FolderIcon::Outbox),
        ];
        for (place, label, icon) in cases {
            assert_eq!(place.label(&accounts, &sidebar), Some(label), "{place:?}");
            assert_eq!(place.icon(&accounts, &sidebar), icon, "{place:?}");
        }
        assert_eq!(
            Place::Unified(unified_sent.clone())
                .folders(&accounts, &sidebar)
                .iter()
                .map(|f| f.id)
                .collect::<Vec<_>>(),
            [FolderId(12)]
        );
        assert_eq!(
            Place::GroupInboxes(work)
                .folders(&accounts, &sidebar)
                .iter()
                .map(|f| f.id)
                .collect::<Vec<_>>(),
            [FolderId(21)]
        );
        assert_eq!(
            Place::GroupUnified {
                group: work,
                folder: unified_sent.clone(),
            }
            .folders(&accounts, &sidebar)
            .iter()
            .map(|f| f.id)
            .collect::<Vec<_>>(),
            Vec::<FolderId>::new()
        );
        assert_eq!(
            Place::Unified(unified_work.clone())
                .folders(&accounts, &sidebar)
                .iter()
                .map(|f| f.id)
                .collect::<Vec<_>>(),
            [FolderId(22)]
        );
        assert_eq!(
            Place::Unified(unified_2026.clone())
                .folders(&accounts, &sidebar)
                .iter()
                .map(|f| f.id)
                .collect::<Vec<_>>(),
            [FolderId(31)]
        );
        assert_eq!(
            Place::Unified(unified_2026).source(&accounts, &sidebar),
            Source::Unified(UnifiedFolder::Path(format!(
                "Projects{UNIFIED_PATH_SEP}2026"
            )))
        );
        assert_eq!(
            Place::UnifiedDrafts(None).source(&accounts, &sidebar),
            Source::Drafts(vec![AccountId(1), AccountId(2), AccountId(3)])
        );
        assert_eq!(
            Place::UnifiedDrafts(Some(work)).source(&accounts, &sidebar),
            Source::Drafts(vec![AccountId(2)])
        );
        assert_eq!(
            Place::UnifiedOutbox(Some(work)).source(&accounts, &sidebar),
            Source::Outbox(vec![AccountId(2)])
        );
        assert_eq!(
            Place::Drafts(AccountId(1)).source(&accounts, &sidebar),
            Source::Drafts(vec![AccountId(1)])
        );
        assert_eq!(
            Place::GroupUnified {
                group: work,
                folder: unified_sent,
            }
            .source(&accounts, &sidebar),
            Source::GroupUnified {
                group: work,
                folder: UnifiedFolder::Role(FolderRole::Sent),
                accounts: vec![AccountId(2)],
            }
        );
        assert_eq!(Place::Folder(FolderId(99)).label(&accounts, &sidebar), None);
        assert_eq!(
            Place::Folder(FolderId(99)).icon(&accounts, &sidebar),
            FolderIcon::Folder
        );
    }
}
