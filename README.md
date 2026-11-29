# Frontdesk

A simple GTK4/libadwaita front end for FreeRDP, in the spirit of Windows' Remote Desktop
Connection. It manages connections and credentials; the session itself runs in
FreeRDP's own client (`sdl-freerdp3`, falling back to `xfreerdp`).

## Build and install

    sudo apt install freerdp3-sdl pkg-config build-essential libgtk-4-dev libadwaita-1-dev libsecret-1-dev
    make install        # installs to ~/.local; run `frontdesk` or find "Frontdesk" in the app grid

## How it works

- Connections are standard `.rdp` files in `~/.local/share/frontdesk/connections/`,
  so they also open in Windows Remote Desktop. Unknown keys are preserved.
- Passwords are stored in the desktop keyring (Secret Service), keyed by host + user + domain.
- FreeRDP is started as `sdl-freerdp3 /args-from:stdin` and all options, including the
  password, are written to its stdin, so nothing sensitive appears in `ps`.
- FreeRDP's exit codes are mapped to readable errors; a rejected password offers a retry.
- Each session's output is saved to `~/.cache/frontdesk/<connection>.log`.
- Closing the window leaves sessions running; the app exits when the last one ends.

Code: `profile.rs` (.rdp format and storage), `freerdp.rs` (arguments, launching,
exit codes), `credentials.rs` (keyring), `window.rs`, `editor.rs`, `prompt.rs` (UI).

## Icon

`make icon SRC=path/to/image.png` regenerates `data/icons/` from a square image
(transparent, or opaque with a solid background around a rounded tile), then
`make install` installs it.
