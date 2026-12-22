//! User-defined message templates and quick replies stored in `settings.json`.

use serde::{Deserialize, Serialize};

use super::Settings;

/// A reusable message template: subject and plain-text body inserted in the composer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailTemplate {
    pub id: u64,
    pub name: String,
    pub subject: String,
    pub body: String,
}

impl Settings {
    /// Returns the template with `id`, if it still exists.
    pub fn template(&self, id: u64) -> Option<&MailTemplate> {
        self.templates.iter().find(|t| t.id == id)
    }

    /// Appends a template and returns its new id.
    pub fn add_template(&mut self, name: String, subject: String, body: String) -> u64 {
        let id = self
            .templates
            .iter()
            .map(|t| t.id)
            .max()
            .unwrap_or(0)
            .max(self.next_template_id.saturating_sub(1))
            + 1;
        self.next_template_id = id.saturating_add(1);
        self.templates.push(MailTemplate {
            id,
            name,
            subject,
            body,
        });
        id
    }

    /// Updates template `id`, returning whether it existed.
    pub fn update_template(
        &mut self,
        id: u64,
        name: String,
        subject: String,
        body: String,
    ) -> bool {
        let Some(template) = self.templates.iter_mut().find(|t| t.id == id) else {
            return false;
        };
        template.name = name;
        template.subject = subject;
        template.body = body;
        true
    }

    /// Deletes template `id`, returning whether it existed.
    pub fn remove_template(&mut self, id: u64) -> bool {
        let before = self.templates.len();
        self.templates.retain(|t| t.id != id);
        self.templates.len() != before
    }
}
