//! The messages checked in a list, and where a Shift-click range starts.

use std::collections::HashSet;

use catmail_core::MessageId;

/// The checked messages of a list. They are kept apart from the selection: checking one
/// doesn't open it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checks {
    ids: HashSet<MessageId>,
    /// The message last checked or unchecked on its own, where a range starts.
    anchor: Option<MessageId>,
}

impl Checks {
    /// Checks every one of `listed`, the list's messages from the top. A range then starts
    /// at the first.
    pub fn all(listed: impl IntoIterator<Item = MessageId>) -> Self {
        let listed: Vec<MessageId> = listed.into_iter().collect();
        Self {
            anchor: listed.first().copied(),
            ids: listed.into_iter().collect(),
        }
    }

    pub fn ids(&self) -> &HashSet<MessageId> {
        &self.ids
    }

    /// Checks `id`, or unchecks it, and starts the next range there.
    pub fn toggle(&mut self, id: MessageId) {
        if !self.ids.remove(&id) {
            self.ids.insert(id);
        }
        self.anchor = Some(id);
    }

    /// Checks the messages from where the range starts through `target`, both included,
    /// whichever comes first in `listed`. A range only adds. When the start isn't listed
    /// (any more), `target` alone is checked and the next range starts there.
    pub fn range_to(&mut self, listed: impl IntoIterator<Item = MessageId>, target: MessageId) {
        let listed: Vec<MessageId> = listed.into_iter().collect();
        let at = |id| listed.iter().position(|&l| l == id);
        match (self.anchor.and_then(at), at(target)) {
            (Some(from), Some(to)) => self.ids.extend(&listed[from.min(to)..=from.max(to)]),
            _ => {
                self.ids.insert(target);
                self.anchor = Some(target);
            }
        }
    }

    /// Unchecks `ids`: messages a command moved or deleted.
    pub fn remove(&mut self, ids: &[MessageId]) {
        self.ids.retain(|id| !ids.contains(id));
    }

    /// Unchecks what isn't among `listed`: a reload no longer lists it.
    pub fn drop_unlisted(&mut self, listed: &HashSet<MessageId>) {
        self.ids.retain(|id| listed.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ids: &[i64]) -> Vec<MessageId> {
        ids.iter().copied().map(MessageId).collect()
    }

    fn checked(checks: &Checks) -> Vec<i64> {
        let mut ids: Vec<i64> = checks.ids().iter().map(|id| id.0).collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn a_range_runs_from_the_last_single_check_either_way_and_only_adds() {
        let listed = ids(&[1, 2, 3, 4, 5]);
        let mut checks = Checks::default();
        checks.toggle(MessageId(2));
        checks.range_to(listed.clone(), MessageId(4));
        assert_eq!(checked(&checks), [2, 3, 4]);
        // The start stays where it was: a nearer click leaves the rest checked, a click
        // above it reaches up from the same message.
        checks.range_to(listed.clone(), MessageId(3));
        assert_eq!(checked(&checks), [2, 3, 4]);
        checks.range_to(listed.clone(), MessageId(1));
        assert_eq!(checked(&checks), [1, 2, 3, 4]);
        // Unchecking one moves the start there.
        checks.toggle(MessageId(4));
        checks.range_to(listed, MessageId(5));
        assert_eq!(checked(&checks), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_range_without_a_listed_start_checks_the_one_and_starts_there() {
        let mut checks = Checks::default();
        checks.range_to(ids(&[1, 2, 3]), MessageId(2));
        assert_eq!(checked(&checks), [2]);
        checks.range_to(ids(&[1, 2, 3]), MessageId(3));
        assert_eq!(checked(&checks), [2, 3]);

        // The start was archived meanwhile.
        checks.remove(&ids(&[2]));
        checks.range_to(ids(&[1, 3, 4]), MessageId(4));
        assert_eq!(checked(&checks), [3, 4]);
        checks.range_to(ids(&[1, 3, 4]), MessageId(1));
        assert_eq!(checked(&checks), [1, 3, 4]);
    }

    #[test]
    fn checking_all_starts_the_next_range_at_the_top() {
        let listed = ids(&[1, 2, 3]);
        let mut checks = Checks::all(listed.clone());
        assert_eq!(checked(&checks), [1, 2, 3]);
        checks.drop_unlisted(&HashSet::from([MessageId(1), MessageId(9)]));
        checks.range_to(listed, MessageId(2));
        assert_eq!(checked(&checks), [1, 2]);
        assert_eq!(Checks::all([]), Checks::default());
    }
}
