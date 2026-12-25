# yohaku

A desktop shell for Wayland compositors, written in Rust on [Amane](https://github.com/MystiaFin/amane) (wlr-layer-shell). It runs under [umbriel](https://github.com/noctalia-dev/umbriel) or [niri](https://github.com/YaLTeR/niri).

![yohaku](./assets/yohaku.jpg)

## Older versions

The earlier versions of this shell live on their own branches. They are no longer maintained.

<table>
  <tr>
    <td width="50%">
      <a href="https://github.com/hashankur/desktop-shell/tree/ags/main"><img src="./assets/ags.jpg" alt="AGS version"></a>
    </td>
    <td width="50%">
      <a href="https://github.com/hashankur/desktop-shell/tree/quickshell/main"><img src="./assets/quickshell.jpg" alt="Quickshell version"></a>
    </td>
  </tr>
  <tr>
    <td>
      <b><a href="https://github.com/hashankur/desktop-shell/tree/ags/main">AGS</a></b>, niri
    </td>
    <td>
      <b><a href="https://github.com/hashankur/desktop-shell/tree/quickshell/main">Quickshell</a></b>, niri
    </td>
  </tr>
</table>

Each branch has its own README with install steps.

## Features

- **Bar**: one per screen, with workspaces, the focused window, clock, next calendar event, notification count, Spotify, network, battery, screen-share indicator, and CPU/RAM/GPU/temperature rings
- **Launcher**: fuzzy search over desktop entries, pinned and recent apps, and `>` for commands (power actions, `> task <title> [date]` to add a Google Task)
- **Clipboard history**: `cliphist` picker with a preview of the selected clip; clips that look like passwords are hidden until you reveal them
- **Dashboard**: month calendar with an agenda and Google Tasks (click a day to list it, an event to open it in Google Calendar), Spotify with cover art, and notifications by day and app, with repeats merged and an undo for every clear
- **App usage**: how long each app had the focus, by day over the last four weeks (`>usage` in the launcher); only app names and times, kept on your machine
- **Settings**: quick toggles, network, Bluetooth and appearance
- **Wallpaper and colours**: a wallpaper picker that derives the colour scheme with [matugen](https://github.com/InioX/matugen)
- **Notifications**: it is the notification server, with toasts, a history that survives restarts (kept for 3 days) and do-not-disturb
- **OSD** for volume and brightness, and a **low battery** warning
- **Lock screen**: the shell's own, using the compositor's session lock and PAM
- **Screenshots**: region or whole screen, saved to `~/Pictures/Screenshots` and copied to the clipboard
- **Power menu**: lock, logout, suspend, restart, shutdown

## Requirements

| Dependency | Purpose |
|---|---|
| [Amane](https://github.com/MystiaFin/amane) | Shell framework and the `amane` CLI |
| [umbriel](https://github.com/noctalia-dev/umbriel) or [niri](https://github.com/YaLTeR/niri) | Compositor (workspaces, focused window, logout) |
| `jq`, `curl` | Compositor stream, calendar, tasks, cover art |
| [cliphist](https://github.com/sentriz/cliphist), [wl-clipboard](https://github.com/bugaevc/wl-clipboard) | Clipboard history and copying |
| [grim](https://sr.ht/~emersion/grim/), [ImageMagick](https://imagemagick.org/) | Screenshots, wallpaper thumbnails |
| `playerctl` | Spotify cover art |
| `wpctl` (WirePlumber), `brightnessctl` | Volume and brightness OSD |
| `powerprofilesctl` | Power profile in settings |
| [matugen](https://github.com/InioX/matugen) | Colour schemes from a wallpaper (optional) |
| `xdg-open` | Google sign-in only |

## Installation

The shell reads its own config from `~/.config/amane/yohaku`, so clone it there:

```sh
git clone https://github.com/hashankur/desktop-shell.git ~/.config/amane/yohaku
amane target ~/.config/amane/yohaku
amane compile
amane run
```

Start `amane run` from your compositor's autostart. While hacking on it, `amane dev` rebuilds and restarts the shell on every save.

It starts its own notification server, unless another daemon already owns the name. Stop `mako`, `dunst` or similar first.

## Usage

Every surface is driven over IPC, so bind these to keys in your compositor:

```sh
amane ipc call launcher toggle            # also: show, hide
amane ipc call clipboard toggle
amane ipc call power toggle
amane ipc call dashboard toggle
amane ipc call settings toggle            # or: settings show quick|network|bluetooth|appearance
amane ipc call usage toggle
amane ipc call screenshot region          # or: screen, cancel
amane ipc call lock
amane ipc call wallpaper set <path>
```

Only one surface is open at a time, and `Esc` closes it.

### Pinned apps

List app names in `~/.config/amane/yohaku/pinned`, one per line. Lines starting with `#` are notes. Without the file, nothing is pinned.

### Wallpapers

Put images in `~/Pictures/Wallpapers` and pick one on the Appearance page of settings. With `matugen` installed the colour scheme follows the wallpaper.

### Calendar and tasks

Events and tasks come from the Google Calendar and Tasks APIs. Create a Desktop OAuth client in a Google Cloud project with both APIs enabled, download its JSON, then sign in once:

```sh
amane ipc call calendar login ~/Downloads/client.json
```

Without it, the calendar shows no events and the shell works as before. `amane ipc call calendar refresh` and `amane ipc call tasks refresh` fetch on demand.

### App usage

Time counts for the focused app under umbriel, and stops while the session is locked or suspended. The shell can't tell on its own when you walk away, so let an idle daemon say so. With `swayidle`:

```
timeout 300 'amane ipc call usage away' resume 'amane ipc call usage back'
```

### State

What the shell writes back (notifications, recent apps, app usage, Google credentials, the current wallpaper and scheme) lives in `~/.local/state/yohaku`. Deleting it resets the shell, and signs you out of Google.

## License

[MIT](./LICENSE)
