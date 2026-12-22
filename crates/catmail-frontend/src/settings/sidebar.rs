//! User-defined groups of accounts and the root section order of the sidebar.
//!
//! A group behaves like All Inboxes scoped to its member accounts. Both custom groups and
//! All Inboxes can be rearranged among themselves; accounts always follow them in a fixed
//! order.

use std::fmt;

use catmail_core::{AccountId, FlagFilter};
use serde::{Deserialize, Serialize};

/// Stable identifier of a user-defined account group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GroupId(pub u64);

impl fmt::Display for GroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A named set of accounts shown as a unified mailbox section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountGroup {
    pub id: GroupId,
    pub name: String,
    /// Accounts included in the group. One account may belong to several groups.
    pub accounts: Vec<AccountId>,
}

impl Default for AccountGroup {
    fn default() -> Self {
        Self {
            id: GroupId(0),
            name: String::new(),
            accounts: Vec::new(),
        }
    }
}

/// A saved local search shown as a virtual sidebar folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartFolder {
    pub id: u64,
    pub name: String,
    /// Search text, including `from:`, `to:`, and `subject:` terms.
    pub query: String,
    pub flags: FlagFilter,
    pub has_attachments: bool,
    /// Only include messages from the last N days when set.
    pub within_days: Option<u32>,
}

impl Default for SmartFolder {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            query: String::new(),
            flags: FlagFilter::All,
            has_attachments: false,
            within_days: None,
        }
    }
}

impl SmartFolder {
    /// Returns a short human-readable summary of this folder's query and filters.
    pub fn summary(&self) -> crate::i18n::Text {
        let mut parts: Vec<crate::i18n::Text> = Vec::new();
        if !self.query.trim().is_empty() {
            parts.push(format!("“{}”", self.query.trim()).into());
        }
        match self.flags {
            FlagFilter::All => {}
            FlagFilter::Unread => parts.push(crate::i18n::Text::key("smart.filter.unread")),
            FlagFilter::Read => parts.push(crate::i18n::Text::key("smart.filter.read")),
            FlagFilter::Flagged => parts.push(crate::i18n::Text::key("smart.filter.flagged")),
            FlagFilter::Unflagged => parts.push(crate::i18n::Text::key("smart.filter.unflagged")),
        }
        if self.has_attachments {
            parts.push(crate::i18n::Text::key("smart.filter.attachments"));
        }
        if let Some(days) = self.within_days {
            parts.push(crate::i18n::Text::key("smart.filter.days").arg("days", days));
        }
        if parts.is_empty() {
            crate::i18n::Text::key("smart.filter.all")
        } else {
            crate::i18n::Text::list(parts)
        }
    }
}

/// A reorderable root section of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootSection {
    AllInboxes,
    Group(GroupId),
}

/// Persisted account groups, their order relative to All Inboxes, and their collapse state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarSettings {
    /// Custom groups in order (including their position relative to All Inboxes, see
    /// [`all_inboxes_before`](Self::all_inboxes_before)).
    pub groups: Vec<AccountGroup>,
    /// Number of leading entries in [`groups`](Self::groups) shown above All Inboxes.
    pub all_inboxes_before: usize,
    /// Whether All Inboxes is expanded.
    pub all_inboxes_open: bool,
    /// Whether the Accounts section is expanded.
    pub accounts_open: bool,
    /// Custom groups currently collapsed by the user; unlisted groups start expanded.
    pub collapsed_groups: Vec<GroupId>,
    /// Saved virtual folders listed in the sidebar.
    pub smart_folders: Vec<SmartFolder>,
}

impl Default for SidebarSettings {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            all_inboxes_before: 0,
            all_inboxes_open: true,
            accounts_open: true,
            collapsed_groups: Vec::new(),
            smart_folders: Vec::new(),
        }
    }
}

impl SidebarSettings {
    /// Returns the custom group `id`, if it still exists.
    pub fn group(&self, id: GroupId) -> Option<&AccountGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// Returns whether `account` belongs to custom group `id`.
    pub fn includes(&self, id: GroupId, account: AccountId) -> bool {
        self.group(id)
            .is_some_and(|group| group.accounts.contains(&account))
    }

    /// Returns the ids of the accounts in group `id`, or an empty list if it is gone.
    pub fn accounts_of(&self, id: GroupId) -> Vec<AccountId> {
        self.group(id).map_or_else(Vec::new, |g| g.accounts.clone())
    }

    /// Returns smart folder `id`, if present.
    pub fn smart(&self, id: u64) -> Option<&SmartFolder> {
        self.smart_folders.iter().find(|folder| folder.id == id)
    }

    /// Appends a smart folder and returns its new id.
    pub fn add_smart(&mut self, mut folder: SmartFolder) -> u64 {
        let id = self.smart_folders.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        folder.id = id;
        self.smart_folders.push(folder);
        id
    }

    /// Updates smart folder `id`; returns whether it existed.
    pub fn update_smart(&mut self, id: u64, mut folder: SmartFolder) -> bool {
        let Some(slot) = self.smart_folders.iter_mut().find(|f| f.id == id) else {
            return false;
        };
        folder.id = id;
        *slot = folder;
        true
    }

    /// Removes smart folder `id`; returns whether it existed.
    pub fn remove_smart(&mut self, id: u64) -> bool {
        let before = self.smart_folders.len();
        self.smart_folders.retain(|f| f.id != id);
        self.smart_folders.len() != before
    }

    /// Returns the reorderable root sections in display order.    /// Returns the reorderable root sections in display order.
    pub fn root_order(&self) -> Vec<RootSection> {
        let at = self.all_inboxes_before.min(self.groups.len());
        let groups = self.groups.iter().map(|group| RootSection::Group(group.id));
        groups
            .clone()
            .take(at)
            .chain(std::iter::once(RootSection::AllInboxes))
            .chain(groups.skip(at))
            .collect()
    }

    /// Returns whether custom group `id` is expanded (default true).
    pub fn group_open(&self, id: GroupId) -> bool {
        !self.collapsed_groups.contains(&id)
    }

    pub fn set_group_open(&mut self, id: GroupId, open: bool) {
        if open {
            self.collapsed_groups.retain(|&collapsed| collapsed != id);
        } else if !self.collapsed_groups.contains(&id) {
            self.collapsed_groups.push(id);
        }
    }

    pub fn toggle_group_open(&mut self, id: GroupId) {
        let open = self.group_open(id);
        self.set_group_open(id, !open);
    }

    /// Appends a new expanded group at the end of the root sections and returns its id.
    ///
    /// Keeping `all_inboxes_before` unchanged while appending places the new group last even
    /// when All Inboxes was last before the append.
    pub fn create_group(&mut self, name: String) -> GroupId {
        let id = GroupId(self.groups.iter().map(|g| g.id.0).max().unwrap_or(0) + 1);
        self.groups.push(AccountGroup {
            id,
            name,
            accounts: Vec::new(),
        });
        id
    }

    /// Removes custom group `id`, adjusting the All Inboxes position.
    pub fn remove_group(&mut self, id: GroupId) {
        let Some(ix) = self.groups.iter().position(|group| group.id == id) else {
            return;
        };
        self.groups.remove(ix);
        if ix < self.all_inboxes_before {
            self.all_inboxes_before -= 1;
        }
        self.all_inboxes_before = self.all_inboxes_before.min(self.groups.len());
        self.collapsed_groups.retain(|&collapsed| collapsed != id);
    }

    pub fn rename_group(&mut self, id: GroupId, name: String) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.name = name;
        }
    }

    /// Adds or removes `account` from group `id`.
    pub fn toggle_account(&mut self, id: GroupId, account: AccountId) {
        let Some(group) = self.groups.iter_mut().find(|group| group.id == id) else {
            return;
        };
        if let Some(ix) = group.accounts.iter().position(|&a| a == account) {
            group.accounts.remove(ix);
        } else {
            group.accounts.push(account);
        }
    }

    /// Drops account ids that no longer exist, returning whether anything changed.
    pub fn retain_accounts(&mut self, existing: &[AccountId]) -> bool {
        let mut changed = false;
        for group in &mut self.groups {
            let before = group.accounts.len();
            group.accounts.retain(|account| existing.contains(account));
            changed |= group.accounts.len() != before;
        }
        changed
    }

    /// Moves `dragged` before or latest `after` `onto` in the root section order.
    /// Returns `None` when either section is missing or the order would not change.
    pub fn dropped(
        &self,
        dragged: RootSection,
        onto: RootSection,
        after: bool,
    ) -> Option<SidebarSettings> {
        if dragged == onto {
            return None;
        }
        let original = self.root_order();
        if !original.contains(&dragged) || !original.contains(&onto) {
            return None;
        }
        let mut roots = original.clone();
        roots.retain(|&root| root != dragged);
        let at = roots.iter().position(|&root| root == onto)?;
        roots.insert(at + usize::from(after), dragged);
        if roots == original {
            return None;
        }
        let all_inboxes_before = roots
            .iter()
            .position(|&root| root == RootSection::AllInboxes)?;
        let order: Vec<GroupId> = roots
            .into_iter()
            .filter_map(|root| match root {
                RootSection::AllInboxes => None,
                RootSection::Group(id) => Some(id),
            })
            .collect();
        let mut next = self.clone();
        next.groups = order
            .into_iter()
            .filter_map(|id| self.group(id).cloned())
            .collect();
        next.all_inboxes_before = all_inboxes_before;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured() -> SidebarSettings {
        let mut settings = SidebarSettings::default();
        let work = settings.create_group("Work".into());
        settings.toggle_account(work, AccountId(1));
        let personal = settings.create_group("Personal".into());
        settings.toggle_account(personal, AccountId(2));
        settings
    }

    #[test]
    fn new_groups_are_appended_after_existing_roots() {
        let mut settings = configured();
        let (work, personal) = (settings.groups[0].id, settings.groups[1].id);
        assert_eq!(work, GroupId(1));
        assert_eq!(personal, GroupId(2));
        // All Inboxes starts at the top; newly appended groups land at the end.
        assert_eq!(
            settings.root_order(),
            [
                RootSection::AllInboxes,
                RootSection::Group(work),
                RootSection::Group(personal),
            ]
        );
        // Even when All Inboxes was last, the new group becomes the new last section.
        settings = settings
            .dropped(RootSection::AllInboxes, RootSection::Group(personal), true)
            .unwrap();
        let contacts = settings.create_group("Contacts".into());
        assert_eq!(
            settings.root_order().last(),
            Some(&RootSection::Group(contacts))
        );
    }

    #[test]
    fn groups_and_all_inboxes_can_be_reordered_freely() {
        let settings = configured();
        let (work, personal) = (settings.groups[0].id, settings.groups[1].id);
        let above = settings
            .dropped(RootSection::Group(work), RootSection::AllInboxes, false)
            .unwrap();
        assert_eq!(
            above.root_order(),
            [
                RootSection::Group(work),
                RootSection::AllInboxes,
                RootSection::Group(personal),
            ]
        );
        let after = above
            .dropped(RootSection::AllInboxes, RootSection::Group(personal), true)
            .unwrap();
        assert_eq!(
            after.root_order(),
            [
                RootSection::Group(work),
                RootSection::Group(personal),
                RootSection::AllInboxes,
            ]
        );
        // Dropping a section onto itself or where it already is changes nothing.
        assert_eq!(
            after.dropped(RootSection::AllInboxes, RootSection::AllInboxes, false),
            None
        );
        assert_eq!(
            after.dropped(RootSection::AllInboxes, RootSection::Group(personal), true),
            None
        );
        assert_eq!(
            after.dropped(
                RootSection::Group(GroupId(99)),
                RootSection::AllInboxes,
                false
            ),
            None
        );
    }

    #[test]
    fn removing_a_group_keeps_the_remaining_order_and_cleans_membership() {
        let mut settings = configured();
        let (work, personal) = (settings.groups[0].id, settings.groups[1].id);
        settings = settings
            .dropped(RootSection::Group(work), RootSection::AllInboxes, false)
            .unwrap();
        settings.set_group_open(work, false);
        assert!(!settings.group_open(work));
        settings.remove_group(work);
        assert_eq!(
            settings.root_order(),
            [RootSection::AllInboxes, RootSection::Group(personal)]
        );
        assert!(settings.group(work).is_none());
        assert!(settings.group_open(work), "removed id no longer collapsed");
        assert!(!settings.includes(work, AccountId(1)));
    }

    #[test]
    fn accounts_toggle_and_are_pruned_when_they_disappear() {
        let mut settings = configured();
        let work = settings.groups[0].id;
        assert!(settings.includes(work, AccountId(1)));
        settings.toggle_account(work, AccountId(2));
        settings.toggle_account(work, AccountId(1));
        assert_eq!(settings.accounts_of(work), [AccountId(2)]);
        settings.toggle_account(work, AccountId(2));
        assert!(settings.accounts_of(work).is_empty());
        settings.toggle_account(work, AccountId(1));
        settings.toggle_account(work, AccountId(3));
        assert!(settings.retain_accounts(&[AccountId(1)]));
        assert_eq!(settings.accounts_of(work), [AccountId(1)]);
        assert!(!settings.retain_accounts(&[AccountId(1)]));
    }

    #[test]
    fn sidebar_settings_default_and_round_trip_through_json() {
        let defaults = SidebarSettings::default();
        assert!(defaults.all_inboxes_open);
        assert!(defaults.accounts_open);
        assert_eq!(
            serde_json::from_str::<SidebarSettings>("{}").unwrap(),
            defaults
        );
        let mut settings = configured();
        let work = settings.groups[0].id;
        settings.set_group_open(work, false);
        settings = settings
            .dropped(RootSection::Group(work), RootSection::AllInboxes, false)
            .unwrap();
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<SidebarSettings>(&json).unwrap(),
            settings
        );
    }
}
