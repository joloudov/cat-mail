//! The addresses to suggest as recipients, gathered from local data
//! ([`MailClient::address_book`](crate::MailClient::address_book)).

use std::cmp::Reverse;
use std::collections::HashMap;

use catmail_store::Db;
use catmail_types::Address;

use super::addresses::check_address;

/// How many of the newest messages, and of the drafts changed last, are read.
const RECENT_MESSAGES: u32 = 3000;
const RECENT_DRAFTS: u32 = 1000;

pub(crate) fn read(db: &Db<'_>) -> catmail_store::Result<Vec<Address>> {
    // Drafts come first: the first name found for an address is the one kept.
    let drafts = db.drafts().address_book(RECENT_DRAFTS)?;
    let mut found: Vec<_> = drafts.into_iter().map(|a| (a, true)).collect();
    found.extend(db.messages().address_book(RECENT_MESSAGES)?);
    let identities = db.identities().all()?;
    found.extend(identities.iter().map(|i| (i.address(), false)));
    Ok(ranked(found))
}

/// Merges `found` (addresses, with whether the user wrote to them) by email. Those written to
/// most come first, then those seen most, so a newsletter never outranks a correspondent.
fn ranked(found: Vec<(Address, bool)>) -> Vec<Address> {
    let mut places = HashMap::new();
    let mut merged: Vec<(Address, usize, usize)> = Vec::new();
    for (Address { name, email }, written_to) in found {
        if check_address(&email).is_err() {
            continue;
        }
        let place = *places.entry(email.to_ascii_lowercase()).or_insert_with(|| {
            merged.push((Address { name: None, email }, 0, 0));
            merged.len() - 1
        });
        let (known, written, seen) = &mut merged[place];
        known.name = known.name.take().or(name.filter(|n| !n.trim().is_empty()));
        *written += usize::from(written_to);
        *seen += 1;
    }
    // Stable: equals stay in the order found, newest first.
    merged.sort_by_key(|&(_, written, seen)| Reverse((written, seen)));
    merged.into_iter().map(|(address, ..)| address).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(name: Option<&str>, email: &str) -> Address {
        Address {
            name: name.map(String::from),
            email: email.into(),
        }
    }

    #[test]
    fn correspondents_come_before_newsletters() {
        let news = || (addr(Some("News"), "news@example.com"), false);
        let found = vec![
            news(),
            news(),
            news(),
            (addr(None, "Bob@example.com"), false),
            (addr(Some(" "), "bob@example.com"), true),
            (addr(Some("Bob"), "bob@example.com"), false),
            (addr(Some("Robert"), "bob@example.com"), false),
            (addr(None, "once@example.com"), false),
            (addr(Some("Team"), "undisclosed-recipients:"), true),
        ];
        assert_eq!(
            ranked(found),
            [
                addr(Some("Bob"), "Bob@example.com"),
                addr(Some("News"), "news@example.com"),
                addr(None, "once@example.com"),
            ]
        );
    }
}
