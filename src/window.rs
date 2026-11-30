//! The main window: Quick Connect plus the list of saved connections.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::credentials;
use crate::editor;
use crate::freerdp::{self, Ending, Session};
use crate::profile::{self, Profile};
use crate::prompt;

pub struct Window {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    list: gtk::ListBox,
    quick: adw::EntryRow,
    profiles: RefCell<Vec<Profile>>,
    sessions: RefCell<HashMap<String, Session>>,
}

/// Identifies a session so a connection can't be opened twice at once.
fn session_key(p: &Profile) -> String {
    match &p.path {
        Some(path) => path.display().to_string(),
        None => format!("quick:{}", p.host.to_lowercase()),
    }
}

fn same_account(a: &Profile, b: &Profile) -> bool {
    a.host == b.host && a.username == b.username && a.domain == b.domain
}

impl Window {
    pub fn new(app: &adw::Application) -> Rc<Self> {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("PlainRDP")
            .default_width(520)
            .default_height(620)
            .width_request(360)
            .height_request(300)
            .build();

        // Header
        let add = gtk::Button::builder()
            .icon_name("list-add-symbolic")
            .tooltip_text("Add Connection")
            .action_name("win.new")
            .build();
        let menu = gio::Menu::new();
        menu.append(Some("_Import .rdp File…"), Some("win.import"));
        menu.append(Some("_About PlainRDP"), Some("win.about"));
        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text("Main Menu")
            .menu_model(&menu)
            .primary(true)
            .build();
        let header = adw::HeaderBar::new();
        header.pack_start(&add);
        header.pack_end(&menu_button);

        // Quick Connect
        let quick = adw::EntryRow::builder()
            .title("Computer name or address")
            .input_purpose(gtk::InputPurpose::Url)
            .build();
        let go = gtk::Button::builder()
            .icon_name("go-next-symbolic")
            .tooltip_text("Connect")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .action_name("win.quick-connect")
            .build();
        quick.add_suffix(&go);
        let quick_group = adw::PreferencesGroup::builder().title("Quick Connect").build();
        quick_group.add(&quick);

        // Saved connections
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build();
        let placeholder = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .margin_top(24)
            .margin_bottom(24)
            .margin_start(12)
            .margin_end(12)
            .build();
        placeholder.append(
            &gtk::Label::builder()
                .label("No saved connections yet")
                .css_classes(["dim-label"])
                .build(),
        );
        placeholder.append(
            &gtk::Button::builder()
                .label("Add Connection")
                .halign(gtk::Align::Center)
                .css_classes(["pill"])
                .action_name("win.new")
                .build(),
        );
        list.set_placeholder(Some(&placeholder));
        let saved_group = adw::PreferencesGroup::builder().title("Saved Connections").build();
        saved_group.add(&list);

        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(24)
            .margin_top(24)
            .margin_bottom(24)
            .margin_start(12)
            .margin_end(12)
            .build();
        content.append(&quick_group);
        content.append(&saved_group);
        let clamp = adw::Clamp::builder().maximum_size(600).child(&content).build();
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&clamp)
            .build();

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&scroller));
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&toolbar));
        window.set_content(Some(&toasts));

        let this = Rc::new(Self {
            window,
            toasts,
            list,
            quick,
            profiles: RefCell::new(Vec::new()),
            sessions: RefCell::new(HashMap::new()),
        });
        this.setup_actions(app);
        this.reload();

        // Closing the launcher leaves running sessions open; the app keeps
        // going in the background until the last one ends.
        let weak = Rc::downgrade(&this);
        this.window.connect_close_request(move |window| {
            match weak.upgrade() {
                Some(this) if !this.sessions.borrow().is_empty() => {
                    window.set_visible(false);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        this
    }

    pub fn present(&self) {
        self.window.present();
    }

    fn setup_actions(self: &Rc<Self>, app: &adw::Application) {
        let add = |name: &str, f: fn(&Rc<Self>)| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(this) = weak.upgrade() {
                    f(&this);
                }
            });
            self.window.add_action(&action);
        };
        add("new", |this| this.edit(Profile::default(), true));
        add("import", |this| this.import());
        add("about", |this| this.about());
        add("quick-connect", |this| this.quick_connect());
        add("focus-quick", |this| {
            this.quick.grab_focus();
        });

        app.set_accels_for_action("win.new", &["<Control>n"]);
        app.set_accels_for_action("win.import", &["<Control>o"]);
        app.set_accels_for_action("win.focus-quick", &["<Control>l"]);
        app.set_accels_for_action("window.close", &["<Control>w"]);

        let weak = Rc::downgrade(self);
        self.quick.connect_entry_activated(move |_| {
            if let Some(this) = weak.upgrade() {
                this.quick_connect();
            }
        });
    }

    // -- List ---------------------------------------------------------------

    fn reload(self: &Rc<Self>) {
        *self.profiles.borrow_mut() = profile::load_all();
        self.rebuild_rows();
    }

    fn rebuild_rows(self: &Rc<Self>) {
        self.list.remove_all();
        let profiles = self.profiles.borrow().clone();
        for p in profiles {
            self.list.append(&self.build_row(p));
        }
    }

    fn build_row(self: &Rc<Self>, p: Profile) -> adw::ActionRow {
        let running = self.sessions.borrow().contains_key(&session_key(&p));
        let subtitle = match p.display_user() {
            u if u.is_empty() => p.host.clone(),
            u => format!("{u} · {}", p.host),
        };
        let row = adw::ActionRow::builder()
            .title(&p.name)
            .subtitle(&subtitle)
            .use_markup(false)
            .activatable(true)
            .build();
        row.add_prefix(&gtk::Image::from_icon_name("network-server-symbolic"));

        if running {
            row.add_suffix(
                &gtk::Label::builder()
                    .label("Connected")
                    .valign(gtk::Align::Center)
                    .css_classes(["caption-heading", "success"])
                    .build(),
            );
        }

        let menu = gio::Menu::new();
        let first = gio::Menu::new();
        if running {
            first.append(Some("_Disconnect"), Some("row.disconnect"));
        } else {
            first.append(Some("_Connect"), Some("row.connect"));
        }
        menu.append_section(None, &first);
        let middle = gio::Menu::new();
        middle.append(Some("_Edit…"), Some("row.edit"));
        middle.append(Some("D_uplicate"), Some("row.duplicate"));
        middle.append(Some("E_xport…"), Some("row.export"));
        menu.append_section(None, &middle);
        let last = gio::Menu::new();
        last.append(Some("_Delete"), Some("row.delete"));
        menu.append_section(None, &last);

        row.add_suffix(
            &gtk::MenuButton::builder()
                .icon_name("view-more-symbolic")
                .tooltip_text("More")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .menu_model(&menu)
                .build(),
        );

        let actions = gio::SimpleActionGroup::new();
        let add = |name: &str, f: fn(&Rc<Self>, Profile)| {
            let action = gio::SimpleAction::new(name, None);
            let (weak, p) = (Rc::downgrade(self), p.clone());
            action.connect_activate(move |_, _| {
                if let Some(this) = weak.upgrade() {
                    f(&this, p.clone());
                }
            });
            actions.add_action(&action);
        };
        add("connect", |this, p| this.connect(p));
        add("disconnect", |this, p| this.disconnect(&p));
        add("edit", |this, p| this.edit(p, false));
        add("duplicate", |this, p| this.duplicate(p));
        add("export", |this, p| this.export(p));
        add("delete", |this, p| this.confirm_delete(p));
        row.insert_action_group("row", Some(&actions));

        let weak = Rc::downgrade(self);
        row.connect_activated(move |_| {
            if let Some(this) = weak.upgrade() {
                this.connect(p.clone());
            }
        });
        row
    }

    fn toast(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::new(text));
    }

    // -- Connecting ---------------------------------------------------------

    fn quick_connect(self: &Rc<Self>) {
        let host = self.quick.text().trim().to_string();
        if host.is_empty() {
            self.quick.grab_focus();
            return;
        }
        // Connecting to a name that's already saved uses its settings.
        let saved = self
            .profiles
            .borrow()
            .iter()
            .find(|p| p.host.eq_ignore_ascii_case(&host) || p.name.eq_ignore_ascii_case(&host))
            .cloned();
        self.connect(saved.unwrap_or_else(|| Profile::new_for_host(&host)));
    }

    fn connect(self: &Rc<Self>, p: Profile) {
        if self.sessions.borrow().contains_key(&session_key(&p)) {
            self.toast(&format!("Already connected to {}", p.name));
            return;
        }
        match credentials::lookup(&p) {
            Some(password) => self.launch(p, Some(password)),
            None => self.ask_and_launch(p, None),
        }
    }

    fn ask_and_launch(self: &Rc<Self>, p: Profile, message: Option<&str>) {
        let weak = Rc::downgrade(self);
        let original = p.clone();
        prompt::ask(&self.window, p, message, move |answer| {
            let Some(this) = weak.upgrade() else { return };
            let mut p = answer.profile;
            // Remember a username typed for a saved connection.
            if p.path.is_some() && !same_account(&p, &original) {
                if let Err(e) = profile::save(&mut p) {
                    this.toast(&format!("Couldn't save the connection: {e}"));
                }
                this.reload();
            }
            if answer.remember
                && let Err(e) = credentials::store(&p, &answer.password)
            {
                this.toast(&format!("Couldn't save the password: {e}"));
            }
            this.launch(p, Some(answer.password));
        });
    }

    /// Picks a window size for "Automatic": 80% of the current monitor.
    fn auto_size(&self) -> (u32, u32) {
        let monitor = self
            .window
            .surface()
            .and_then(|s| gtk::gdk::Display::default()?.monitor_at_surface(&s));
        match monitor {
            Some(m) => {
                let g = m.geometry();
                let even = |v: i32| ((v as f64 * 0.8) as u32) & !1;
                (even(g.width()).max(800), even(g.height()).max(600))
            }
            None => (1600, 900),
        }
    }

    fn launch(self: &Rc<Self>, p: Profile, password: Option<String>) {
        let (client, kind) = match freerdp::resolve_client(&p) {
            Ok(found) => found,
            Err(message) => return self.show_error("Can't Connect", &message, None, &p, false),
        };
        let args = match freerdp::build_args(&p, kind, password.as_deref(), self.auto_size()) {
            Ok(args) => args,
            Err(message) => return self.show_error("Can't Connect", &message, None, &p, false),
        };

        let key = session_key(&p);
        let weak = Rc::downgrade(self);
        let ended_profile = p.clone();
        let session = Session::start(&p.name, client, &args, p.host.clone(), move |id, ending| {
            if let Some(this) = weak.upgrade() {
                this.session_ended(id, ended_profile, ending);
            }
        });
        match session {
            Ok(session) => {
                self.sessions.borrow_mut().insert(key, session);
                self.rebuild_rows();
                if p.path.is_none() {
                    self.offer_to_save(p);
                } else if p.screen != crate::profile::ScreenMode::Window {
                    self.toast(&format!(
                        "Connecting to {}… Press {} to leave full screen",
                        p.name,
                        kind.leave_fullscreen_keys()
                    ));
                } else {
                    self.toast(&format!("Connecting to {}…", p.name));
                }
            }
            Err(message) => self.show_error("Can't Connect", &message, None, &p, false),
        }
    }

    fn offer_to_save(self: &Rc<Self>, p: Profile) {
        let toast = adw::Toast::builder()
            .title(format!("Connecting to {}…", p.host))
            .button_label("Save")
            .timeout(6)
            .build();
        let weak = Rc::downgrade(self);
        toast.connect_button_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.edit(p.clone(), true);
            }
        });
        self.toasts.add_toast(toast);
    }

    fn disconnect(self: &Rc<Self>, p: &Profile) {
        if let Some(session) = self.sessions.borrow().get(&session_key(p)) {
            session.disconnect();
        }
    }

    fn session_ended(self: &Rc<Self>, id: u64, p: Profile, ending: Ending) {
        // The session may have moved to a new key if its connection was
        // renamed, so find it by id. Use the connection as it is now.
        let key = self.sessions.borrow().iter().find(|(_, s)| s.id() == id).map(|(k, _)| k.clone());
        let p = match key {
            Some(key) => {
                self.sessions.borrow_mut().remove(&key);
                self.profiles.borrow().iter().find(|o| session_key(o) == key).cloned().unwrap_or(p)
            }
            None => p,
        };
        self.rebuild_rows();

        // The launcher was closed while sessions ran. Bring it back to show
        // an error; otherwise quit once the last session has ended.
        if !self.window.is_visible() {
            if matches!(ending, Ending::Error { .. }) {
                self.window.present();
            } else if self.sessions.borrow().is_empty() {
                self.window.close();
                return;
            }
        }

        match ending {
            Ending::Normal => {}
            Ending::Notice(text) => self.toast(&format!("{}: {text}", p.name)),
            Ending::Error { title, message, auth, log } => {
                self.show_error(&title, &message, Some(&log), &p, auth)
            }
        }
    }

    fn show_error(self: &Rc<Self>, title: &str, message: &str, log: Option<&str>, p: &Profile, auth: bool) {
        let dialog = adw::AlertDialog::builder()
            .heading(title)
            .body(message)
            .close_response("close")
            .build();
        dialog.add_response("close", "Close");
        if auth {
            dialog.add_response("retry", "Try Again");
            dialog.set_response_appearance("retry", adw::ResponseAppearance::Suggested);
            dialog.set_default_response(Some("retry"));
        } else if p.path.is_some() {
            dialog.add_response("edit", "Edit Connection");
        }

        if let Some(log) = log.filter(|l| !l.trim().is_empty()) {
            let view = gtk::TextView::builder()
                .editable(false)
                .monospace(true)
                .wrap_mode(gtk::WrapMode::WordChar)
                .top_margin(6)
                .bottom_margin(6)
                .left_margin(6)
                .right_margin(6)
                .build();
            view.buffer().set_text(log);
            let scroller = gtk::ScrolledWindow::builder()
                .min_content_height(180)
                .child(&view)
                .css_classes(["card"])
                .build();
            let expander = gtk::Expander::builder().label("Details").child(&scroller).build();
            dialog.set_extra_child(Some(&expander));
        }

        let weak = Rc::downgrade(self);
        let p = p.clone();
        dialog.connect_response(None, move |_, response| {
            let Some(this) = weak.upgrade() else { return };
            match response {
                "retry" => this.ask_and_launch(p.clone(), Some("The username or password was incorrect.")),
                "edit" => this.edit(p.clone(), false),
                _ => {}
            }
        });
        dialog.present(Some(&self.window));
    }

    // -- Managing connections -----------------------------------------------

    fn edit(self: &Rc<Self>, p: Profile, is_new: bool) {
        let title = if is_new { "New Connection" } else { "Edit Connection" };
        let before = p.clone();
        let weak = Rc::downgrade(self);
        editor::open(&self.window, p, title, move |mut p, password| {
            let Some(this) = weak.upgrade() else { return };
            if let Err(e) = profile::save(&mut p) {
                this.toast(&format!("Couldn't save the connection: {e}"));
                return;
            }
            if !same_account(&before, &p) {
                this.forget_password_if_unused(&before, &p);
            }
            if password.is_empty() {
                this.forget_password_if_unused(&p, &p);
            } else if let Err(e) = credentials::store(&p, &password) {
                this.toast(&format!("Couldn't save the password: {e}"));
            }
            // A renamed connection keeps its running session.
            // (The removal is its own statement: a borrow in an `if let`
            // condition lasts until the end of the block.)
            if let Some(old) = &before.path
                && Some(old) != p.path.as_ref()
            {
                let moved = this.sessions.borrow_mut().remove(&old.display().to_string());
                if let Some(s) = moved {
                    this.sessions.borrow_mut().insert(session_key(&p), s);
                }
            }
            this.reload();
        });
    }

    /// Clears `account`'s stored password unless another saved connection
    /// (other than `except`) still uses it.
    fn forget_password_if_unused(&self, account: &Profile, except: &Profile) {
        let in_use = self
            .profiles
            .borrow()
            .iter()
            .any(|o| o.path != except.path && o.path != account.path && same_account(o, account));
        if !in_use {
            credentials::clear(account);
        }
    }

    fn duplicate(self: &Rc<Self>, p: Profile) {
        let mut copy = p;
        copy.path = None;
        copy.name = format!("{} (Copy)", copy.name);
        match profile::save(&mut copy) {
            Ok(()) => {
                self.reload();
                self.edit(copy, false);
            }
            Err(e) => self.toast(&format!("Couldn't duplicate the connection: {e}")),
        }
    }

    fn confirm_delete(self: &Rc<Self>, p: Profile) {
        let dialog = adw::AlertDialog::builder()
            .heading(format!("Delete “{}”?", p.name))
            .body("The saved connection and its stored password will be removed.")
            .default_response("cancel")
            .close_response("cancel")
            .build();
        dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some("delete"), move |_, _| {
            let Some(this) = weak.upgrade() else { return };
            match profile::delete(&p) {
                Ok(()) => {
                    this.forget_password_if_unused(&p, &p);
                    this.reload();
                    this.toast(&format!("Deleted {}", p.name));
                }
                Err(e) => this.toast(&format!("Couldn't delete the connection: {e}")),
            }
        });
        dialog.present(Some(&self.window));
    }

    fn rdp_filter() -> gio::ListStore {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Remote Desktop Files"));
        filter.add_pattern("*.rdp");
        filter.add_pattern("*.RDP");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        filters
    }

    fn import(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder()
            .title("Import Connection")
            .filters(&Self::rdp_filter())
            .build();
        let weak = Rc::downgrade(self);
        dialog.open_multiple(Some(&self.window), gio::Cancellable::NONE, move |result| {
            let (Some(this), Ok(files)) = (weak.upgrade(), result) else { return };
            let mut imported = 0;
            let mut reset: Vec<&str> = Vec::new();
            for file in files.iter::<gio::File>().flatten() {
                let Some(path) = file.path() else { continue };
                let result = profile::import_file(&path).and_then(|(mut p, r)| {
                    profile::save(&mut p)?;
                    Ok(r)
                });
                match result {
                    Ok(r) => {
                        imported += 1;
                        for x in r {
                            if !reset.contains(&x) {
                                reset.push(x);
                            }
                        }
                    }
                    Err(e) => this.toast(&format!("Couldn't import {}: {e}", path.display())),
                }
            }
            this.reload();
            match imported {
                0 => {}
                1 => this.toast("Imported 1 connection"),
                n => this.toast(&format!("Imported {n} connections")),
            }
            if !reset.is_empty() {
                this.toast(&format!(
                    "For safety, imported files can't set {}. Turn them on in Edit if you trust the file.",
                    reset.join(", ")
                ));
            }
        });
    }

    fn export(self: &Rc<Self>, p: Profile) {
        let dialog = gtk::FileDialog::builder()
            .title("Export Connection")
            .initial_name(format!("{}.rdp", p.name))
            .filters(&Self::rdp_filter())
            .build();
        let weak = Rc::downgrade(self);
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |result| {
            let (Some(this), Ok(file)) = (weak.upgrade(), result) else { return };
            let Some(path) = file.path() else { return };
            match profile::write_file(&p, &path) {
                Ok(()) => this.toast(&format!("Exported {}", p.name)),
                Err(e) => this.toast(&format!("Couldn't export: {e}")),
            }
        });
    }

    fn about(&self) {
        let client = freerdp::resolve_client(&Profile::default())
            .map(|(c, _)| c.display().to_string())
            .unwrap_or_else(|_| "not found".into());
        adw::AboutDialog::builder()
            .application_name("PlainRDP")
            .application_icon(crate::APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .comments(format!("A simple front end for FreeRDP.\n\nFreeRDP client: {client}"))
            .build()
            .present(Some(&self.window));
    }
}
