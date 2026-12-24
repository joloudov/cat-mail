# Message templates and quick replies

- Date: 2026-12-22 (revised after review, 2026-12-24)
- Type: feature

## Background

Users need reusable subjects and bodies that can be inserted quickly in the composer; templates are maintained in Settings.

## Decisions

- Templates are frontend preferences stored in the `templates` array of `settings.json` (`MailTemplate`: name, default subject, body), not in the engine database, so config-directory backups include them naturally.
- Settings gets a dedicated Templates section for adding, editing, and deleting templates. Deleting asks first, as for rules and tokens: the text can't be brought back.
- The composer footer's Templates menu inserts the body at the cursor. The button shows only once there is a template; until then Settings › Templates says where they are used.
- A template's subject only fills an empty one. Replacing it would drop the "Re:" of a reply, the main use of quick replies, or what the user typed.
- Body insertion uses the rich-text editor's `insertContentAt` command, so saving generates plain text and HTML like any other edit. Several lines become paragraphs; a single line is inserted as text, since a paragraph would split the sentence at the cursor.
- Ids aren't stored: templates are numbered as the file is read, and a new one gets the highest id in use plus one. Editing and deleting go by id, so an id repeated in a file edited by hand would have changed or deleted another template too. A stored counter isn't needed either, and a field only `Settings` uses makes the module structure check treat all its fields as leaked.

## Implementation

- `catmail-frontend/src/settings/templates.rs`: `MailTemplate` (its summary line, filling an empty subject), `Settings` helpers, the delete prompt, and unit tests; `Settings::default` includes `templates`.
- `catmail-gui/src/windows/settings/templates.rs`: Templates settings page and edit dialog; wired into `windows/settings/mod.rs`.
- `catmail-gui/src/windows/composer/rich.rs`: `Rich::insert_text`; `composer/mod.rs` and `view.rs`: Templates menu, application logic, and controlled subject input so template subjects update the field.
- All four locale catalogs include the new settings/composer strings; `catmail-gui/src/tests/settings.rs` covers creating a template in Settings and inserting it in the composer, keeping a reply's subject, and confirming a deletion; `rich.rs` tests single-line and multi-line insertion.
