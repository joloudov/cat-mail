//! Settings › Templates section: manage saved message templates and quick replies.

use catmail_frontend::settings::MailTemplate;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::buttons::{Size, icon_button, labelled_button};
use crate::form;
use crate::icons::{Icon, icon};
use crate::shell;
use crate::shell::Window;
use crate::shell::i18n;

use super::{help, section_title};

#[derive(Clone, Default, PartialEq)]
struct Editing(Option<EditState>);

#[derive(Clone, PartialEq)]
struct EditState {
    id: Option<u64>,
    name: String,
    subject: String,
    body: String,
}

pub fn templates(w: Window) -> impl IntoElement {
    let listed = computed(move || {
        w.local::<crate::windows::settings::Prefs>()
            .with(|p| p.0.templates.clone())
    });
    let editing = computed(move || w.local::<Editing>().with(|e| e.0.clone()));
    let content = view()
        .gap(px(12.0))
        .child(section_title(i18n::key("settings.nav.templates")))
        .child(help(i18n::key("settings.templates.help")))
        .child(each(
            listed,
            |template| template.id,
            move |template, _| dynamic(move || row(w, &template.get())),
        ))
        .child(view().flex_row().child(labelled_button(
            Icon::Plus,
            i18n::key("settings.templates.add"),
            true,
            || true,
            move || {
                w.local::<Editing>().set(Editing(Some(EditState {
                    id: None,
                    name: String::new(),
                    subject: String::new(),
                    body: String::new(),
                })));
            },
        )));
    view()
        .gap(px(16.0))
        .child(content)
        .child(dynamic(move || match editing.get() {
            Some(state) => edit_dialog(w, state).into_element(),
            None => view().into_element(),
        }))
}

fn row(w: Window, template: &MailTemplate) -> AnyElement {
    let id = template.id;
    let name = template.name.clone();
    let preview = if !template.subject.trim().is_empty() {
        template.subject.clone()
    } else {
        template.body.lines().next().unwrap_or_default().to_owned()
    };
    let state = EditState {
        id: Some(id),
        name: template.name.clone(),
        subject: template.subject.clone(),
        body: template.body.clone(),
    };
    view()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(move || theme().border)
        .child(icon(|| Icon::DocumentText, 16.0).text_color(move || theme().muted_foreground))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(name.clone())
                        .number_of_lines(1)
                        .text_sm()
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(preview)
                        .number_of_lines(1)
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(icon_button(
            || Icon::PencilSquare,
            i18n::key("settings.templates.edit").arg("name", &name),
            || true,
            Size::Row,
            move || w.local::<Editing>().set(Editing(Some(state.clone()))),
        ))
        .child(icon_button(
            || Icon::Trash,
            i18n::key("settings.templates.delete").arg("name", &name),
            || true,
            Size::Row,
            move || {
                shell::update_settings(|settings| {
                    settings.remove_template(id);
                });
            },
        ))
        .into_element()
}

fn edit_dialog(w: Window, state: EditState) -> impl IntoElement {
    let name = signal(state.name.clone());
    let subject = signal(state.subject.clone());
    let body = signal(state.body.clone());
    let id = state.id;
    let valid = move || !name.get().trim().is_empty();
    let close = move || {
        w.local::<Editing>().set(Editing(None));
    };
    let save = move || {
        if !valid() {
            return;
        }
        let (n, s, b) = (
            name.get_untracked().trim().to_owned(),
            subject.get_untracked(),
            body.get_untracked(),
        );
        shell::update_settings(|settings| match id {
            Some(id) => {
                settings.update_template(id, n, s, b);
            }
            None => {
                settings.add_template(n, s, b);
            }
        });
        close();
    };
    form::modal(
        w,
        520.0,
        close,
        view()
            .gap(px(12.0))
            .child(form::title(i18n::key(if id.is_some() {
                "settings.templates.edit_title"
            } else {
                "settings.templates.add_title"
            })))
            .child(
                form::text_input()
                    .label(|| i18n::t("settings.templates.name"))
                    .placeholder(|| i18n::t("settings.templates.name"))
                    .value(move || name.get())
                    .auto_focus(true)
                    .on_change(move |t: &str| name.set(t.to_owned())),
            )
            .child(
                form::text_input()
                    .label(|| i18n::t("settings.templates.subject"))
                    .placeholder(|| i18n::t("settings.templates.subject"))
                    .value(move || subject.get())
                    .on_change(move |t: &str| subject.set(t.to_owned())),
            )
            .child(
                form::text_input()
                    .multiline(true)
                    .h(px(180.0))
                    .label(|| i18n::t("settings.templates.body"))
                    .placeholder(|| i18n::t("settings.templates.body"))
                    .value(move || body.get())
                    .on_change(move |t: &str| body.set(t.to_owned())),
            )
            .child(form::actions(
                Some(std::rc::Rc::new(close)),
                i18n::key("common.save"),
                || false,
                save,
            )),
    )
}
