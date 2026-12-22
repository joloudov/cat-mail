//! Sidebar model: folder groups, collapse state, account loading, and draft-count tracking.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use catmail_core::{
    AccountId, AccountOverview, AccountStatus, FolderId, FolderRole, MessageId, UNIFIED_PATH_SEP,
    UnifiedFolder,
};

use super::{AccountEntry, Destination, Place};
use crate::coalesce::Coalesce;
use crate::i18n::Text;
use crate::mailbox::folders::{self, AccountFolders, FolderIcon, FolderNode};
use crate::settings::sidebar::{GroupId, RootSection, SidebarSettings};

/// Tracks which accounts and folder subtrees are expanded or collapsed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folds {
    /// Explicit user collapse/expand overrides per account; see
    /// [`account_open`](Self::account_open) for defaults.
    accounts: HashMap<AccountId, bool>,
    /// Folder item keys collapsed by the user (all folders start expanded).
    folders: HashSet<String>,
    /// Expands all accounts by default instead of only a single account.
    pub unfold_all: bool,
}

impl Folds {
    /// Returns whether `account`'s places are expanded in the sidebar.
    /// Defaults to expanded when there is only one account or [`unfold_all`](Self::unfold_all)
    /// is set.
    pub fn account_open(&self, accounts: &[AccountEntry], account: AccountId) -> bool {
        let unfolded = || accounts.len() == 1 || self.unfold_all;
        self.accounts
            .get(&account)
            .copied()
            .unwrap_or_else(unfolded)
    }

    /// Sets `account`'s expanded state after the user toggles its heading or selects a place.
    pub fn set_account_open(&mut self, account: AccountId, open: bool) {
        self.accounts.insert(account, open);
    }

    pub fn toggle_folder(&mut self, key: &str) {
        if !self.folders.remove(key) {
            self.folders.insert(key.to_owned());
        }
    }
}

/// Sidebar section: either All Inboxes alone, or an account heading with its places
/// and optional Gmail labels.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub key: String,
    pub heading: Option<Heading>,
    /// Navigation items for this group (empty while collapsed).
    pub items: Rc<[Item]>,
    /// Gmail user labels for this account (empty while collapsed).
    pub labels: Rc<[Item]>,
}

/// Account header row that toggles collapsing its places.
#[derive(Debug, Clone, PartialEq)]
pub struct Heading {
    pub account: AccountId,
    pub email: String,
    /// True for the first account, which has no top gap below the Accounts header.
    pub first: bool,
    /// Account-level warning shown even while collapsed (for example, hidden All Mail).
    pub note: Option<Text>,
    pub open: bool,
}

/// Sidebar row representing a [`Place`] or a non-selectable folder hierarchy level.
/// Child slices are reference-counted so groups clone cheaply.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub key: String,
    pub label: Text,
    pub icon: FolderIcon,
    /// Destination selected on click, or `None` for non-selectable hierarchy nodes.
    pub place: Option<Place>,
    /// Owning account for context menus (`None` for All Inboxes).
    pub account: Option<AccountId>,
    /// Target folder for context menus.
    pub folder: Option<FolderId>,
    /// Unread, draft, or outbox count (0 hides the badge).
    pub count: usize,
    /// True for message folders, whose unread count stays visible even when not selected or hovered.
    pub always_count: bool,
    /// True when the outbox contains entries requiring user attention.
    pub attention: bool,
    /// Expansion state of child folders, or `None` when there are no subfolders.
    pub open: Option<bool>,
    /// Subfolders kept on the item so views can collapse or expand without rebuilding.
    pub children: Rc<[Item]>,
}

impl Item {
    fn new(key: String, label: impl Into<Text>, icon: FolderIcon) -> Self {
        Self {
            key,
            label: label.into(),
            icon,
            place: None,
            account: None,
            folder: None,
            count: 0,
            always_count: false,
            attention: false,
            open: None,
            children: Rc::default(),
        }
    }

    fn place(place: Place, label: impl Into<Text>, icon: FolderIcon, count: usize) -> Self {
        let key = match &place {
            Place::Inboxes => "inboxes".to_owned(),
            Place::GroupInboxes(group) => format!("group-{group}"),
            Place::Unified(unified) => format!("unified-{}", unified.key()),
            Place::GroupUnified { group, folder } => {
                format!("group-{group}-unified-{}", folder.key())
            }
            Place::Folder(id) => format!("folder-{id}"),
            Place::Drafts(account) => format!("drafts-{account}"),
            Place::Outbox(account) => format!("outbox-{account}"),
            Place::UnifiedDrafts(group) => match group {
                Some(group) => format!("group-{group}-unified-drafts"),
                None => "unified-drafts".to_owned(),
            },
            Place::UnifiedOutbox(group) => match group {
                Some(group) => format!("group-{group}-unified-outbox"),
                None => "unified-outbox".to_owned(),
            },
            Place::Pinned => "pinned".to_owned(),
            Place::Smart(id) => format!("smart-{id}"),
        };
        Self {
            place: Some(place),
            count,
            ..Self::new(key, label, icon)
        }
    }

    /// Builds an item for a non-folder [`Place`] using its label and icon.
    fn of(
        place: Place,
        accounts: &[AccountEntry],
        sidebar: &SidebarSettings,
        count: usize,
    ) -> Self {
        let label = place.label(accounts, sidebar).unwrap_or_default();
        let icon = place.icon(accounts, sidebar);
        Self::place(place, label, icon, count)
    }
}

/// Builds sidebar groups in top-to-bottom order: reorderable roots (All Inboxes and custom
/// account groups), followed by the accounts in their fixed order.
pub fn sidebar_groups(
    accounts: &[AccountEntry],
    folds: &Folds,
    sidebar: &SidebarSettings,
) -> Vec<Group> {
    let mut groups = Vec::new();
    for root in sidebar.root_order() {
        match root {
            RootSection::AllInboxes => {
                if Place::Inboxes.is_in(accounts, sidebar) {
                    let mut inbox = Item::place(
                        Place::Inboxes,
                        Text::key("folder.all_inboxes"),
                        FolderIcon::Inboxes,
                        0,
                    );
                    let unified = unified_items(accounts, folds, sidebar, None);
                    if !unified.is_empty() {
                        inbox.open = Some(sidebar.all_inboxes_open);
                        inbox.children = unified.into();
                    }
                    groups.push(Group {
                        key: "inboxes".to_owned(),
                        heading: None,
                        items: Rc::new([inbox]),
                        labels: Rc::default(),
                    });
                }
            }
            RootSection::Group(id) => {
                let Some(group) = sidebar.group(id) else {
                    continue;
                };
                let mut root = Item::place(
                    Place::GroupInboxes(id),
                    group.name.clone(),
                    FolderIcon::Folder,
                    0,
                );
                let unified = unified_items(accounts, folds, sidebar, Some(id));
                if !unified.is_empty() {
                    root.open = Some(sidebar.group_open(id));
                    root.children = unified.into();
                }
                groups.push(Group {
                    key: format!("group-{id}"),
                    heading: None,
                    items: Rc::new([root]),
                    labels: Rc::default(),
                });
            }
        }
    }
    // Smart folders are fixed local views listed between the reorderable roots and Pin.
    if !sidebar.smart_folders.is_empty() && !accounts.is_empty() {
        let items: Vec<Item> = sidebar
            .smart_folders
            .iter()
            .map(|folder| Item::of(Place::Smart(folder.id), accounts, sidebar, 0))
            .collect();
        groups.push(Group {
            key: "smart-folders".to_owned(),
            heading: None,
            items: items.into(),
            labels: Rc::default(),
        });
    }
    // A separate Pin folder for locally pinned messages.
    if !accounts.is_empty() {
        let pinned = Item::of(Place::Pinned, accounts, sidebar, 0);
        groups.push(Group {
            key: "pinned".to_owned(),
            heading: None,
            items: Rc::new([pinned]),
            labels: Rc::default(),
        });
    }
    for (ix, entry) in accounts.iter().enumerate() {
        let account = entry.account.id;
        let open = folds.account_open(accounts, account);
        let (items, labels) = places(accounts, entry, folds, sidebar);
        groups.push(Group {
            key: format!("account-{account}"),
            heading: Some(Heading {
                account,
                email: entry.account.email.clone(),
                first: ix == 0,
                note: entry
                    .account
                    .all_mail_hidden()
                    .then(|| Text::key("sidebar.all_mail_hidden")),
                open,
            }),
            items,
            labels,
        });
    }
    groups
}

/// One level in the unified folder hierarchy under All Inboxes or a custom group.
struct UnifiedLevel {
    label: String,
    /// Normalized path key up to this level, used to build placeholder keys.
    path: String,
    unified: Option<UnifiedFolder>,
    children: Vec<UnifiedLevel>,
}

/// Builds the unified folder items listed under All Inboxes (`group = None`) or under a
/// custom account group: combined local Drafts and Outbox first, then role folders in role
/// order, then custom folders and labels nested by their normalized paths.
fn unified_items(
    accounts: &[AccountEntry],
    folds: &Folds,
    sidebar: &SidebarSettings,
    group: Option<GroupId>,
) -> Vec<Item> {
    let scoped: Vec<&AccountEntry> = accounts
        .iter()
        .filter(|entry| group.is_none_or(|id| sidebar.includes(id, entry.account.id)))
        .collect();
    if scoped.is_empty() {
        return Vec::new();
    }
    let mut items = Vec::new();
    // List Inbox explicitly for All Inboxes and custom groups alike; the root row still
    // selects the same combined inbox, and the folder gives it a scoped counter and menu.
    items.push(unified_item(
        accounts,
        sidebar,
        group,
        UnifiedFolder::Role(FolderRole::Inbox),
    ));
    // Drafts and Outbox are combined local places here.
    let drafts: usize = scoped.iter().map(|entry| entry.drafts).sum();
    items.push(local_item(
        Place::UnifiedDrafts(group),
        accounts,
        sidebar,
        drafts,
        false,
    ));
    let outbox = scoped.iter().map(|entry| entry.outbox.len()).sum::<usize>();
    if outbox > 0 {
        let attention = scoped.iter().any(|entry| entry.outbox_needs_user());
        items.push(local_item(
            Place::UnifiedOutbox(group),
            accounts,
            sidebar,
            outbox,
            attention,
        ));
    }
    let mut roles = Vec::new();
    let mut paths = Vec::new();
    let mut seen_roles = HashSet::new();
    let mut seen_paths = HashSet::new();
    for entry in &scoped {
        for node in entry.folders.nodes() {
            let Some(folder) = node.selectable() else {
                continue;
            };
            match UnifiedFolder::of(folder) {
                // Inbox is the root/listed above; Drafts is combined above.
                UnifiedFolder::Role(FolderRole::Inbox | FolderRole::Drafts) => {}
                UnifiedFolder::Role(role) => {
                    if seen_roles.insert(role) {
                        roles.push(role);
                    }
                }
                path @ UnifiedFolder::Path(_) => {
                    if seen_paths.insert(path.clone()) {
                        paths.push(path);
                    }
                }
            }
        }
    }
    roles.sort_by_key(|role| folders::role_order(*role));
    items.extend(
        roles
            .into_iter()
            .map(|role| unified_item(accounts, sidebar, group, UnifiedFolder::Role(role))),
    );
    let levels = unified_levels(&paths);
    items.extend(unified_level_items(accounts, levels, folds, sidebar, group));
    items
}

/// Builds a combined local place item (Drafts or Outbox) shown under All Inboxes or a group.
fn local_item(
    place: Place,
    accounts: &[AccountEntry],
    sidebar: &SidebarSettings,
    count: usize,
    attention: bool,
) -> Item {
    let label = place.label(accounts, sidebar).unwrap_or_default();
    let icon = place.icon(accounts, sidebar);
    Item {
        attention,
        ..Item::place(place, label, icon, count)
    }
}

/// Inserts normalized folder paths into a hierarchy of unified levels, preserving order.
fn unified_levels(paths: &[UnifiedFolder]) -> Vec<UnifiedLevel> {
    let mut roots = Vec::new();
    for unified in paths {
        let UnifiedFolder::Path(key) = unified else {
            continue;
        };
        let segments: Vec<_> = key.split(UNIFIED_PATH_SEP).collect();
        let (leaf, parents) = segments.split_last().expect("split yields one segment");
        let mut level = &mut roots;
        let mut prefix = String::new();
        for parent in parents {
            if !prefix.is_empty() {
                prefix.push(UNIFIED_PATH_SEP);
            }
            prefix.push_str(parent);
            let ix = match level.iter().position(|n: &UnifiedLevel| n.label == *parent) {
                Some(ix) => ix,
                None => {
                    level.push(UnifiedLevel {
                        label: (*parent).to_owned(),
                        path: prefix.clone(),
                        unified: None,
                        children: Vec::new(),
                    });
                    level.len() - 1
                }
            };
            level = &mut level[ix].children;
        }
        match level
            .iter_mut()
            .find(|n| n.label == *leaf && n.unified.is_none())
        {
            Some(node) => node.unified = Some(unified.clone()),
            None => level.push(UnifiedLevel {
                label: (*leaf).to_owned(),
                path: key.clone(),
                unified: Some(unified.clone()),
                children: Vec::new(),
            }),
        }
    }
    roots
}

/// Builds sidebar items from unified levels, attaching children and tracking expansion.
fn unified_level_items(
    accounts: &[AccountEntry],
    levels: Vec<UnifiedLevel>,
    folds: &Folds,
    sidebar: &SidebarSettings,
    group: Option<GroupId>,
) -> Vec<Item> {
    levels
        .into_iter()
        .map(|level| {
            let mut item = match level.unified {
                Some(unified) => unified_item(accounts, sidebar, group, unified),
                None => {
                    let key = match group {
                        Some(id) => format!("group-{id}-unified-level-{}", level.path),
                        None => format!("unified-level-{}", level.path),
                    };
                    Item::new(key, level.label, FolderIcon::Folder)
                }
            };
            if !level.children.is_empty() {
                item.open = Some(!folds.folders.contains(&item.key));
                item.children =
                    unified_level_items(accounts, level.children, folds, sidebar, group).into();
            }
            item
        })
        .collect()
}

/// Builds an item for a unified folder with its aggregated unread count and display icon.
fn unified_item(
    accounts: &[AccountEntry],
    sidebar: &SidebarSettings,
    group: Option<GroupId>,
    folder: UnifiedFolder,
) -> Item {
    let place = match group {
        Some(group) => Place::GroupUnified { group, folder },
        None => Place::Unified(folder),
    };
    let count = place
        .folders(accounts, sidebar)
        .iter()
        .map(|f| f.unread_count as usize)
        .sum();
    let label = place.label(accounts, sidebar).unwrap_or_default();
    let icon = place.icon(accounts, sidebar);
    Item {
        always_count: true,
        ..Item::place(place, label, icon, count)
    }
}

/// Builds an account's place items and Gmail label items.
/// Order: Inbox, Drafts, Outbox (if non-empty), remaining role folders, then other folders.
fn places(
    accounts: &[AccountEntry],
    entry: &AccountEntry,
    folds: &Folds,
    sidebar: &SidebarSettings,
) -> (Rc<[Item]>, Rc<[Item]>) {
    let account = entry.account.id;
    let path = format!("{account}");
    let item = |node| folder_item(account, &entry.folders, node, &path, folds);
    let mut items = Vec::new();
    let mut roles = entry.folders.roles.iter();
    // Place INBOX first whenever present.
    if let Some(inbox) = entry
        .folders
        .roles
        .first()
        .filter(|n| n.role() == Some(FolderRole::Inbox))
    {
        items.push(item(inbox));
        roles.next();
    }
    items.push(Item {
        account: Some(account),
        ..Item::of(Place::Drafts(account), accounts, sidebar, entry.drafts)
    });
    if !entry.outbox.is_empty() {
        items.push(Item {
            account: Some(account),
            attention: entry.outbox_needs_user(),
            ..Item::of(
                Place::Outbox(account),
                accounts,
                sidebar,
                entry.outbox.len(),
            )
        });
    }
    items.extend(roles.chain(&entry.folders.others).map(item));
    let labels = entry.folders.labels.iter().map(item).collect();
    (items.into(), labels)
}

/// Builds a sidebar item for `node` and its descendants.
/// `path` tracks ancestor labels to generate unique keys for unlisted hierarchy levels.
fn folder_item(
    account: AccountId,
    folders: &AccountFolders,
    node: &FolderNode,
    path: &str,
    folds: &Folds,
) -> Item {
    let path = format!("{path}/{}", node.label);
    let label = folders.node_label(node);
    let icon = folders::icon(node.folder.as_ref());
    let mut item = match node.selectable() {
        Some(folder) => Item::place(
            Place::Folder(folder.id),
            label,
            icon,
            folder.unread_count as usize,
        ),
        None => Item::new(format!("level-{path}"), label, icon),
    };
    item.account = Some(account);
    item.folder = node.folder.as_ref().map(|f| f.id);
    item.always_count = true;
    if !node.children.is_empty() {
        item.open = Some(!folds.folders.contains(&item.key));
        item.children = (node.children.iter())
            .map(|child| folder_item(account, folders, child, &path, folds))
            .collect();
    }
    item
}

/// Coordinates account overview reloads (`MailClient::overview`), draft count ordering,
/// and navigation requests received before the first overview finishes loading.
#[derive(Debug)]
pub struct SidebarModel {
    reading: Coalesce,
    draft_counts: DraftCounts,
    /// Pending navigation or compose requests received before the initial read; consumed on load.
    waiting: Option<Waiting>,
}

impl Default for SidebarModel {
    fn default() -> Self {
        Self {
            reading: Coalesce::default(),
            draft_counts: DraftCounts::default(),
            waiting: Some(Waiting::default()),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Waiting {
    to: Option<Destination>,
    compose: bool,
}

/// Sequences draft count updates against sidebar overview loads so stale counts arriving
/// late never overwrite newer draft counts.
#[derive(Debug, Default, Clone)]
struct DraftCounts {
    /// Generation counter per account, incremented on `DraftsChanged` and missed events.
    changes: HashMap<AccountId, u64>,
}

impl DraftCounts {
    /// Records a draft change for `account` and returns its sequence number.
    fn changed(&mut self, account: AccountId) -> u64 {
        let change = self.changes.entry(account).or_default();
        *change += 1;
        *change
    }

    /// Invalidates all in-flight per-account draft counts when events are missed.
    /// Must be called before starting the recovery overview read so the new read is not
    /// marked stale.
    fn missed(&mut self) {
        for change in self.changes.values_mut() {
            *change += 1;
        }
    }

    /// Returns whether an in-flight per-account count for `change` is still current.
    fn is_latest(&self, account: AccountId, change: u64) -> bool {
        self.changes.get(&account).copied().unwrap_or_default() == change
    }

    /// Returns whether an overview read started at `then` still has the latest draft
    /// count for `account`.
    fn read_is_latest(&self, then: &Self, account: AccountId) -> bool {
        self.changes.get(&account) == then.changes.get(&account)
    }
}

/// Token representing an in-flight account overview read for [`SidebarModel::loaded`].
#[derive(Debug)]
pub struct Read(DraftCounts);

/// Result of applying an account overview load.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub accounts: Vec<AccountEntry>,
    pub selection: Selection,
    /// Message ID to open once loaded (when navigating from a notification).
    pub reveal: Option<MessageId>,
    /// True if a compose window was requested before the initial overview loaded.
    pub compose: bool,
}

/// How sidebar selection should update after loading accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Keep,
    /// Keep the selected place, but refresh the message list because its underlying
    /// folder set changed (for example, an account added to All Inboxes).
    KeepAndRefresh,
    /// Navigate to a requested destination, or fall back to the default starting place
    /// when no selection exists or the previous selection disappeared.
    Go(Option<Place>),
}

impl SidebarModel {
    /// Marks in-flight draft counts stale after missed events. Call before starting a reload.
    pub fn missed_events(&mut self) {
        self.draft_counts.missed();
    }

    /// Starts an overview read if idle, or queues a follow-up read if one is already running.
    pub fn start_read(&mut self) -> Option<Read> {
        self.reading
            .start()
            .then(|| Read(self.draft_counts.clone()))
    }

    /// Completes the active overview read and returns whether another read is queued.
    pub fn finish_read(&mut self) -> bool {
        self.reading.finish()
    }

    /// Applies `overviews` from `read` against currently `shown` accounts and `place`.
    /// `status` supplies the latest connection status at completion time so it is never
    /// older than the triggering event. Returns `None` if nothing displayed changed.
    pub fn loaded(
        &mut self,
        read: Read,
        overviews: Vec<AccountOverview>,
        status: impl Fn(AccountId) -> AccountStatus,
        shown: Option<&[AccountEntry]>,
        place: Option<Place>,
        sidebar: &SidebarSettings,
    ) -> Option<Loaded> {
        let accounts: Vec<_> = overviews
            .into_iter()
            .map(|overview| {
                let id = overview.account.id;
                let mut entry = AccountEntry::new(overview, status(id));
                // Preserve the displayed draft count if a newer change occurred mid-read.
                if !self.draft_counts.read_is_latest(&read.0, id)
                    && let Some(drafts) = shown
                        .and_then(|a| AccountEntry::find(a, id))
                        .map(|e| e.drafts)
                {
                    entry.drafts = drafts;
                }
                entry
            })
            .collect();
        if shown == Some(&accounts[..]) {
            return None;
        }
        let waiting = self.waiting.take().unwrap_or_default();
        let going = waiting.to.and_then(|to| to.find(&accounts, sidebar));
        let still_there = place
            .as_ref()
            .is_some_and(|place| place.is_in(&accounts, sidebar));
        let folders = |accounts: &[AccountEntry]| -> Vec<FolderId> {
            let folders = place
                .as_ref()
                .map(|p| p.folders(accounts, sidebar))
                .unwrap_or_default();
            folders.iter().map(|f| f.id).collect()
        };
        let (selection, reveal) = match going {
            Some((place, message)) => (Selection::Go(Some(place)), message),
            None if !still_there => (Selection::Go(Place::start(&accounts)), None),
            None if folders(shown.unwrap_or_default()) != folders(&accounts) => {
                (Selection::KeepAndRefresh, None)
            }
            None => (Selection::Keep, None),
        };
        Some(Loaded {
            selection,
            reveal,
            compose: waiting.compose,
            accounts,
        })
    }

    /// Resolves `to` immediately against `shown`, or queues it until the initial overview loads.
    pub fn go_to(
        &mut self,
        to: Destination,
        shown: &[AccountEntry],
        sidebar: &SidebarSettings,
    ) -> Option<(Place, Option<MessageId>)> {
        if let Some(waiting) = &mut self.waiting {
            waiting.to = Some(to);
            return None;
        }
        to.find(shown, sidebar)
    }

    /// Returns true if a compose window can open now, or defers it until initial load
    /// completes ([`Loaded::compose`]).
    pub fn compose(&mut self) -> bool {
        match &mut self.waiting {
            Some(waiting) => {
                waiting.compose = true;
                false
            }
            None => true,
        }
    }

    /// Records a `DraftsChanged` event for `account` and returns its sequence number.
    pub fn drafts_changed(&mut self, account: AccountId) -> u64 {
        self.draft_counts.changed(account)
    }

    /// Returns whether the per-account draft count for `change` is still the latest.
    pub fn is_latest_count(&self, account: AccountId, change: u64) -> bool {
        self.draft_counts.is_latest(account, change)
    }
}

#[cfg(test)]
mod tests {
    use catmail_core::OutboxStatus;

    use super::*;
    use crate::fixtures::{
        account, folder, gmail, gmail_folder, outbox_entry, standard_overview, unread,
    };

    /// Renders visible sidebar items depth-first with indentation, counts, attention markers,
    /// and expand/collapse indicators (`-`/`+`).
    fn shape(groups: &[Group]) -> Vec<String> {
        fn walk(item: &Item, depth: usize, out: &mut Vec<String>) {
            let mut line = format!("{}{}", "  ".repeat(depth), item.label.sketch());
            if item.count > 0 {
                line += &format!(" {}", item.count);
            }
            if item.attention {
                line += " !";
            }
            match item.open {
                Some(true) => line += " -",
                Some(false) => line += " +",
                None => {}
            }
            out.push(line);
            if item.open == Some(true) {
                for child in item.children.iter() {
                    walk(child, depth + 1, out);
                }
            }
        }
        let mut out = Vec::new();
        for group in groups {
            if let Some(heading) = &group.heading {
                let fold = if heading.open { "-" } else { "+" };
                out.push(format!("{} {fold}", heading.email));
                if !heading.open {
                    continue;
                }
            }
            group.items.iter().for_each(|i| walk(i, 1, &mut out));
            if !group.labels.is_empty() {
                out.push("  Labels".into());
                group.labels.iter().for_each(|i| walk(i, 2, &mut out));
            }
        }
        out
    }

    #[test]
    fn an_account_lists_the_inbox_drafts_and_outbox_first_then_its_folders() {
        let mut entry = account(
            1,
            vec![
                unread(folder(11, 1, "INBOX"), 3),
                folder(12, 1, "Trash"),
                unread(folder(13, 1, "Projects"), 2),
                folder(14, 1, "Projects/2026"),
                folder(15, 1, "Sent"),
                folder(16, 1, "Drafts"),
            ],
        );
        entry.drafts = 2;
        entry.outbox = vec![outbox_entry(1, 1, OutboxStatus::Failed)];
        assert_eq!(
            shape(&sidebar_groups(
                &[entry.clone()],
                &Folds::default(),
                &SidebarSettings::default()
            )),
            [
                "  [folder.pinned]",
                "user1@example.com -",
                "  [folder.role.inbox] 3",
                "  [folder.role.drafts] 2",
                "  [folder.outbox] 1 !",
                "  [folder.role.sent]",
                "  [folder.role.trash]",
                "  Projects 2 -",
                "    2026",
            ]
        );
        // Clearing the outbox hides the Outbox item; collapsing Projects hides its child.
        let groups = sidebar_groups(
            &[entry.clone()],
            &Folds::default(),
            &SidebarSettings::default(),
        );
        assert!(groups[1].items[0].always_count);
        assert!(!groups[1].items[1].always_count);
        assert!(
            groups[1]
                .items
                .iter()
                .find(|i| i.label.sketch() == "Projects")
                .unwrap()
                .always_count
        );
        entry.outbox.clear();
        let mut folds = Folds::default();
        folds.toggle_folder("folder-13");
        let groups = sidebar_groups(&[entry], &folds, &SidebarSettings::default());
        assert_eq!(
            shape(&groups)[4..],
            [
                "  [folder.role.sent]",
                "  [folder.role.trash]",
                "  Projects 2 +"
            ]
        );
        // Children remain attached on the model so the view can toggle visibility.
        assert_eq!(groups[1].items[4].children[0].label, "2026");
        let drafts = &groups[1].items[1];
        assert_eq!(drafts.place, Some(Place::Drafts(AccountId(1))));
        assert_eq!(drafts.icon, FolderIcon::Role(FolderRole::Drafts));
        assert_eq!((drafts.account, drafts.folder), (Some(AccountId(1)), None));
    }

    #[test]
    fn all_inboxes_leads_several_accounts_folded() {
        let first = account(1, vec![unread(folder(11, 1, "INBOX"), 2)]);
        let second = gmail(
            2,
            vec![
                unread(gmail_folder(21, 2, "INBOX"), 5),
                gmail_folder(22, 2, "Work"),
                gmail_folder(23, 2, "Work/Clients"),
            ],
        );
        let accounts = [first, second];
        let mut folds = Folds::default();
        assert_eq!(
            shape(&sidebar_groups(
                &accounts,
                &folds,
                &SidebarSettings::default()
            )),
            [
                "  [folder.all_inboxes] -",
                "    [folder.role.inbox] 7",
                "    [folder.role.drafts]",
                "    Work -",
                "      Clients",
                "  [folder.pinned]",
                "user1@example.com +",
                "user2@example.com +"
            ]
        );
        // Items and labels remain populated on collapsed groups for view binding.
        let folded = sidebar_groups(&accounts, &folds, &SidebarSettings::default());
        assert_eq!((folded[3].items.len(), folded[3].labels.len()), (2, 1));
        assert_eq!(folded[0].items[0].open, Some(true));
        assert_eq!(
            folded[0].items[0].children[0].place,
            Some(Place::Unified(UnifiedFolder::Role(FolderRole::Inbox)))
        );
        assert_eq!(folded[0].items[0].children[0].count, 7);
        assert!(folded[0].items[0].children[0].always_count);
        assert!(!folded[0].items[0].children[1].always_count);
        assert_eq!(
            folded[0].items[0].children[1].place,
            Some(Place::UnifiedDrafts(None))
        );
        assert_eq!(
            folded[0].items[0].children[2].place,
            Some(Place::Unified(UnifiedFolder::Path("Work".into())))
        );
        assert_eq!(
            folded[0].items[0].children[2].children[0].place,
            Some(Place::Unified(UnifiedFolder::Path(format!(
                "Work{UNIFIED_PATH_SEP}Clients"
            ))))
        );
        let mut sidebar = SidebarSettings {
            all_inboxes_open: false,
            ..SidebarSettings::default()
        };
        assert_eq!(
            shape(&sidebar_groups(&accounts, &folds, &sidebar))[0],
            "  [folder.all_inboxes] +"
        );
        sidebar.all_inboxes_open = true;
        folds.set_account_open(AccountId(2), true);
        assert_eq!(
            shape(&sidebar_groups(
                &accounts,
                &folds,
                &SidebarSettings::default()
            ))[8..],
            [
                "  [folder.role.inbox] 5",
                "  [folder.role.drafts]",
                "  Labels",
                "    Work -",
                "      Clients",
            ]
        );
        assert!(folds.account_open(&accounts, AccountId(2)));
        folds.unfold_all = true;
        assert!(folds.account_open(&accounts, AccountId(1)));
        // A single account defaults to expanded until collapsed by the user.
        let one = Folds::default();
        assert!(one.account_open(&accounts[..1], AccountId(1)));
    }

    #[test]
    fn unified_folders_merge_by_role_and_normalized_path() {
        let first = account(
            1,
            vec![
                unread(folder(11, 1, "INBOX"), 1),
                folder(12, 1, "Sent"),
                folder(13, 1, "Projects"),
                unread(folder(14, 1, "Projects/2026"), 2),
                folder(15, 1, "Lists/rust"),
            ],
        );
        let mut dotted_projects = folder(23, 2, "Projects");
        dotted_projects.delimiter = Some('.');
        let mut dotted_2026 = folder(24, 2, "Projects.2026");
        dotted_2026.delimiter = Some('.');
        let second = account(
            2,
            vec![
                unread(folder(21, 2, "INBOX"), 1),
                folder(22, 2, "Sent"),
                unread(dotted_projects, 4),
                dotted_2026,
                unread(folder(25, 2, "Trash"), 9),
            ],
        );
        let accounts = [first, second];
        let mut folds = Folds::default();
        let groups = sidebar_groups(&accounts, &folds, &SidebarSettings::default());
        assert_eq!(
            shape(&groups),
            [
                "  [folder.all_inboxes] -",
                "    [folder.role.inbox] 2",
                "    [folder.role.drafts]",
                "    [folder.role.sent]",
                "    [folder.role.trash] 9",
                "    Projects 4 -",
                "      2026 2",
                "    Lists -",
                "      rust",
                "  [folder.pinned]",
                "user1@example.com +",
                "user2@example.com +",
            ]
        );
        let unified = &groups[0].items[0].children;
        assert_eq!(unified[0].key, "unified-role-inbox");
        assert_eq!(
            unified[0].place,
            Some(Place::Unified(UnifiedFolder::Role(FolderRole::Inbox)))
        );
        assert_eq!(unified[1].key, "unified-drafts");
        assert_eq!(unified[1].place, Some(Place::UnifiedDrafts(None)));
        assert_eq!(unified[2].key, "unified-role-sent");
        assert_eq!(
            unified[2].place,
            Some(Place::Unified(UnifiedFolder::Role(FolderRole::Sent)))
        );
        assert_eq!(unified[4].key, "unified-path-Projects");
        assert_eq!(
            unified[4].children[0].key,
            "unified-path-Projects\u{1f}2026"
        );
        assert_eq!(unified[5].key, "unified-level-Lists");
        assert_eq!((unified[5].place.clone(), unified[5].folder), (None, None));
        let sent = Place::Unified(UnifiedFolder::Role(FolderRole::Sent));
        assert_eq!(
            sent.folders(&accounts, &SidebarSettings::default())
                .iter()
                .map(|f| f.id)
                .collect::<Vec<_>>(),
            [FolderId(12), FolderId(22)]
        );
        // Collapsing a unified folder hides its children while keeping them on the model.
        folds.toggle_folder("unified-path-Projects");
        folds.toggle_folder("unified-level-Lists");
        assert_eq!(
            shape(&sidebar_groups(
                &accounts,
                &folds,
                &SidebarSettings::default()
            ))[5..9],
            [
                "    Projects 4 +",
                "    Lists +",
                "  [folder.pinned]",
                "user1@example.com +"
            ]
        );
    }

    #[test]
    fn a_level_the_server_didnt_list_is_keyed_by_its_path() {
        let entry = account(1, vec![folder(11, 1, "INBOX"), folder(12, 1, "Lists/rust")]);
        let groups = sidebar_groups(&[entry], &Folds::default(), &SidebarSettings::default());
        let lists = &groups[1].items[2];
        assert_eq!(lists.key, "level-1/Lists");
        assert_eq!((lists.place.clone(), lists.folder), (None, None));
        assert_eq!(lists.children[0].key, "folder-12");
    }

    /// Returns the INBOX [`Place`] matching `standard_overview(id)`'s folder numbering.
    fn inbox(id: i64) -> Place {
        Place::Folder(FolderId(id * 10 + 1))
    }

    fn load(
        model: &mut SidebarModel,
        overviews: Vec<AccountOverview>,
        shown: Option<&[AccountEntry]>,
        place: Option<Place>,
    ) -> Option<Loaded> {
        let read = model.start_read().expect("no read running");
        let loaded = model.loaded(
            read,
            overviews,
            |_| AccountStatus::default(),
            shown,
            place,
            &SidebarSettings::default(),
        );
        assert!(!model.finish_read());
        loaded
    }

    #[test]
    fn the_first_read_goes_where_the_mailbox_starts_or_was_asked_to() {
        // Multiple accounts default to All Inboxes.
        let mut model = SidebarModel::default();
        let loaded = load(
            &mut model,
            vec![standard_overview(1), standard_overview(2)],
            None,
            None,
        );
        let loaded = loaded.unwrap();
        assert_eq!(loaded.selection, Selection::Go(Some(Place::Inboxes)));
        assert!(!loaded.compose && loaded.reveal.is_none());

        // Navigation and compose requests received before the first load replay on load.
        let mut model = SidebarModel::default();
        let to = Destination::Inbox {
            account: AccountId(2),
            message: Some(MessageId(7)),
        };
        assert_eq!(
            model.go_to(to.clone(), &[], &SidebarSettings::default()),
            None
        );
        assert!(!model.compose());
        let loaded = load(
            &mut model,
            vec![standard_overview(1), standard_overview(2)],
            None,
            None,
        );
        let loaded = loaded.unwrap();
        assert_eq!(loaded.selection, Selection::Go(Some(inbox(2))));
        assert_eq!(loaded.reveal, Some(MessageId(7)));
        assert!(loaded.compose);
        // After the initial load, requests resolve immediately.
        assert_eq!(
            model.go_to(to.clone(), &loaded.accounts, &SidebarSettings::default()),
            Some((inbox(2), Some(MessageId(7))))
        );
        assert!(model.compose());

        // Missing requested destinations fall back to the default starting place.
        let mut model = SidebarModel::default();
        model.go_to(
            Destination::Place(Place::Folder(FolderId(99))),
            &[],
            &SidebarSettings::default(),
        );
        let loaded = load(&mut model, vec![standard_overview(1)], None, None).unwrap();
        assert_eq!(loaded.selection, Selection::Go(Some(inbox(1))));
    }

    #[test]
    fn a_read_again_keeps_the_place_or_starts_over_if_it_is_gone() {
        let mut model = SidebarModel::default();
        let first = load(&mut model, vec![standard_overview(1)], None, None).unwrap();
        let shown = first.accounts;
        let sent = Place::Folder(FolderId(12));
        // Unchanged overview data returns `None`.
        assert_eq!(
            load(
                &mut model,
                vec![standard_overview(1)],
                Some(&shown),
                Some(sent.clone())
            ),
            None
        );

        // Adding another folder preserves the current selection without refreshing the list.
        let mut more = standard_overview(1);
        more.folders.push(folder(15, 1, "Projects"));
        let loaded = load(&mut model, vec![more], Some(&shown), Some(sent.clone())).unwrap();
        assert_eq!(loaded.selection, Selection::Keep);

        // Removing the selected folder resets selection to the default start place.
        let mut fewer = standard_overview(1);
        fewer.folders.truncate(1);
        let loaded = load(&mut model, vec![fewer], Some(&shown), Some(sent)).unwrap();
        assert_eq!(loaded.selection, Selection::Go(Some(inbox(1))));

        // Queued startup requests are cleared after the initial read.
        model.go_to(
            Destination::Place(Place::Folder(FolderId(11))),
            &shown,
            &SidebarSettings::default(),
        );
        let loaded = load(&mut model, vec![standard_overview(1)], Some(&[]), None).unwrap();
        assert_eq!(loaded.selection, Selection::Go(Some(inbox(1))));
        assert!(!loaded.compose);
    }

    #[test]
    fn all_inboxes_reads_the_list_again_for_an_inbox_more() {
        let mut model = SidebarModel::default();
        let shown = load(
            &mut model,
            vec![standard_overview(1), standard_overview(2)],
            None,
            None,
        )
        .unwrap()
        .accounts;
        let three = vec![
            standard_overview(1),
            standard_overview(2),
            standard_overview(3),
        ];
        let loaded = load(&mut model, three, Some(&shown), Some(Place::Inboxes)).unwrap();
        assert_eq!(loaded.selection, Selection::KeepAndRefresh);
    }

    #[test]
    fn a_draft_count_started_after_the_read_is_kept() {
        let mut model = SidebarModel::default();
        let mut shown = load(&mut model, vec![standard_overview(1)], None, None)
            .unwrap()
            .accounts;
        shown[0].drafts = 4;
        let read = model.start_read().unwrap();
        // A newer draft change arrived mid-read, so the overview's older count is ignored.
        let change = model.drafts_changed(AccountId(1));
        let mut overview = standard_overview(1);
        overview.drafts = 3;
        let loaded = model.loaded(
            read,
            vec![overview.clone()],
            |_| AccountStatus::default(),
            Some(&shown),
            None,
            &SidebarSettings::default(),
        );
        assert_eq!(loaded, None, "the count shown stays");
        assert!(!model.finish_read());
        assert!(model.is_latest_count(AccountId(1), change));

        // A read started after the change picks up the new count.
        let loaded = load(&mut model, vec![overview], Some(&shown), None).unwrap();
        assert_eq!(loaded.accounts[0].drafts, 3);
    }

    #[test]
    fn a_read_asked_for_meanwhile_follows() {
        let mut model = SidebarModel::default();
        let _read = model.start_read().unwrap();
        assert!(model.start_read().is_none());
        assert!(model.finish_read());
        assert!(model.start_read().is_some());
    }

    #[test]
    fn only_a_count_started_after_the_latest_change_is_shown() {
        let (account, other) = (AccountId(1), AccountId(2));
        let mut counts = DraftCounts::default();
        let read = counts.clone();
        assert!(counts.read_is_latest(&read, account));
        let first = counts.changed(account);
        let second = counts.changed(account);
        assert!(!counts.is_latest(account, first));
        assert!(counts.is_latest(account, second));
        // A read from before the change is stale only for the changed account.
        assert!(!counts.read_is_latest(&read, account));
        let read = counts.clone();
        counts.changed(other);
        assert!(counts.read_is_latest(&read, account));
        assert!(!counts.read_is_latest(&read, other));
    }

    #[test]
    fn missing_events_outdates_the_counts_on_their_way() {
        let account = AccountId(1);
        let mut counts = DraftCounts::default();
        let change = counts.changed(account);
        // Missed events invalidate earlier per-account counts, while the subsequent
        // overview read remains current.
        counts.missed();
        let read = counts.clone();
        assert!(counts.read_is_latest(&read, account));
        assert!(!counts.is_latest(account, change));
        // Subsequent draft changes still supersede the overview read as usual.
        let change = counts.changed(account);
        assert!(counts.is_latest(account, change));
        assert!(!counts.read_is_latest(&read, account));
    }

    #[test]
    fn custom_groups_scope_unified_folders_and_follow_settings_order() {
        let mut first = account(
            1,
            vec![
                unread(folder(11, 1, "INBOX"), 2),
                unread(folder(12, 1, "Projects"), 3),
            ],
        );
        first.drafts = 2;
        first.outbox = vec![outbox_entry(1, 1, OutboxStatus::Failed)];
        let second = account(
            2,
            vec![
                unread(folder(21, 2, "INBOX"), 5),
                unread(folder(22, 2, "Projects"), 7),
                unread(folder(23, 2, "Trash"), 9),
            ],
        );
        let accounts = [first, second];
        let mut sidebar = SidebarSettings::default();
        let work = sidebar.create_group("Work".into());
        sidebar.toggle_account(work, AccountId(1));
        let contacts = sidebar.create_group("Contacts".into());
        sidebar.toggle_account(contacts, AccountId(2));
        let folds = Folds::default();
        let groups = sidebar_groups(&accounts, &folds, &sidebar);
        assert_eq!(
            groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(),
            [
                "inboxes",
                "group-1",
                "group-2",
                "pinned",
                "account-1",
                "account-2"
            ]
        );
        // Group roots carry no counter; their children are scoped to their accounts.
        let work_group = &groups[1];
        let root = &work_group.items[0];
        assert_eq!(root.label.sketch(), "Work");
        assert_eq!(root.place, Some(Place::GroupInboxes(work)));
        assert_eq!(
            (root.key.as_str(), root.count, root.open),
            ("group-1", 0, Some(true))
        );
        assert_eq!(
            root.children
                .iter()
                .map(|i| i.label.sketch())
                .collect::<Vec<_>>(),
            [
                "[folder.role.inbox]",
                "[folder.role.drafts]",
                "[folder.outbox]",
                "Projects"
            ]
        );
        let inbox = &root.children[0];
        assert_eq!(
            inbox.place,
            Some(Place::GroupUnified {
                group: work,
                folder: UnifiedFolder::Role(FolderRole::Inbox),
            })
        );
        assert_eq!(
            (inbox.key.as_str(), inbox.count, inbox.always_count),
            ("group-1-unified-role-inbox", 2, true)
        );
        let drafts = &root.children[1];
        assert_eq!(drafts.place, Some(Place::UnifiedDrafts(Some(work))));
        assert_eq!(
            (drafts.key.as_str(), drafts.count),
            ("group-1-unified-drafts", 2)
        );
        let outbox = &root.children[2];
        assert_eq!(outbox.place, Some(Place::UnifiedOutbox(Some(work))));
        assert_eq!(
            (outbox.key.as_str(), outbox.count, outbox.attention),
            ("group-1-unified-outbox", 1, true)
        );
        let project = root
            .children
            .iter()
            .find(|i| i.label.sketch() == "Projects")
            .unwrap();
        assert_eq!(
            project.place,
            Some(Place::GroupUnified {
                group: work,
                folder: UnifiedFolder::Path("Projects".into()),
            })
        );
        assert_eq!(project.count, 3);
        assert_eq!(project.key, "group-1-unified-path-Projects");
        let contacts_group = &groups[2];
        let root = &contacts_group.items[0];
        assert_eq!(root.key, "group-2");
        assert_eq!(
            root.children
                .iter()
                .find(|i| i.label.sketch() == "Projects")
                .map(|i| (i.place.clone(), i.count)),
            Some((
                Some(Place::GroupUnified {
                    group: contacts,
                    folder: UnifiedFolder::Path("Projects".into()),
                }),
                7,
            ))
        );
        assert_eq!(
            root.children
                .iter()
                .find(|i| i.label.sketch() == "[folder.role.inbox]")
                .map(|i| (i.place.clone(), i.count)),
            Some((
                Some(Place::GroupUnified {
                    group: contacts,
                    folder: UnifiedFolder::Role(FolderRole::Inbox),
                }),
                5,
            ))
        );
        // A folder with unread mail in Trash still counts when shown for its folder, and its
        // unread badge stays visible even when the folder is not selected or hovered.
        let trash = root
            .children
            .iter()
            .find(|i| i.label.sketch() == "[folder.role.trash]")
            .unwrap();
        assert_eq!(trash.count, 9);
        assert!(trash.always_count);
        // Collapsing a group hides its folders but keeps them on the model.
        sidebar.set_group_open(work, false);
        let collapsed = sidebar_groups(&accounts, &folds, &sidebar);
        let root = &collapsed[1].items[0];
        assert_eq!(root.open, Some(false));
        assert_eq!(root.children.len(), 4);
        // Reordering moves custom groups around All Inboxes.
        let moved = sidebar
            .dropped(RootSection::Group(work), RootSection::AllInboxes, false)
            .unwrap();
        let groups = sidebar_groups(&accounts, &folds, &moved);
        assert_eq!(
            groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(),
            [
                "group-1",
                "inboxes",
                "group-2",
                "pinned",
                "account-1",
                "account-2"
            ]
        );
    }

    #[test]
    fn a_selected_group_place_falls_back_when_the_group_is_deleted() {
        let mut sidebar = SidebarSettings::default();
        let work = sidebar.create_group("Work".into());
        sidebar.toggle_account(work, AccountId(1));
        let shown = vec![account(1, vec![folder(11, 1, "INBOX")])];

        let mut model = SidebarModel::default();
        let read = model.start_read().unwrap();
        let loaded = model
            .loaded(
                read,
                vec![standard_overview(1)],
                |_| AccountStatus::default(),
                Some(&shown),
                Some(Place::GroupInboxes(work)),
                &sidebar,
            )
            .unwrap();
        assert_eq!(loaded.selection, Selection::Keep);
        assert!(!model.finish_read());

        sidebar.remove_group(work);
        let mut model = SidebarModel::default();
        let read = model.start_read().unwrap();
        let loaded = model
            .loaded(
                read,
                vec![standard_overview(1)],
                |_| AccountStatus::default(),
                Some(&shown),
                Some(Place::GroupInboxes(work)),
                &sidebar,
            )
            .unwrap();
        assert_eq!(loaded.selection, Selection::Go(Some(inbox(1))));
        assert!(!model.finish_read());
    }
}
