#!/bin/sh
set -eu
cd "$(dirname "$0")"

for cmd in zenity notify-send timeout systemctl cargo; do
    command -v "$cmd" >/dev/null || { echo "Missing command: $cmd" >&2; exit 1; }
done

bin="$HOME/.local/bin/eyecare"
units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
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
Icon=alarm-symbolic
Categories=Utility;
Terminal=false
EOF

systemctl --user daemon-reload
systemctl --user enable eyecare.service
systemctl --user restart eyecare.service
echo "EyeCare is running. Open EyeCare in Activities to set the interval."
