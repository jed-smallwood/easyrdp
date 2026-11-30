# Developing EasyRDP

Building needs Rust 1.92 or newer plus the GTK 4, libadwaita and libsecret
development packages (see [Build from source](README.md#build-from-source)).

```sh
cargo run              # run from the source tree
cargo test             # .rdp parsing, argument building, exit-code mapping
make icon SRC=img.png  # regenerate the icon set from a square image
```

| File                | What it does                                         |
| ------------------- | ---------------------------------------------------- |
| `src/profile.rs`    | Connection model, `.rdp` reading/writing, storage    |
| `src/freerdp.rs`    | Picking a client, building arguments, exit codes     |
| `src/credentials.rs`| Keyring access                                       |
| `src/window.rs`     | Main window, connecting, error handling              |
| `src/editor.rs`     | The connection editor                                |
| `src/prompt.rs`     | The sign-in prompt                                   |

## Releasing to the PPA

```sh
DEBEMAIL=frontdesk.frays208@passmail.com packaging/build-source.sh   # signs; asks for the key passphrase
dput ppa:siberian502/easyrdp target/ppa/easyrdp_<version>-1~<series>1_source.changes
```

Before each release:

1. Bump `version` in `Cargo.toml`, add a `<release>` entry to
   `data/io.github.jed_smallwood.EasyRDP.metainfo.xml`, and commit. The
   script refuses to run with uncommitted changes.
2. Run the script. It vendors the Rust crates (Launchpad builds offline),
   checks that the vendored tree builds, and writes signed source packages for
   each supported Ubuntu release to `target/ppa/`.
3. Upload each `_source.changes` file with the `dput` lines it prints.
   Launchpad builds and publishes them within about half an hour.

Uploads must be signed with the maintainer's GPG key, which Launchpad checks;
nobody else can publish to the PPA.
