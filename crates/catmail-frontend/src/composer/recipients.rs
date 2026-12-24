//! Suggestions for the address being typed at the end of a To, Cc or Bcc field.
//!
//! The composer reads the address book once as it opens and filters it here on every edit, so
//! the suggestions always belong to the text on screen.

use std::rc::Rc;

use catmail_core::{Address, format_addresses, parse_addresses, split_addresses};

use super::Field;

/// The most suggestions shown at once.
const SHOWN: usize = 8;

/// The recipients suggested in one composer window, and which of them Enter takes.
#[derive(Debug, Clone, Default)]
pub struct Suggestions {
    /// The addresses to suggest from, best first (`MailClient::address_book`), each with its
    /// `Name <email>` in lower case to search.
    /// Shared, as a signal clones its value on every update.
    book: Rc<[(Address, String)]>,
    /// The field being typed in, also while nothing is suggested for it.
    field: Option<Field>,
    items: Vec<Address>,
    highlighted: Option<usize>,
}

impl Suggestions {
    /// Takes the address book, and suggests for what was typed before it came: `typed` returns
    /// the text of a field.
    pub fn load(&mut self, addresses: Vec<Address>, typed: impl FnOnce(Field) -> String) {
        self.book = addresses
            .into_iter()
            .map(|address| {
                let text = address.to_string().to_lowercase();
                (address, text)
            })
            .collect();
        if let Some(field) = self.field {
            self.suggest(&typed(field));
        }
    }

    /// Suggests for `field`, just edited from `before` into `after`. Nothing if that left the last
    /// entry alone, as a suggestion would replace an entry the user isn't typing.
    pub fn edited(&mut self, field: Field, before: &str, after: &str) {
        self.hide();
        self.field = Some(field);
        if last_entry(before) != last_entry(after) {
            self.suggest(after);
        }
    }

    pub fn hide(&mut self) {
        self.field = None;
        self.items.clear();
        self.highlighted = None;
    }

    /// The suggestions to show under `field`.
    pub fn under(&self, field: Field) -> &[Address] {
        if self.field == Some(field) {
            &self.items
        } else {
            &[]
        }
    }

    /// The index of the highlighted suggestion.
    pub fn highlighted(&self) -> Option<usize> {
        self.highlighted
    }

    /// The suggestion Enter takes in `field`.
    pub fn chosen(&self, field: Field) -> Option<&Address> {
        self.under(field).get(self.highlighted?)
    }

    pub fn highlight_next(&mut self) {
        let next = self.highlighted.map_or(0, |at| at + 1);
        if next < self.items.len() {
            self.highlighted = Some(next);
        }
    }

    pub fn highlight_previous(&mut self) {
        let at = self.highlighted.unwrap_or(self.items.len());
        self.highlighted = at.checked_sub(1).or(self.highlighted);
    }

    /// Suggests addresses for the last entry of `text`: those with a word starting with it, then
    /// those containing it.
    ///
    /// The first is highlighted for Enter to take, unless the entry is an address already: that
    /// one stays as typed until the user picks another.
    fn suggest(&mut self, text: &str) {
        let entry = last_entry(text);
        let query = entry.trim().trim_start_matches('"').to_lowercase();
        if query.is_empty() {
            return;
        }
        let typed = parse_addresses(entry).unwrap_or_default().pop();
        let (starting, containing): (Vec<_>, Vec<_>) = self
            .book
            .iter()
            .filter(|(address, text)| {
                let as_typed = typed
                    .as_ref()
                    .is_some_and(|t| t.email.eq_ignore_ascii_case(&address.email));
                text.contains(&query) && !as_typed
            })
            .partition(|(_, text)| {
                text.starts_with(&query)
                    || text.split([' ', '<']).any(|word| word.starts_with(&query))
            });
        self.items = starting
            .into_iter()
            .chain(containing)
            .take(SHOWN)
            .map(|(address, _)| address.clone())
            .collect();
        self.highlighted = (typed.is_none() && !self.items.is_empty()).then_some(0);
    }
}

/// Returns `text` with its last entry replaced by `address`.
pub fn complete(text: &str, address: &Address) -> String {
    let before = text[..text.len() - last_entry(text).len()].trim_end();
    let address = format_addresses(std::slice::from_ref(address));
    if before.is_empty() {
        address
    } else {
        format!("{before} {address}")
    }
}

fn last_entry(text: &str) -> &str {
    split_addresses(text).pop().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(name: &str, email: &str) -> Address {
        Address {
            name: (!name.is_empty()).then(|| name.into()),
            email: email.into(),
        }
    }

    /// Suggestions with a loaded address book, after typing `text` in To.
    fn typed(text: &str) -> Suggestions {
        let mut suggestions = Suggestions::default();
        suggestions.load(
            vec![
                addr("Jacob", "jacob@example.com"),
                addr("Bob", "bob@example.com"),
                addr("Doe, Jane", "jane@example.com"),
                addr("", "robot@example.com"),
                addr("张三", "zhang@example.com"),
            ],
            |_| unreachable!("nothing was typed"),
        );
        suggestions.edited(Field::To, "", text);
        suggestions
    }

    fn emails(suggestions: &Suggestions) -> Vec<&str> {
        let shown = suggestions.under(Field::To);
        shown.iter().map(|a| &*a.email).collect()
    }

    #[test]
    fn suggests_for_the_last_entry_words_starting_with_it_first() {
        for (text, expected) in [
            (
                "b",
                &["bob@example.com", "jacob@example.com", "robot@example.com"][..],
            ),
            ("BOB", &["bob@example.com"]),
            ("ja", &["jacob@example.com", "jane@example.com"]),
            ("\"Doe, Ja", &["jane@example.com"]),
            ("bob@example.com; 张", &["zhang@example.com"]),
            ("bob <bo", &["bob@example.com"]),
            ("nobody", &[]),
            ("bob, ", &[]),
            ("", &[]),
        ] {
            assert_eq!(emails(&typed(text)), expected, "{text:?}");
        }
    }

    #[test]
    fn an_address_typed_whole_is_replaced_only_by_a_pick() {
        let mut suggestions = typed("ob@example.com");
        assert_eq!(
            emails(&suggestions),
            ["jacob@example.com", "bob@example.com"]
        );
        assert_eq!(suggestions.chosen(Field::To), None);
        suggestions.highlight_next();
        let chosen = suggestions.chosen(Field::To).unwrap();
        assert_eq!(chosen.email, "jacob@example.com");
        // Nothing to add to an address the book has.
        assert!(emails(&typed("Bob <BOB@example.com>")).is_empty());
    }

    #[test]
    fn the_highlight_stays_in_the_list() {
        let mut suggestions = typed("ja");
        assert_eq!(suggestions.highlighted(), Some(0));
        suggestions.highlight_previous();
        assert_eq!(suggestions.highlighted(), Some(0));
        suggestions.highlight_next();
        suggestions.highlight_next();
        assert_eq!(suggestions.highlighted(), Some(1));
        let mut none = typed("nobody");
        none.highlight_next();
        none.highlight_previous();
        assert_eq!(none.highlighted(), None);
    }

    #[test]
    fn suggests_only_for_the_entry_and_field_being_typed() {
        let mut suggestions = typed("b, ja");
        assert!(!suggestions.under(Field::To).is_empty());
        assert!(suggestions.under(Field::Cc).is_empty());
        assert_eq!(suggestions.chosen(Field::Cc), None);
        suggestions.edited(Field::To, "b, ja", "bo, ja");
        assert!(suggestions.under(Field::To).is_empty());
    }

    #[test]
    fn what_was_typed_before_the_book_came_gets_suggestions() {
        let book = || vec![addr("Bob", "bob@example.com")];
        let mut suggestions = Suggestions::default();
        suggestions.edited(Field::Cc, "", "bo");
        assert!(suggestions.under(Field::Cc).is_empty());
        suggestions.load(book(), |field| {
            assert_eq!(field, Field::Cc);
            "bo".into()
        });
        assert_eq!(suggestions.under(Field::Cc), book());
    }

    #[test]
    fn completing_keeps_the_other_entries() {
        let jane = addr("Doe, Jane", "jane@example.com");
        for (text, expected) in [
            ("ja", "\"Doe, Jane\" <jane@example.com>"),
            ("\"Doe, Ja", "\"Doe, Jane\" <jane@example.com>"),
            (
                "\"Roe, R\" <r@example.com>,ja",
                "\"Roe, R\" <r@example.com>, \"Doe, Jane\" <jane@example.com>",
            ),
        ] {
            let completed = complete(text, &jane);
            assert_eq!(completed, expected);
            assert!(parse_addresses(&completed).is_ok());
        }
    }
}
