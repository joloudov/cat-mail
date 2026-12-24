//! Settings › Templates section: manage saved message templates.

use std::rc::Rc;

use catmail_frontend::settings::MailTemplate;
use catmail_frontend::settings::templates::delete_template;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::buttons::{Size, icon_button, labelled_button};
use crate::form;
use crate::icons::{Icon, icon};
use crate::shell;
use crate::shell::Window;
use crate::shell::i18n;

use super::{has_templates, help, lines, prefs, section_title};

/// The template open in the edit dialog, if any.
type Editing = Signal<Option<MailTemplate>>;

pub fn templates(w: Window) -> impl IntoElement {
    let editing: Editing = signal(None);
    view()
        .gap(px(12.0))
        .child(section_title(i18n::key("settings.nav.templates")))
        // The composer has no Templates button until there is one, so say where they go.
        .child(when(
            move || !has_templates(w),
            || help(i18n::key("settings.templates.help")),
        ))
        .child(each(
            move || prefs(w, |s| s.templates.clone()),
            |template| template.id,
            move |template, _| dynamic(move || row(w, template.get(), editing)),
        ))
        .child(view().flex_row().child(labelled_button(
            Icon::Plus,
            i18n::key("settings.templates.add"),
            true,
            || true,
            move || editing.set(Some(shell::settings().new_template())),
        )))
        .child(dynamic(move || match editing.get() {
            Some(template) => edit_dialog(w, template, editing).into_element(),
            None => view().into_element(),
        }))
}

fn row(w: Window, template: MailTemplate, editing: Editing) -> AnyElement {
    let id = template.id;
    let name = template.name.clone();
    view()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(move || theme().border)
        .child(icon(|| Icon::DocumentText, 16.0).text_color(move || theme().muted_foreground))
        .child(lines(
            name.clone(),
            help(template.summary().to_owned()).number_of_lines(1),
        ))
        .child(icon_button(
            || Icon::PencilSquare,
            i18n::key("settings.templates.edit").arg("name", &name),
            || true,
            Size::Row,
            move || editing.set(Some(template.clone())),
        ))
        .child(icon_button(
            || Icon::Trash,
            i18n::key("settings.templates.delete").arg("name", &name),
            || true,
            Size::Row,
            move || {
                form::confirm_then(w, delete_template(&name), move || {
                    shell::update_settings(|s| s.remove_template(id));
                });
            },
        ))
        .into_element()
}

fn edit_dialog(w: Window, template: MailTemplate, editing: Editing) -> impl IntoElement {
    // A saved template always has a name.
    let title = if template.name.is_empty() {
        "settings.templates.add_title"
    } else {
        "settings.templates.edit_title"
    };
    let id = template.id;
    let name = signal(template.name);
    let subject = signal(template.subject);
    let body = signal(template.body);
    let input = |value: Signal<String>| {
        form::text_input()
            .default_value(value.get_untracked())
            .on_change(move |text: &str| value.set(text.to_owned()))
    };
    let close = move || editing.set(None);
    let save = move || {
        let name = name.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let template = MailTemplate {
            id,
            name,
            subject: subject.get_untracked(),
            body: body.get_untracked(),
        };
        shell::update_settings(|s| s.save_template(template));
        close();
    };
    form::modal(
        w,
        520.0,
        close,
        view()
            .gap(px(12.0))
            .child(form::title(i18n::key(title)))
            .child(form::field(
                i18n::key("settings.templates.name"),
                None,
                input(name).auto_focus(true),
            ))
            .child(form::field(
                i18n::key("settings.templates.subject"),
                None,
                input(subject).auto_correct(true),
            ))
            .child(form::field(
                i18n::key("settings.templates.body"),
                None,
                input(body).auto_correct(true).multiline(true).h(px(180.0)),
            ))
            .child(form::actions(
                Some(Rc::new(close)),
                i18n::key("common.save"),
                || false,
                save,
            )),
    )
}
