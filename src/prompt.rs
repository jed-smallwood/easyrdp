//! The sign-in dialog shown when a connection has no stored password.

use adw::prelude::*;

use crate::profile::Profile;

pub struct Answer {
    pub profile: Profile,
    pub password: String,
    pub remember: bool,
}

/// Asks for a username and password. `message` explains why we're asking
/// again, e.g. after a failed sign-in.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    profile: Profile,
    message: Option<&str>,
    on_answer: impl Fn(Answer) + 'static,
) {
    let dialog = adw::AlertDialog::builder()
        .heading(format!("Sign In to {}", profile.host))
        .body(message.unwrap_or(""))
        .default_response("connect")
        .close_response("cancel")
        .build();
    dialog.add_responses(&[("cancel", "Cancel"), ("connect", "Connect")]);
    dialog.set_response_appearance("connect", adw::ResponseAppearance::Suggested);

    let user = adw::EntryRow::builder()
        .title("Username")
        .text(profile.display_user())
        .activates_default(true)
        .build();
    let password = adw::PasswordEntryRow::builder()
        .title("Password")
        .activates_default(true)
        .build();
    let remember = adw::SwitchRow::builder()
        .title("Remember Password")
        .active(true)
        .visible(profile.path.is_some())
        .build();

    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    list.append(&user);
    list.append(&password);
    list.append(&remember);
    dialog.set_extra_child(Some(&list));

    let focus: &gtk::Widget = if profile.username.is_empty() { user.upcast_ref() } else { password.upcast_ref() };
    dialog.set_focus(Some(focus));

    dialog.connect_response(None, move |_, response| {
        if response != "connect" {
            return;
        }
        let mut profile = profile.clone();
        profile.set_user(&user.text());
        on_answer(Answer {
            profile,
            password: password.text().into(),
            remember: remember.is_visible() && remember.is_active(),
        });
    });
    dialog.present(Some(parent));
}
