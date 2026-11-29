//! Passwords in the desktop keyring (GNOME Keyring / KWallet via Secret Service).
//!
//! Entries are keyed by host, user and domain rather than by connection name,
//! so renaming a connection keeps its password and connections to the same
//! account share one.

use std::collections::HashMap;

use libsecret::{Schema, SchemaAttributeType, SchemaFlags};

use crate::profile::Profile;

fn schema() -> Schema {
    let attrs = HashMap::from([
        ("host", SchemaAttributeType::String),
        ("username", SchemaAttributeType::String),
        ("domain", SchemaAttributeType::String),
    ]);
    Schema::new("io.github.RdpLauncher.Password", SchemaFlags::NONE, attrs)
}

fn attributes(p: &Profile) -> HashMap<&str, &str> {
    HashMap::from([
        ("host", p.host.as_str()),
        ("username", p.username.as_str()),
        ("domain", p.domain.as_str()),
    ])
}

pub fn lookup(p: &Profile) -> Option<String> {
    if p.host.is_empty() || p.username.is_empty() {
        return None;
    }
    match libsecret::password_lookup_sync(Some(&schema()), attributes(p), gtk::gio::Cancellable::NONE) {
        Ok(found) => found.map(Into::into),
        Err(err) => {
            eprintln!("keyring lookup failed: {err}");
            None
        }
    }
}

pub fn store(p: &Profile, password: &str) -> Result<(), String> {
    let label = format!("Remote desktop password for {} on {}", p.display_user(), p.host);
    libsecret::password_store_sync(
        Some(&schema()),
        attributes(p),
        Some(libsecret::COLLECTION_DEFAULT),
        &label,
        password,
        gtk::gio::Cancellable::NONE,
    )
    .map_err(|e| e.to_string())
}

pub fn clear(p: &Profile) {
    if p.host.is_empty() || p.username.is_empty() {
        return;
    }
    if let Err(err) = libsecret::password_clear_sync(Some(&schema()), attributes(p), gtk::gio::Cancellable::NONE) {
        eprintln!("keyring clear failed: {err}");
    }
}
