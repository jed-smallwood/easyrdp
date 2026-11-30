//! Passwords in the desktop keyring (GNOME Keyring / KWallet via Secret Service).
//!
//! Entries are keyed by host, user and domain rather than by connection name,
//! so renaming a connection keeps its password and connections to the same
//! account share one.

use std::collections::HashMap;

use libsecret::{Schema, SchemaAttributeType, SchemaFlags};

use crate::profile::Profile;

const SCHEMA: &str = "io.github.jed_smallwood.PlainRDP.Password";
/// Passwords saved under the app's earlier names, newest first: EasyRDP,
/// Frontdesk, rdp-launcher.
const LEGACY_SCHEMAS: &[&str] = &[
    "io.github.jed_smallwood.EasyRDP.Password",
    "io.github.jed_smallwood.Frontdesk.Password",
    "io.github.RdpLauncher.Password",
];

fn schema_named(name: &str) -> Schema {
    let attrs = HashMap::from([
        ("host", SchemaAttributeType::String),
        ("username", SchemaAttributeType::String),
        ("domain", SchemaAttributeType::String),
    ]);
    Schema::new(name, SchemaFlags::NONE, attrs)
}

fn schema() -> Schema {
    schema_named(SCHEMA)
}

/// Moves a password saved under an earlier name to the current schema.
fn migrate_legacy(p: &Profile) -> Option<String> {
    LEGACY_SCHEMAS.iter().find_map(|name| {
        let legacy = schema_named(name);
        let found: String = libsecret::password_lookup_sync(Some(&legacy), attributes(p), gtk::gio::Cancellable::NONE)
            .ok()??
            .into();
        if store(p, &found).is_ok() {
            let _ = libsecret::password_clear_sync(Some(&legacy), attributes(p), gtk::gio::Cancellable::NONE);
        }
        Some(found)
    })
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
        Ok(Some(found)) => Some(found.into()),
        Ok(None) => migrate_legacy(p),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_schemas_cover_every_earlier_name() {
        assert!(!LEGACY_SCHEMAS.contains(&SCHEMA));
        for old in ["EasyRDP", "Frontdesk", "RdpLauncher"] {
            assert!(LEGACY_SCHEMAS.iter().any(|s| s.contains(&format!(".{old}.Password"))), "{old}");
        }
    }
}
