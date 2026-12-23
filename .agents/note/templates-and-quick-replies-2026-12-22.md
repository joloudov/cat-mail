# Message templates and quick replies

- Date: 2026-12-22
- Type: feature

## Background

Users need reusable subjects and bodies that can be inserted quickly in the composer; templates are maintained in Settings.

## Decisions

- Templates are frontend preferences stored in the `templates` array of `settings.json` (`MailTemplate`: id, name, default subject, body), not in the engine database, so config-directory backups include them naturally.
- Settings gets a dedicated Templates section for adding, editing, and deleting templates. The composer footer's Templates menu fills the subject (when non-empty) and inserts the body at the cursor.
- Body insertion uses the rich-text editor's `insertContentAt` command as normal paragraphs, so saving generates plain text and HTML like any other edit.

## Implementation

- `catmail-frontend/src/settings/templates.rs`: `MailTemplate`, `Settings` helpers, and unit test; `Settings::default` includes `templates` and `next_template_id`.
- `catmail-gui/src/windows/settings/templates.rs`: Templates settings page and edit dialog; wired into `windows/settings/mod.rs`.
- `catmail-gui/src/windows/composer/rich.rs`: `Rich::insert_text`; `composer/mod.rs` and `view.rs`: Templates menu, application logic, and controlled subject input so template subjects update the field.
- All four locale catalogs include the new settings/composer strings; `catmail-gui/src/tests/settings.rs` covers creating a template in Settings and inserting it in the composer.
