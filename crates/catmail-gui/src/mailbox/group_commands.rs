//! Sidebar context-menu commands for user-defined account groups.

use std::rc::Rc;

use catmail_core::AccountId;
use catmail_frontend::confirm::Confirm;
use catmail_frontend::settings::sidebar::GroupId;
use nsh_core::element::desktop::MenuItem;

use crate::form::{self, NameRequest, ask_name};
use crate::shell::i18n;
use crate::shell::{self, Window};

/// Opens the context menu for a custom group, or the sidebar's root area when `group` is
/// `None` (All Inboxes or empty space).
pub fn group_menu(w: Window, group: Option<GroupId>) {
    let sidebar = shell::settings().sidebar;
    let mut items =
        vec![MenuItem::new(i18n::t("sidebar.group.new")).on_select(move || new_group(w))];
    if let Some(id) = group
        && let Some(current) = sidebar.group(id)
    {
        let name = current.name.clone();
        items.push(MenuItem::separator());
        items.push(MenuItem::new(i18n::t("common.rename")).on_select(move || {
            rename_group(w, id);
        }));
        items.push(MenuItem::new(i18n::t("common.delete")).on_select(move || {
            delete_group(w, id, name.clone());
        }));
    }
    let present = move || group.is_none_or(|id| shell::settings().sidebar.group(id).is_some());
    w.open_menu_while(present, items);
}

/// Adds or removes `account` from group `id`.
pub fn toggle_account(_w: Window, group: GroupId, account: AccountId) {
    shell::update_settings(|settings| settings.sidebar.toggle_account(group, account));
}

/// Prompts for a name and appends a new expanded group at the end of the root sections.
pub fn new_group(w: Window) {
    ask_name(
        w,
        NameRequest {
            title: i18n::key("sidebar.group.new_title"),
            name: String::new(),
            placeholder_key: Some("sidebar.group.name_placeholder"),
            ok_key: "common.create",
            failure_key: "error.change_name",
            may_be_empty: false,
            masked: false,
            request: Rc::new(|name| {
                Box::pin(async move {
                    shell::update_settings(|settings| {
                        settings.sidebar.create_group(name.trim().to_owned());
                    });
                    Ok(())
                })
            }),
        },
    );
}

/// Prompts for a new name for custom group `id`.
pub fn rename_group(w: Window, id: GroupId) {
    let Some(current) = shell::settings().sidebar.group(id).map(|g| g.name.clone()) else {
        return;
    };
    ask_name(
        w,
        NameRequest {
            title: i18n::key("sidebar.group.rename_title").arg("name", &current),
            name: current,
            placeholder_key: Some("sidebar.group.name_placeholder"),
            ok_key: "common.rename",
            failure_key: "error.change_name",
            may_be_empty: false,
            masked: false,
            request: Rc::new(move |name| {
                Box::pin(async move {
                    shell::update_settings(|settings| {
                        settings.sidebar.rename_group(id, name.trim().to_owned());
                    });
                    Ok(())
                })
            }),
        },
    );
}

/// Confirms and deletes custom group `id`; its accounts are left untouched.
pub fn delete_group(w: Window, id: GroupId, name: String) {
    let answer = form::confirmed(
        w,
        Confirm {
            title: i18n::key("sidebar.group.delete_title").arg("name", &name),
            description: i18n::key("sidebar.group.delete_desc"),
            action: i18n::key("common.delete"),
        },
    );
    w.spawn(async move {
        if answer.await {
            shell::update_settings(|settings| settings.sidebar.remove_group(id));
        }
    });
}
