#!/bin/sh
set -eu
cd "$(dirname "$0")"

for cmd in gjs gdbus zenity notify-send timeout systemctl cargo; do
    command -v "$cmd" >/dev/null || { echo "Missing command: $cmd" >&2; exit 1; }
done

bin="$HOME/.local/bin/eyecare"
units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
uuid=eyecare@milaforge.github.com
extension="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/$uuid"
case "$HOME" in
    *[!a-zA-Z0-9_./-]*) echo "Unsupported desktop launcher path: $HOME" >&2; exit 1 ;;
esac

cargo build --locked --release --target-dir target
install -Dm755 target/release/eyecare "$bin"
install -Dm644 eyecare.service "$units/eyecare.service"
mkdir -p "$apps"
cat > "$apps/eyecare.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=EyeCare
Comment=Set the time between eye breaks
Exec=$bin
Icon=view-reveal-symbolic
Categories=Utility;
Terminal=false
EOF

install -Dm644 -t "$extension" extension/metadata.json extension/extension.js
# Shell discovers new extensions at login. Preserve other extensions and any
# explicit user disablement when upgrading.
gjs -c '
    const {Gio} = imports.gi;
    const shell = new Gio.Settings({schema_id: "org.gnome.shell"});
    const enabled = shell.get_strv("enabled-extensions");
    const [uuid] = ARGV;
    if (!enabled.includes(uuid) && !shell.get_strv("disabled-extensions").includes(uuid)) {
        if (!shell.set_strv("enabled-extensions", [...enabled, uuid]))
            throw new Error("Cannot enable EyeCare in GNOME Shell");
        Gio.Settings.sync();
    }
' "$uuid"

systemctl --user daemon-reload
systemctl --user enable eyecare.service
systemctl --user restart eyecare.service
echo "EyeCare is running. Open EyeCare in Activities to set the interval."
echo "Log out and back in to load the GNOME Shell indicator and overlay."
