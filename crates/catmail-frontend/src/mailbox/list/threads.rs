//! Conversation membership for the reader's thread view.
//!
//! Gmail rows group by `X-GM-THRID`. On standard accounts, rows group by the identifiers
//! in `Message-ID`, `In-Reply-To`, and `References` using union-find over the loaded
//! rows, matching the list's conversation grouping.

use std::collections::HashMap;

use catmail_core::ThreadHeaders;

use super::Row;

#[derive(Default)]
struct Ids {
    parent: HashMap<String, String>,
}

impl Ids {
    fn find(&mut self, id: &str) -> String {
        let mut root = id.to_owned();
        while let Some(parent) = self.parent.get(&root).cloned() {
            if parent == root {
                break;
            }
            root = parent;
        }
        let mut current = id.to_owned();
        while current != root {
            let next = self
                .parent
                .insert(current.clone(), root.clone())
                .unwrap_or_else(|| root.clone());
            current = next;
        }
        root
    }

    fn union(&mut self, a: &str, b: &str) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent.insert(rb, ra);
        }
    }
}

/// Returns the conversation key of every row, preserving first occurrence in `rows`.
fn keys(rows: &[Row]) -> Vec<String> {
    let mut ids = Ids::default();
    let mut keys: Vec<Option<String>> = vec![None; rows.len()];
    let mut representatives: Vec<Option<String>> = vec![None; rows.len()];
    for (ix, row) in rows.iter().enumerate() {
        let Row::Message(message) = row else {
            continue;
        };
        let headers = message.thread.as_deref();
        if let Some(thread) = headers.and_then(|h| h.gm_thrid) {
            keys[ix] = Some(format!("g:{}:{}", message.account_id.0, thread));
            continue;
        }
        let account = message.account_id.0;
        let empty = ThreadHeaders::default();
        let headers = headers.unwrap_or(&empty);
        let ids_for = std::iter::once(headers.message_id.as_deref())
            .flatten()
            .chain(headers.in_reply_to.iter().map(String::as_str))
            .chain(headers.references.iter().map(String::as_str))
            .filter(|id| !id.is_empty())
            .map(|id| format!("{account}:{id}"))
            .collect::<Vec<_>>();
        if let Some((first, rest)) = ids_for.split_first() {
            for other in rest {
                ids.union(first, other);
            }
            representatives[ix] = Some(first.clone());
        }
    }
    for (ix, representative) in representatives.into_iter().enumerate() {
        if keys[ix].is_none()
            && let Some(representative) = representative
        {
            keys[ix] = Some(format!("s:{}", ids.find(&representative)));
        }
    }
    keys.into_iter()
        .enumerate()
        .map(|(ix, key)| key.unwrap_or_else(|| unique_key(&rows[ix])))
        .collect()
}

fn unique_key(row: &Row) -> String {
    match row {
        Row::Message(message) => format!("r:{}:{}", message.account_id.0, message.id.0),
        Row::Draft(draft) => format!("d:{}", draft.id.0),
        Row::Outbox(entry) => format!("o:{}", entry.id.0),
    }
}

/// Returns the indices into `rows` forming the conversation containing `row`, in the
/// order they appear in `rows`.
pub(crate) fn members(rows: &[Row], row: usize) -> Vec<usize> {
    let keys = keys(rows);
    let Some(target) = keys.get(row) else {
        return Vec::new();
    };
    keys.iter()
        .enumerate()
        .filter_map(|(ix, key)| (key == target).then_some(ix))
        .collect()
}

#[cfg(test)]
mod tests {
    use catmail_core::{MessageId, ThreadHeaders};

    use super::*;
    use crate::fixtures;
    use crate::mailbox::list::RowId;

    fn message(id: i64, account: i64, message_id: Option<&str>, references: &[&str]) -> Row {
        let mut summary = fixtures::message(id, account, 1);
        summary.thread = Some(Box::new(ThreadHeaders {
            message_id: message_id.map(String::from),
            references: references.iter().map(|s| s.to_string()).collect(),
            ..ThreadHeaders::default()
        }));
        Row::Message(summary)
    }

    fn group(rows: &[Row], id: MessageId) -> Vec<MessageId> {
        let ix = rows
            .iter()
            .position(|row| row.id() == RowId::Message(id))
            .expect("the message row");
        members(rows, ix)
            .into_iter()
            .filter_map(|ix| match rows[ix].id() {
                RowId::Message(id) => Some(id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn gmail_rows_group_by_thread_id() {
        let mut rows = Vec::new();
        for (id, thread) in [(1, 10), (2, 20), (3, 10)] {
            let mut summary = fixtures::message(id, 1, 1);
            summary.thread = Some(Box::new(ThreadHeaders {
                gm_thrid: Some(thread),
                ..ThreadHeaders::default()
            }));
            rows.push(Row::Message(summary));
        }
        assert_eq!(group(&rows, MessageId(1)), [MessageId(1), MessageId(3)]);
        assert_eq!(group(&rows, MessageId(2)), [MessageId(2)]);
    }

    #[test]
    fn standard_rows_group_through_references_and_in_reply_to() {
        let mut child = fixtures::message(4, 1, 1);
        child.thread = Some(Box::new(ThreadHeaders {
            message_id: Some("child@x".into()),
            in_reply_to: vec!["parent@x".into()],
            ..ThreadHeaders::default()
        }));
        let rows = vec![
            message(1, 1, Some("root@x"), &[]),
            message(2, 1, Some("parent@x"), &["root@x"]),
            Row::Message(child),
            message(3, 1, Some("reply@x"), &["root@x", "parent@x"]),
            message(9, 1, Some("other@x"), &[]),
        ];
        assert_eq!(
            group(&rows, MessageId(1)),
            [MessageId(1), MessageId(2), MessageId(4), MessageId(3)]
        );
        assert_eq!(group(&rows, MessageId(9)), [MessageId(9)]);
    }

    #[test]
    fn accounts_and_rows_without_ids_stay_apart() {
        let rows = vec![
            message(1, 1, Some("same@x"), &[]),
            message(2, 2, Some("same@x"), &[]),
            Row::Message(fixtures::message(3, 1, 1)),
        ];
        assert_eq!(group(&rows, MessageId(1)), [MessageId(1)]);
        assert_eq!(group(&rows, MessageId(2)), [MessageId(2)]);
        assert_eq!(group(&rows, MessageId(3)), [MessageId(3)]);
    }
}
