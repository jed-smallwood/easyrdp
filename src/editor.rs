//! The connection editor: one dialog with General, Display, Devices and
//! Advanced tabs.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

use crate::credentials;
use crate::profile::{Audio, CertPolicy, Client, Network, Profile, ScreenMode};

const SIZES: &[(u32, u32)] = &[(1280, 720), (1600, 900), (1920, 1080), (2560, 1440)];

fn combo(title: &str, items: &[&str], selected: u32) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(items))
        .build();
    row.set_selected(selected);
    row
}

fn switch(title: &str, subtitle: &str, active: bool) -> adw::SwitchRow {
    adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .active(active)
        .build()
}

fn entry(title: &str, text: &str) -> adw::EntryRow {
    adw::EntryRow::builder().title(title).text(text).build()
}

fn group(title: &str, description: &str, rows: &[&gtk::Widget]) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).description(description).build();
    for row in rows {
        group.add(*row);
    }
    group
}

fn page(groups: &[adw::PreferencesGroup]) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    for g in groups {
        page.add(g);
    }
    page
}

/// Opens the editor. `on_save` receives the edited profile and the password
/// field (empty means "ask each time").
pub fn open(
    parent: &impl IsA<gtk::Widget>,
    original: Profile,
    title: &str,
    on_save: impl Fn(Profile, String) + 'static,
) {
    let p = &original;

    // General
    let name = entry("Name", &p.name);
    let host = entry("Computer", &p.host);
    let user = entry("Username", &p.display_user());
    let password = adw::PasswordEntryRow::builder().title("Password").build();
    if let Some(stored) = credentials::lookup(p) {
        password.set_text(&stored);
    }
    let general = page(&[
        group("Connection", "", &[name.upcast_ref(), host.upcast_ref()]),
        group(
            "Sign In",
            "Use DOMAIN\\user for domain accounts. Passwords are kept in your keyring; leave it empty to be asked each time.",
            &[user.upcast_ref(), password.upcast_ref()],
        ),
    ]);

    // Display
    let mode = combo(
        "Mode",
        &["Window", "Full Screen", "Full Screen on All Monitors"],
        match p.screen {
            ScreenMode::Window => 0,
            ScreenMode::Fullscreen => 1,
            ScreenMode::AllMonitors => 2,
        },
    );
    let size_labels: Vec<String> = std::iter::once("Automatic".to_string())
        .chain(SIZES.iter().map(|(w, h)| format!("{w} × {h}")))
        .chain(std::iter::once("Custom".to_string()))
        .collect();
    let size_refs: Vec<&str> = size_labels.iter().map(String::as_str).collect();
    let custom_index = SIZES.len() as u32 + 1;
    let size_index = match p.size {
        None => 0,
        Some(s) => SIZES.iter().position(|&x| x == s).map_or(custom_index, |i| i as u32 + 1),
    };
    let size = combo("Window Size", &size_refs, size_index);
    let (w, h) = p.size.unwrap_or((1920, 1080));
    let width = adw::SpinRow::with_range(640.0, 16384.0, 1.0);
    width.set_title("Width");
    width.set_value(w as f64);
    let height = adw::SpinRow::with_range(480.0, 16384.0, 1.0);
    height.set_title("Height");
    height.set_value(h as f64);
    let dynamic = switch(
        "Match Window Size",
        "Change the remote resolution when the window is resized",
        p.dynamic_resolution,
    );
    let bar = switch(
        "Connection Bar",
        "Show a bar at the top in full screen to minimize, leave full screen or disconnect",
        p.connection_bar,
    );
    let depth = combo(
        "Colors",
        &["Best Quality (32-bit)", "True Color (24-bit)", "High Color (16-bit)"],
        match p.color_depth {
            24 => 1,
            16 => 2,
            _ => 0,
        },
    );
    let update_size_rows = {
        let (mode, size, width, height) = (mode.clone(), size.clone(), width.clone(), height.clone());
        move || {
            let windowed = mode.selected() == 0;
            let custom = size.selected() == custom_index;
            size.set_visible(windowed);
            width.set_visible(windowed && custom);
            height.set_visible(windowed && custom);
        }
    };
    update_size_rows();
    let u = update_size_rows.clone();
    mode.connect_selected_notify(move |_| u());
    size.connect_selected_notify(move |_| update_size_rows());
    let display = page(&[group(
        "Display",
        "To leave full screen, press Ctrl+Alt+Enter (X11 client) or Right Shift+Enter (SDL client). The connection bar needs the X11 client.",
        &[
            mode.upcast_ref(),
            size.upcast_ref(),
            width.upcast_ref(),
            height.upcast_ref(),
            dynamic.upcast_ref(),
            bar.upcast_ref(),
            depth.upcast_ref(),
        ],
    )]);

    // Devices
    let audio = combo(
        "Remote Audio",
        &["Play on This Computer", "Play on Remote Computer", "Don't Play"],
        match p.audio {
            Audio::Local => 0,
            Audio::Remote => 1,
            Audio::Off => 2,
        },
    );
    let mic = switch("Microphone", "Let the remote computer use your microphone", p.microphone);
    let clipboard = switch("Clipboard", "Copy and paste between computers", p.clipboard);
    let home = switch("Home Folder", "Show your home folder as a drive on the remote computer", p.share_home);
    let printers = switch("Printers", "", p.printers);
    let smartcards = switch("Smart Cards", "", p.smartcards);
    let devices = page(&[
        group("Sound", "", &[audio.upcast_ref(), mic.upcast_ref()]),
        group(
            "Sharing",
            "",
            &[clipboard.upcast_ref(), home.upcast_ref(), printers.upcast_ref(), smartcards.upcast_ref()],
        ),
    ]);

    // Advanced
    let network = combo(
        "Connection Speed",
        &["Detect Automatically", "Local Network", "Broadband", "Slow Connection"],
        match p.network {
            Network::Auto => 0,
            Network::Lan => 1,
            Network::Broadband => 2,
            Network::Modem => 3,
        },
    );
    let gateway = entry("Remote Desktop Gateway", &p.gateway);
    let certs = combo(
        "Server Certificates",
        &["Ask When Unknown or Changed", "Trust on First Connection", "Accept Any (Insecure)"],
        match p.certificates {
            CertPolicy::Ask => 0,
            CertPolicy::TrustFirstUse => 1,
            CertPolicy::Ignore => 2,
        },
    );
    let client = combo(
        "Client",
        &["Automatic", "SDL (Wayland)", "X11"],
        match p.client {
            Client::Auto => 0,
            Client::Sdl => 1,
            Client::X11 => 2,
        },
    );
    client.set_subtitle("Automatic uses X11 for full screen when the connection bar is on, SDL otherwise");
    let extra = entry("Extra Arguments", &p.extra_args);
    let advanced = page(&[
        group("Network", "Leave the gateway empty to connect directly.", &[network.upcast_ref(), gateway.upcast_ref()]),
        group("Security", "", &[certs.upcast_ref()]),
        group(
            "FreeRDP",
            "Additional command-line options passed to FreeRDP, such as /gfx:AVC444.",
            &[client.upcast_ref(), extra.upcast_ref()],
        ),
    ]);

    // Keep the name in step with the computer until the user names it.
    let follows = Rc::new(Cell::new(p.name.is_empty() || p.name == p.host));
    let syncing = Rc::new(Cell::new(false));
    {
        let (follows, syncing) = (follows.clone(), syncing.clone());
        name.connect_changed(move |_| {
            if !syncing.get() {
                follows.set(false);
            }
        });
    }

    // Dialog chrome
    let stack = adw::ViewStack::new();
    stack.add_titled(&general, Some("general"), "General");
    stack.add_titled(&display, Some("display"), "Display");
    stack.add_titled(&devices, Some("devices"), "Devices");
    stack.add_titled(&advanced, Some("advanced"), "Advanced");

    let switcher = adw::InlineViewSwitcher::builder()
        .stack(&stack)
        .homogeneous(true)
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(6)
        .build();

    let cancel = gtk::Button::with_label("Cancel");
    let save = gtk::Button::builder()
        .label("Save")
        .css_classes(["suggested-action"])
        .sensitive(!p.host.trim().is_empty())
        .build();
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    header.pack_start(&cancel);
    header.pack_end(&save);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.add_top_bar(&switcher);
    toolbar.set_content(Some(&stack));

    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(560)
        .content_height(640)
        .child(&toolbar)
        .default_widget(&save)
        .build();

    {
        let (save, name, follows, syncing) = (save.clone(), name.clone(), follows.clone(), syncing.clone());
        host.connect_changed(move |host| {
            save.set_sensitive(!host.text().trim().is_empty());
            if follows.get() {
                syncing.set(true);
                name.set_text(host.text().trim());
                syncing.set(false);
            }
        });
    }
    {
        let dialog = dialog.clone();
        cancel.connect_clicked(move |_| {
            dialog.close();
        });
    }
    {
        let dialog = dialog.clone();
        save.connect_clicked(move |_| {
            let mut p = original.clone();
            p.host = host.text().trim().to_string();
            p.name = match name.text().trim() {
                "" => p.host.clone(),
                n => n.to_string(),
            };
            p.username.clear();
            p.domain.clear();
            p.set_user(&user.text());
            p.screen = match mode.selected() {
                1 => ScreenMode::Fullscreen,
                2 => ScreenMode::AllMonitors,
                _ => ScreenMode::Window,
            };
            p.size = match size.selected() {
                0 => None,
                i if i == custom_index => Some((width.value() as u32, height.value() as u32)),
                i => SIZES.get(i as usize - 1).copied(),
            };
            p.dynamic_resolution = dynamic.is_active();
            p.connection_bar = bar.is_active();
            p.color_depth = [32, 24, 16][depth.selected().min(2) as usize];
            p.audio = [Audio::Local, Audio::Remote, Audio::Off][audio.selected().min(2) as usize];
            p.microphone = mic.is_active();
            p.clipboard = clipboard.is_active();
            p.share_home = home.is_active();
            p.printers = printers.is_active();
            p.smartcards = smartcards.is_active();
            p.network = [Network::Auto, Network::Lan, Network::Broadband, Network::Modem][network.selected().min(3) as usize];
            p.gateway = gateway.text().trim().to_string();
            p.certificates =
                [CertPolicy::Ask, CertPolicy::TrustFirstUse, CertPolicy::Ignore][certs.selected().min(2) as usize];
            p.extra_args = extra.text().trim().to_string();
            p.client = [Client::Auto, Client::Sdl, Client::X11][client.selected().min(2) as usize];

            if shlex::split(&p.extra_args).is_none() {
                stack.set_visible_child_name("advanced");
                extra.add_css_class("error");
                return;
            }
            on_save(p, password.text().into());
            dialog.close();
        });
    }

    dialog.present(Some(parent));
}
