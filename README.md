<p align="center">
  <img src="data/icons/hicolor/128x128/apps/io.github.jed_smallwood.Frontdesk.png" width="128" alt="Frontdesk icon">
</p>

<h1 align="center">Frontdesk</h1>

<p align="center">
  A simple remote desktop client for Linux, built on FreeRDP.<br>
  Think Windows' <i>Remote Desktop Connection</i>, but native to GNOME.
</p>

<p align="center">
  <img src="docs/screenshots/main-window.png" width="600" alt="Frontdesk main window with Quick Connect and saved connections">
</p>

## Why

[FreeRDP](https://www.freerdp.com/) is an excellent RDP implementation, but on
its own it's a command-line tool with dozens of flags. Existing front ends tend
to bury the useful settings in cluttered forms. Frontdesk keeps it simple:
type a computer name and connect, or save connections and open them with one
click. FreeRDP does the actual remote desktop work, so you get its full
protocol support (multi-monitor, RemoteFX/GFX, gateways, device redirection).

## Features

- **Quick Connect.** Type a name or address and press Enter.
- **Saved connections.** Connect, edit, duplicate, export or delete them from
  the list.
- **A tidy editor.** Four tabs (General, Display, Devices, Advanced) with
  plain-language settings.
- **Windows-compatible files.** Connections are standard `.rdp` files, so they
  also open in Windows Remote Desktop, and you can import existing `.rdp` files.
- **Passwords in your keyring.** They're stored with GNOME Keyring / Secret
  Service, never in files. Leave the password empty to be asked each time.
- **Nothing sensitive on the command line.** Every option, including the
  password, is passed to FreeRDP on stdin, so it never shows up in `ps`.
- **Connection bar.** An mstsc-style bar at the top of full-screen sessions to
  minimize, leave full screen or disconnect.
- **Errors you can act on.** FreeRDP's exit codes become messages like
  "Computer Not Found" or "Sign-in Failed", with a retry for wrong passwords
  and the FreeRDP log one click away.
- **Sessions outlive the window.** Close Frontdesk while connected and the
  session keeps running; the app exits when the last session ends.

<p align="center">
  <img src="docs/screenshots/editor-general.png" width="380" alt="Connection editor, General tab">
  <img src="docs/screenshots/editor-display.png" width="380" alt="Connection editor, Display tab">
</p>

<p align="center">
  <img src="docs/screenshots/friendly-errors.png" width="380" alt="A friendly error message for an unknown computer name">
</p>

## Install

On Ubuntu 26.04 LTS or 26.10, install from the PPA:

```sh
sudo add-apt-repository ppa:siberian502/frontdesk
sudo apt install frontdesk
```

### Build from source

Frontdesk is written in Rust with GTK 4 and libadwaita. On Ubuntu:

```sh
sudo apt install freerdp3-x11 freerdp3-sdl pkg-config build-essential \
    libgtk-4-dev libadwaita-1-dev libsecret-1-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # if you don't have Rust

git clone git@github.com:jed-smallwood/frontdesk.git
cd frontdesk
make install
```

This installs to `~/.local`. Launch **Frontdesk** from the app grid or run
`frontdesk`. To remove it, run `make uninstall`.

## Using it

1. Type a computer name in **Quick Connect** and press Enter, or click **+** to
   save a connection.
2. Click a saved connection to connect. If no password is stored, Frontdesk
   asks for one and can remember it.
3. Use the **⋯** menu on a connection to edit, duplicate, export or delete it.

Shortcuts in the main window: **Ctrl+N** new connection, **Ctrl+O** import
`.rdp` files, **Ctrl+L** jump to Quick Connect.

### Leaving full screen

| Client | Leave full screen  | Minimize        | Disconnect      |
| ------ | ------------------ | --------------- | --------------- |
| X11    | Ctrl+Alt+Enter     | Ctrl+Alt+M      | Ctrl+Alt+D      |
| SDL    | Right Shift+Enter  | Right Shift+M   | Right Shift+D   |

With the X11 client, the connection bar at the top of the screen does the same.

## FreeRDP clients: SDL vs X11

Frontdesk can run either of FreeRDP's Linux clients, chosen per connection
under **Advanced → Client**:

- **SDL** (`sdl-freerdp3`): native Wayland, GPU rendering, and graphical
  certificate prompts. It has no connection bar yet.
- **X11** (`xfreerdp`): runs through XWayland. It's mature, has the
  connection bar, and uses Ctrl+Alt shortcuts.

**Automatic** picks X11 for full-screen connections that use the connection
bar and SDL otherwise, falling back to whichever is installed.

One known issue: with GNOME Remote Desktop's remote login (GDM), the SDL client
sends its multi-monitor layout too early after you sign in, and the server
ends the session. Frontdesk works around this by turning off "Match Window
Size" for SDL multi-monitor sessions.

## Where things live

| What                 | Where                                          |
| -------------------- | ---------------------------------------------- |
| Saved connections    | `~/.local/share/frontdesk/connections/*.rdp`   |
| Passwords            | Your login keyring (Secret Service)            |
| Last session's log   | `~/.cache/frontdesk/<connection>.log`          |

If a session drops unexpectedly, the log usually says why.

## Development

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

### Releasing to the PPA

```sh
DEBEMAIL=frontdesk.frays208@passmail.com packaging/build-source.sh   # signs; asks for the key passphrase
dput ppa:siberian502/frontdesk target/ppa/frontdesk_<version>-1~<series>1_source.changes
```

Bump `version` in `Cargo.toml` (and the release in the metainfo file) before
each new release.
