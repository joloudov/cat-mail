//! Message templates the user saves to insert in the composer, stored in `settings.json`.

use serde::{Deserialize, Deserializer, Serialize};

use super::Settings;
use crate::confirm::Confirm;
use crate::i18n::Text;

/// A reusable message template: subject and plain-text body inserted in the composer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailTemplate {
    /// Tells it apart while the app runs. Not stored: templates are numbered as they are read.
    #[serde(skip)]
    pub id: u64,
    pub name: String,
    pub subject: String,
    pub body: String,
}

/// Reads the templates and numbers them in order. Editing and deleting go by id, so an id
/// repeated in a file edited by hand would change another template too.
pub(super) fn numbered<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<MailTemplate>, D::Error> {
    let mut templates = Vec::<MailTemplate>::deserialize(from)?;
    for (id, template) in (1..).zip(&mut templates) {
        template.id = id;
    }
    Ok(templates)
}

impl MailTemplate {
    /// The line that tells it apart in a list: its subject, or else how its text starts.
    pub fn summary(&self) -> &str {
        if self.subject.trim().is_empty() {
            self.body.lines().next().unwrap_or_default()
        } else {
            &self.subject
        }
    }

    /// Fills a draft's `subject` if it is empty: a reply keeps its "Re:", and what the user
    /// typed stays.
    pub fn fill_subject(&self, subject: &mut String) {
        if subject.trim().is_empty() {
            subject.clone_from(&self.subject);
        }
    }
}

impl Settings {
    /// Returns an empty template under an unused id, to fill in and save.
    pub fn new_template(&self) -> MailTemplate {
        MailTemplate {
            id: self.templates.iter().map(|t| t.id).max().unwrap_or(0) + 1,
            ..MailTemplate::default()
        }
    }

    /// Replaces the template with the same id, or adds it.
    pub fn save_template(&mut self, template: MailTemplate) {
        match self.templates.iter_mut().find(|t| t.id == template.id) {
            Some(saved) => *saved = template,
            None => self.templates.push(template),
        }
    }

    pub fn remove_template(&mut self, id: u64) {
        self.templates.retain(|t| t.id != id);
    }
}

/// Builds the confirmation prompt to delete the template called `name`.
pub fn delete_template(name: &str) -> Confirm {
    Confirm {
        title: Text::key("settings.templates.delete_title").arg("name", name),
        description: Text::key("settings.templates.delete_desc"),
        action: Text::key("common.delete"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template(subject: &str, body: &str) -> MailTemplate {
        MailTemplate {
            subject: subject.into(),
            body: body.into(),
            ..MailTemplate::default()
        }
    }

    #[test]
    fn templates_are_added_replaced_and_removed() {
        let mut settings = Settings::default();
        for name in ["Invoice", "Thanks"] {
            let mut new = settings.new_template();
            new.name = name.into();
            settings.save_template(new);
        }
        let mut changed = settings.templates[0].clone();
        changed.body = "Hi".into();
        settings.save_template(changed.clone());
        assert_eq!(settings.templates.len(), 2);
        assert_eq!(settings.templates[0], changed);
        settings.remove_template(changed.id);
        assert_eq!(settings.templates.len(), 1);
        assert_eq!(settings.templates[0].name, "Thanks");
        assert_ne!(settings.new_template().id, settings.templates[0].id);
    }

    #[test]
    fn templates_read_from_a_file_have_ids_of_their_own() {
        let mut settings: Settings = serde_json::from_str(
            r#"{"templates": [{"id": 7, "name": "A"}, {"id": 7, "name": "B"}, {"name": "C"}]}"#,
        )
        .unwrap();
        settings.remove_template(settings.templates[1].id);
        let names: Vec<_> = settings.templates.iter().map(|t| &t.name).collect();
        assert_eq!(names, ["A", "C"]);
        assert!(!serde_json::to_string(&settings).unwrap().contains("\"id\""));
    }

    #[test]
    fn a_summary_is_the_subject_or_the_first_line() {
        assert_eq!(template("Your invoice", "Hello").summary(), "Your invoice");
        assert_eq!(template(" ", "Hello\nBob").summary(), "Hello");
        assert_eq!(template("", "").summary(), "");
    }

    #[test]
    fn only_an_empty_subject_is_filled() {
        let filled = |subject: &str| {
            let mut subject = subject.to_owned();
            template("Your invoice", "").fill_subject(&mut subject);
            subject
        };
        assert_eq!(filled(""), "Your invoice");
        assert_eq!(filled("Re: Lunch"), "Re: Lunch");
    }
}
