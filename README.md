# EyeCare

A Rust break timer for Fedora Workstation. By default, every 20 minutes the
GNOME Shell extension dims all displays for 20 seconds. Click to skip. This
is a visual overlay, not a screen lock: keyboard input can still go to the
focused application. Hardware brightness is never changed.

## Try without installing

```sh
cargo run                   # open settings; Save writes your preferences
cargo run -- --test-overlay # preview one break
cargo run -- --test         # send a test banner
```

Without the extension, the preview uses fullscreen GTK windows (click or
press Escape to dismiss). Wayland may keep those windows behind another app.
The installed extension draws above app windows directly in GNOME Shell.
`cargo run -- --run` starts the timer in the terminal; use Ctrl+C to stop.
Scheduled breaks fall back to banners when the extension isn't running.

## Install or upgrade

From a terminal in your GNOME session, with Rust 1.85+ and Cargo installed:

```sh
sudo dnf install gjs libadwaita zenity libnotify   # if missing
./install.sh                       # run as your normal user
```

The installer builds locally, installs the binary and launcher for your user,
and enables and starts `eyecare.service`. **Log out and back in** to load
the new Shell code. Run the same script after updating the source.
The extension targets GNOME Shell 50. If the eye icon is missing, check
the Extensions app; the installer respects explicit disablement.

Open the top-bar eye menu to see the live countdown, take a break now, or open
**EyeCare Settings**.
You can also search **EyeCare** in Activities. Choose an interval (1–120
minutes) and break length (5–60 seconds). Save restarts the installed timer;
Cancel and manual previews leave its schedule alone. Settings live in
`$XDG_CONFIG_HOME/eyecare/interval` (normally `~/.config/eyecare/interval`).

## Timing and troubleshooting

- With the extension running, only active, unlocked time counts toward the
  interval. After 1 minute without input, or as soon as the session locks,
  the countdown pauses. It resumes with the remaining time when you return
  to the unlocked desktop. EyeCare reads GNOME's idle timer, not your inputs.
- Fullscreen playback does not separately pause EyeCare: GNOME knows when
  a window is fullscreen, but not whether it is playing video.
- Without the extension, fallback banners use elapsed awake time (including
  idle and locked time). The monotonic clock ignores wall-clock adjustments.
- GNOME controls fallback banner visibility. Do Not Disturb, lock screen
  settings or disabled notifications can hide reminders. They aren't replayed.
- The timer continues after delivery failures. systemd restarts it if it crashes.

```sh
systemctl --user status eyecare.service
journalctl --user -u eyecare.service -b
systemctl --user disable --now eyecare.service  # stop and disable login startup
systemctl --user enable --now eyecare.service   # turn it back on
```

To uninstall, disable the service as above, then remove the installed files:

```sh
gnome-extensions disable eyecare@milaforge.github.com
ext="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/eyecare@milaforge.github.com"
rm -f "$ext/extension.js" "$ext/metadata.json"
rmdir "$ext"
rm ~/.local/bin/eyecare "${XDG_DATA_HOME:-$HOME/.local/share}/applications/eyecare.desktop"
rm "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/eyecare.service"
systemctl --user daemon-reload
```
