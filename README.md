# EyeCare

A Rust break timer for Fedora Workstation. Every 20 minutes by default, a
GNOME banner suggests looking into the distance for 20 seconds. EyeCare
doesn't change the brightness, grab focus, or require a Shell extension.

## Install

From a terminal in your GNOME session, with Rust 1.85+ and Cargo installed:

```sh
sudo dnf install zenity libnotify   # if missing
./install.sh                       # run as your normal user
~/.local/bin/eyecare --test         # send one banner without resetting the timer
```

The installer builds locally, installs the binary and launcher for your user,
and enables and starts `eyecare.service`. Run it again to upgrade.

Search **EyeCare** in Activities. Choose **1–120 minutes** and press **Save**
to start a fresh interval. Cancel leaves the timer alone. Settings live in
`$XDG_CONFIG_HOME/eyecare/interval` (normally `~/.config/eyecare/interval`).

## Timing and troubleshooting

- The first reminder comes one full interval after graphical login or restart.
  Linux's monotonic clock ignores wall-clock adjustments and pauses during
  suspend. Time spent idle or locked while awake still counts.
- GNOME controls banner visibility and duration. Do Not Disturb, lock screen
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
rm ~/.local/bin/eyecare "${XDG_DATA_HOME:-$HOME/.local/share}/applications/eyecare.desktop"
rm "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/eyecare.service"
systemctl --user daemon-reload
```
