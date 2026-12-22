//! Message list data, paging, day grouping, and row formatting:
//! - [`ListModel`] and [`Listing`]: row fetching, pagination, and day-grouped layout
//! - `selection`: selection preservation across reloads and pending removals or reveals

mod model;
mod selection;
mod threads;

use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

use catmail_core::{
    DraftId, DraftSummary, FlagFilter, Flags, FolderId, ListFilter, ListQuery, MailClient,
    MessageCursor, MessageId, MessageSummary, OutboxEntry, OutboxId, OutboxStatus, SearchQuery,
};

use crate::format;
use crate::i18n::Text;
use crate::mailbox::Source;

pub use model::{Fetch, Line, LineKey, ListModel, Listing, Loaded, Rows, ServerSearch, Typed};
pub use selection::Select;
pub use threads::ThreadInfo;

/// Number of rows fetched per page.
pub const PAGE: u32 = 200;

/// Debounce delay after typing in the search field before running local search.
pub const SEARCH_DELAY: Duration = Duration::from_millis(200);

/// Delay before escalating a search query to IMAP servers.
/// Servers without a full-text index scan the whole folder for each query and serialize
/// subsequent commands, so waiting avoids firing server searches between keystrokes.
pub const SERVER_SEARCH_DELAY: Duration = Duration::from_secs(1);

/// Maximum number of label pills displayed by name on a row before showing a `+N` count.
pub const ROW_LABELS: usize = 2;

#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Message(MessageSummary),
    /// Reference-counted because the reading pane shares the summary, which may contain a
    /// full forwarded message.
    Draft(Rc<DraftSummary>),
    Outbox(OutboxEntry),
}

/// Stable row identifier preserved across list reloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowId {
    Message(MessageId),
    Draft(DraftId),
    Outbox(OutboxId),
}

impl Row {
    pub fn id(&self) -> RowId {
        match self {
            Row::Message(m) => RowId::Message(m.id),
            Row::Draft(d) => RowId::Draft(d.id),
            Row::Outbox(e) => RowId::Outbox(e.id),
        }
    }

    pub fn message(&self) -> Option<&MessageSummary> {
        match self {
            Row::Message(m) => Some(m),
            _ => None,
        }
    }

    /// Returns the row's sort timestamp (message date, draft update time, or outbox creation time).
    pub fn date(&self) -> Option<i64> {
        match self {
            Row::Message(m) => m.date,
            Row::Draft(d) => Some(d.updated_at),
            Row::Outbox(e) => Some(e.created_at),
        }
    }
}

/// Fetches up to `limit` rows from `source` matching `filter` after `after`, along with
/// whether more rows may exist. `found_on_server` supplies extra message IDs matched by
/// server-side search (`MailClient::search_server`). Drafts and outbox ignore `filter`.
pub(crate) async fn fetch(
    client: &MailClient,
    source: &Source,
    filter: ListFilter,
    found_on_server: &[MessageId],
    limit: u32,
    after: Option<MessageCursor>,
) -> catmail_core::Result<(Vec<Row>, bool)> {
    // Returning a full page indicates more rows may follow.
    let page = |messages: Vec<MessageSummary>| {
        let more = messages.len() == limit as usize;
        (messages.into_iter().map(Row::Message).collect(), more)
    };
    let query = ListQuery {
        limit,
        after,
        filter,
    };
    Ok(match source {
        Source::Inboxes => page(client.list_inboxes(None, query).await?),
        Source::GroupInboxes { accounts, .. } => {
            page(client.list_inboxes(Some(accounts.clone()), query).await?)
        }
        Source::Unified(folder) => page(client.list_unified(folder.clone(), None, query).await?),
        Source::GroupUnified {
            folder, accounts, ..
        } => page(
            client
                .list_unified(folder.clone(), Some(accounts.clone()), query)
                .await?,
        ),
        Source::Folder(folder) => page(client.list_messages(*folder, query).await?),
        Source::Search(text) => {
            let mut search = SearchQuery::paged(text.clone(), query);
            search.found_on_server = found_on_server.to_vec();
            page(client.search(search).await?)
        }
        Source::Drafts(accounts) => {
            let mut rows = Vec::new();
            for account in accounts {
                let drafts = client.list_drafts(*account).await?;
                rows.extend(drafts.into_iter().map(|draft| Row::Draft(Rc::new(draft))));
                rows.extend(
                    client
                        .list_server_drafts(*account)
                        .await?
                        .into_iter()
                        .map(Row::Message),
                );
            }
            // Newest first across all accounts and both local and server-only drafts.
            rows.sort_by_key(|row| std::cmp::Reverse(row.date()));
            (rows, false)
        }
        Source::Outbox(accounts) => {
            let mut entries = Vec::new();
            for account in accounts {
                entries.extend(client.list_outbox(Some(*account)).await?);
            }
            // Outbox ids grow with creation time; display newest first like message dates.
            entries.sort_by_key(|entry| std::cmp::Reverse(entry.id));
            (entries.into_iter().map(Row::Outbox).collect(), false)
        }
        Source::Pinned => page(client.list_pinned(None, query).await?),
        Source::Smart(folder) => {
            let since = folder.within_days.map(|days| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64)
                    - i64::from(days) * 86_400
            });
            let mut search = SearchQuery::paged(folder.query.clone(), query);
            search.page.filter.flags = folder.flags;
            search.has_attachments = folder.has_attachments;
            search.since = since;
            page(client.search(search).await?)
        }
    })
}

/// Flag filter choices shown in the list header's selection dropdown, in display order.
pub const FILTERS: [FlagFilter; 5] = [
    FlagFilter::All,
    FlagFilter::Read,
    FlagFilter::Unread,
    FlagFilter::Flagged,
    FlagFilter::Unflagged,
];

pub fn filter_label(filter: FlagFilter) -> Text {
    Text::key(match filter {
        FlagFilter::All => "list.filter.all",
        FlagFilter::Read => "list.filter.read",
        FlagFilter::Unread => "list.filter.unread",
        FlagFilter::Flagged => "list.filter.flagged",
        FlagFilter::Unflagged => "list.filter.unflagged",
    })
}

/// Returns sorted user label names for `message`, excluding `except` (the currently
/// viewed label) and looking up display names in `labels` (`AccountFolders::user_labels`).
pub fn label_names<S: Clone + Ord>(
    labels: &HashMap<FolderId, S>,
    message: &MessageSummary,
    except: Option<FolderId>,
) -> Vec<S> {
    let mut names: Vec<_> = message
        .labels
        .iter()
        .filter(|&&id| Some(id) != except)
        .filter_map(|id| labels.get(id).cloned())
        .collect();
    names.sort();
    names
}

/// Formats `message` recipient addresses using `To`, falling back to `Cc` when `To` is empty.
pub fn recipients(message: &MessageSummary) -> Text {
    let to = if message.to.is_empty() {
        &message.cc
    } else {
        &message.to
    };
    Text::list(to.iter().map(|a| a.email.as_str()))
}

pub fn draft_recipients(draft: &DraftSummary) -> Text {
    to_line(format::names(draft.recipients()))
}

/// Formats a message row's recipients (the name shown at the start of every list row).
pub fn message_recipients(message: &MessageSummary) -> Text {
    to_line(format::names(message.to.iter().chain(&message.cc)))
}

fn to_line(to: Text) -> Text {
    if to.is_empty() {
        Text::key("list.no_recipients")
    } else {
        to
    }
}

/// Formats an outbox entry's recipients for display on its list row.
pub fn outbox_recipients(entry: &OutboxEntry) -> Text {
    Text::list(&entry.recipients)
}

/// Builds an accessible screen-reader summary for a message row.
pub fn message_label(
    message: &MessageSummary,
    labels: &[impl AsRef<str>],
    clock: &format::Clock,
    recipients: bool,
) -> Text {
    let unread = !message.flags.contains(Flags::SEEN);
    let flagged = message.flags.contains(Flags::FLAGGED);
    let part = |on: bool, key| if on { Text::key(key) } else { Text::default() };
    let labels = if labels.is_empty() {
        Text::default()
    } else {
        let names = Text::list(labels.iter().map(AsRef::as_ref));
        Text::key("list.a11y.labels").arg("labels", names)
    };
    let first = if recipients {
        format::names(message.to.iter().chain(&message.cc))
    } else {
        format::sender(&message.from).into()
    };
    Text::key("list.a11y.message")
        .arg("sender", first)
        .arg("subject", format::subject(message.subject.as_deref()))
        .arg(
            "time",
            format::time(message.date, clock).unwrap_or_default(),
        )
        .arg("unread", part(unread, "list.a11y.unread"))
        .arg("flagged", part(flagged, "list.a11y.flagged"))
        .arg(
            "attachments",
            part(message.has_attachments, "list.a11y.has_attachments"),
        )
        .arg("labels", labels)
}

/// Visual severity for outbox statuses that need user action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Danger,
}

/// Returns the status label and optional severity for an outbox entry.
pub fn outbox_status(entry: &OutboxEntry) -> (Text, Option<Severity>) {
    let text = Text::key(match entry.status {
        OutboxStatus::Queued if entry.scheduled_at.is_some() => "outbox.status.scheduled",
        OutboxStatus::Queued if entry.attempts > 0 => "outbox.status.waiting_retry",
        OutboxStatus::Queued => "outbox.status.waiting_send",
        OutboxStatus::Sending => "outbox.status.sending",
        OutboxStatus::Accepted => "outbox.status.accepted",
        OutboxStatus::Unsaved => "outbox.status.unsaved",
        OutboxStatus::Unknown => "outbox.status.unknown",
        OutboxStatus::Failed => "outbox.status.failed",
        OutboxStatus::Done => "outbox.status.done",
    });
    let severity = entry.status.needs_user().then_some(match entry.status {
        OutboxStatus::Failed => Severity::Danger,
        _ => Severity::Warning,
    });
    (text, severity)
}

/// Returns what follows the pointer while `messages` are dragged: the subject of one
/// message, or how many there are.
pub fn dragged_label(messages: &[MessageSummary]) -> Text {
    match messages {
        [one] => crate::format::subject(one.subject.as_deref()),
        many => Text::key("list.dragged_count").arg("count", many.len()),
    }
}

/// Returns the empty-state message when `source` yields no rows under `filter`.
pub fn empty_text(source: Option<&Source>, filter: FlagFilter) -> Text {
    Text::key(match source {
        None => "list.empty.no_folder",
        Some(
            Source::Inboxes
            | Source::GroupInboxes { .. }
            | Source::Unified(_)
            | Source::GroupUnified { .. }
            | Source::Folder(_),
        ) => match filter {
            FlagFilter::All => "list.empty.all",
            FlagFilter::Read => "list.empty.read",
            FlagFilter::Unread => "list.empty.unread",
            FlagFilter::Flagged => "list.empty.flagged",
            FlagFilter::Unflagged => "list.empty.unflagged",
        },
        Some(Source::Search(_)) => "list.empty.search",
        Some(Source::Drafts(_)) => "list.empty.drafts",
        Some(Source::Outbox(_)) => "list.empty.outbox",
        Some(Source::Pinned) => "list.empty.pinned",
        Some(Source::Smart(_)) => "list.empty.smart",
    })
}

/// Picks one of six avatar palette indices deterministically from `seed`.
pub fn avatar_hue(seed: &str) -> usize {
    (crate::fnv1a(seed.to_lowercase().bytes()) % 6) as usize
}

/// Returns the uppercase first character of `name` for avatar badges.
pub fn initial(name: &str) -> String {
    name.chars().take(1).collect::<String>().to_uppercase()
}

/// Returns the lowercased domain of `address` used to look up a favicon, when its email
/// has a plain hostname (no whitespace, paths, or non-ASCII characters).
pub fn address_domain(address: &catmail_core::Address) -> Option<String> {
    let (_, domain) = address.email.trim().rsplit_once('@')?;
    let domain = domain.trim().trim_end_matches('.');
    let domain = domain
        .strip_prefix("www.")
        .unwrap_or(domain)
        .to_ascii_lowercase();
    let valid = domain.contains('.')
        && domain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    valid.then_some(domain)
}

/// Returns the lowercased sender domain used to look up a favicon, when the first From
/// address has a plain hostname (no whitespace, paths, or non-ASCII characters).
pub fn sender_domain(message: &MessageSummary) -> Option<String> {
    address_domain(message.from.first()?)
}

#[cfg(test)]
mod tests {
    use catmail_core::Address;

    use super::*;
    use crate::fixtures;

    #[test]
    fn an_outbox_row_says_who_it_goes_to() {
        let mut entry = fixtures::outbox_entry(1, 1, OutboxStatus::Queued);
        entry.recipients = vec!["a@example.com".into(), "b@example.com".into()];
        assert_eq!(
            outbox_recipients(&entry),
            Text::list(["a@example.com", "b@example.com"])
        );
    }

    fn summary(id: i64, date: Option<i64>) -> MessageSummary {
        MessageSummary {
            date,
            ..fixtures::message(id, 1, 1)
        }
    }

    #[test]
    fn a_message_row_says_who_it_goes_to() {
        let mut draft = summary(1, None);
        draft.to = vec![Address {
            name: Some("Alice".into()),
            email: "alice@example.com".into(),
        }];
        assert_eq!(message_recipients(&draft), Text::list(["Alice"]));
        draft.to.clear();
        draft.cc = vec![Address {
            name: Some("Bob".into()),
            email: "bob@example.com".into(),
        }];
        assert_eq!(message_recipients(&draft), Text::list(["Bob"]));
        draft.cc.clear();
        assert_eq!(message_recipients(&draft), Text::key("list.no_recipients"));
    }

    #[test]
    fn recipients_are_to_or_else_cc() {
        let address = |email: &str| Address {
            name: Some("Name".into()),
            email: email.into(),
        };
        let mut message = summary(1, None);
        message.to = vec![address("a@example.com"), address("b@example.com")];
        message.cc = vec![address("c@example.com")];
        assert_eq!(
            recipients(&message),
            Text::list(["a@example.com", "b@example.com"])
        );
        message.to.clear();
        assert_eq!(recipients(&message), Text::list(["c@example.com"]));
    }

    #[test]
    fn label_names_leave_out_the_label_listed() {
        let labels = HashMap::from([
            (FolderId(1), "Work"),
            (FolderId(2), "Clients"),
            (FolderId(3), "Hidden"),
        ]);
        let mut message = summary(1, None);
        message.labels = vec![FolderId(1), FolderId(2), FolderId(9)];
        assert_eq!(label_names(&labels, &message, None), ["Clients", "Work"]);
        assert_eq!(label_names(&labels, &message, Some(FolderId(2))), ["Work"]);
    }

    #[test]
    fn avatars_keep_their_hue_whatever_the_case() {
        assert_eq!(avatar_hue("A@Example.com"), avatar_hue("a@example.com"));
        assert!(avatar_hue("someone@example.com") < 6);
        assert_eq!(initial("émile"), "É");
        assert_eq!(initial(""), "");
    }

    #[test]
    fn sender_domain_is_the_plain_lowercase_host() {
        let with_from = |email: &str| MessageSummary {
            from: vec![Address {
                name: Some("Sender".into()),
                email: email.into(),
            }],
            ..fixtures::message(1, 1, 1)
        };
        assert_eq!(
            sender_domain(&with_from("bob@Example.COM")),
            Some("example.com".into())
        );
        assert_eq!(
            sender_domain(&with_from("bob@www.example.com")),
            Some("example.com".into())
        );
        assert_eq!(sender_domain(&with_from("bob@localhost")), None);
        assert_eq!(sender_domain(&with_from("bob@example.com/path")), None);
        assert_eq!(sender_domain(&with_from("bob@пре.example")), None);
        assert_eq!(sender_domain(&fixtures::message(1, 1, 1)), None);
    }
}
