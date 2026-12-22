//! Conversation grouping for the message list.
//!
//! Gmail rows group by `X-GM-THRID`. On standard accounts, rows group by the identifiers
//! in `Message-ID`, `In-Reply-To`, and `References` using union-find over the loaded
//! page, so replies that only name a parent still join the parent's thread.

use std::collections::HashMap;

use catmail_core::ThreadHeaders;

use super::Row;

/// Display metadata for a message row belonging to a conversation with more than one
/// loaded message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadInfo {
    pub key: String,
    /// Number of messages in the conversation within the currently loaded rows.
    pub count: usize,
    /// True for the newest message row, which represents the conversation.
    pub head: bool,
    /// Whether the conversation's older messages are shown below the head row.
    pub expanded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Thread {
    pub key: String,
    /// Indices into `Listing::rows`, newest first.
    pub members: Vec<usize>,
}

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

/// Builds the conversation order and membership for `rows`, preserving first occurrence
/// (newest-first list order) for the conversations.
pub(crate) fn build(rows: &[Row]) -> Vec<Thread> {
    let mut ids = Ids::default();
    let mut representatives: Vec<Option<String>> = vec![None; rows.len()];
    let mut gmail_keys: Vec<Option<String>> = vec![None; rows.len()];
    for (ix, row) in rows.iter().enumerate() {
        let Row::Message(message) = row else {
            continue;
        };
        let headers = message.thread.as_deref();
        if let Some(thread) = headers.and_then(|h| h.gm_thrid) {
            gmail_keys[ix] = Some(format!("g:{}:{}", message.account_id.0, thread));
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
    let standard_keys: Vec<Option<String>> = representatives
        .into_iter()
        .map(|id| id.map(|id| format!("s:{}", ids.find(&id))))
        .collect();

    let mut threads: Vec<Thread> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (ix, row) in rows.iter().enumerate() {
        let key = gmail_keys[ix]
            .clone()
            .or_else(|| standard_keys[ix].clone())
            .unwrap_or_else(|| unique_key(row));
        let thread = *by_key.entry(key.clone()).or_insert_with(|| {
            threads.push(Thread {
                key,
                members: Vec::new(),
            });
            threads.len() - 1
        });
        threads[thread].members.push(ix);
    }
    threads
}

fn unique_key(row: &Row) -> String {
    match row {
        Row::Message(message) => format!("r:{}:{}", message.account_id.0, message.id.0),
        Row::Draft(draft) => format!("d:{}", draft.id.0),
        Row::Outbox(entry) => format!("o:{}", entry.id.0),
    }
}

#[cfg(test)]
mod tests {
    use catmail_core::MessageId;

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

    fn keys(rows: &[Row]) -> Vec<Vec<MessageId>> {
        build(rows)
            .into_iter()
            .map(|thread| {
                thread
                    .members
                    .into_iter()
                    .map(|ix| rows[ix].id())
                    .filter_map(|id| match id {
                        RowId::Message(id) => Some(id),
                        _ => None,
                    })
                    .collect()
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
        assert_eq!(
            keys(&rows),
            [vec![MessageId(1), MessageId(3)], vec![MessageId(2)]]
        );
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
            keys(&rows),
            [
                vec![MessageId(1), MessageId(2), MessageId(4), MessageId(3)],
                vec![MessageId(9)]
            ]
        );
    }

    #[test]
    fn accounts_and_rows_without_ids_stay_apart() {
        let rows = vec![
            message(1, 1, Some("same@x"), &[]),
            message(2, 2, Some("same@x"), &[]),
            Row::Message(fixtures::message(3, 1, 1)),
        ];
        let grouped = keys(&rows);
        assert_eq!(grouped.len(), 3);
        assert!(grouped.iter().all(|thread| thread.len() == 1));
    }
}
