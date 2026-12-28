import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import * as Util from 'resource:///org/gnome/shell/misc/util.js';

const iface = `<node>
  <interface name="io.github.milaforge.EyeCare">
    <method name="ShowBreak"><arg type="u" direction="in"/></method>
    <method name="ScheduleBreak">
      <arg type="u" direction="in" name="seconds"/>
      <arg type="u" direction="in" name="minutes"/>
      <arg type="u" direction="in" name="pid"/>
      <arg type="t" direction="out" name="remaining"/>
    </method>
  </interface>
</node>`;

const IDLE_MS = 60 * 1000;
const SECOND_US = 1_000_000;

export default class EyeCare extends Extension {
    enable() {
        const binary = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'bin', 'eyecare']);
        this._button = new PanelMenu.Button(0, 'EyeCare');
        this._button.add_child(new St.Icon({
            icon_name: 'view-reveal-symbolic', style_class: 'system-status-icon',
        }));
        this._addCountdown();
        this._button.menu.addAction('Take a break now', () => Util.spawn([binary, '--test-overlay']));
        this._button.menu.addAction('EyeCare Settings…', () => Util.spawn([binary]));
        Main.panel.addToStatusArea(this.uuid, this._button);

        this._shades = [];
        this._schedulerPid = 0;
        this._due = 0;
        this._activeSince = null;
        this._activeTime = 0;
        this._idle = global.backend.get_core_idle_monitor();
        this._idleWatch = this._idle.add_idle_watch(IDLE_MS, () => this._becameIdle());
        this._activeWatch = 0;
        this._lockSignal = Main.screenShield.connect('locked-changed', () => this._syncLock());
        if (this._idle.get_idletime() >= IDLE_MS)
            this._becameIdle();
        this._syncLock();

        this._bus = Gio.DBusExportedObject.wrapJSObject(iface, this);
        this._bus.export(Gio.DBus.session, '/io/github/milaforge/EyeCare');
        this._monitorId = Main.layoutManager.connect('monitors-changed', () => this._stop());
    }

    _addCountdown() {
        const header = new PopupMenu.PopupMenuSection();
        const content = new St.BoxLayout({
            orientation: Clutter.Orientation.VERTICAL,
            style: 'min-width: 13em; spacing: 4px; padding: 8px 12px;',
        });
        content.add_child(new St.Label({text: 'Next eye break', style: 'font-weight: 600;'}));
        this._countdown = new St.Label({
            style: 'font-family: monospace; font-size: 2.2em; font-weight: 500;',
        });
        content.add_child(this._countdown);
        this._status = new St.Label({opacity: 190});
        content.add_child(this._status);
        header.actor.add_child(content);
        this._button.menu.addMenuItem(header);
        this._button.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this._button.menu.connect('open-state-changed', (_menu, open) => {
            this._stopMenuTimer();
            if (open) {
                this._updateCountdown();
                this._menuTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1000, () => {
                    this._updateCountdown();
                    return GLib.SOURCE_CONTINUE;
                });
            }
        });
    }

    _stopMenuTimer() {
        if (this._menuTimer) {
            GLib.Source.remove(this._menuTimer);
            this._menuTimer = 0;
        }
    }

    _updateCountdown() {
        // The CLI uses short-lived D-Bus calls. Check its Linux process
        // while the menu is open so a stopped service doesn't show stale time.
        if (!this._schedulerPid ||
            !GLib.file_test(`/proc/${this._schedulerPid}`, GLib.FileTest.IS_DIR)) {
            this._countdown.text = '—:—';
            this._status.text = 'Timer not running';
            return;
        }

        const seconds = Math.ceil(Math.max(0, this._due - this._elapsed()) / SECOND_US);
        const digits = n => String(n).padStart(2, '0');
        this._countdown.text = `${digits(Math.floor(seconds / 60))}:${digits(seconds % 60)}`;
        this._status.text = this._activeSince !== null ? 'Time remaining' : 'Paused · No recent activity';
    }

    _becameIdle() {
        if (this._activeWatch)
            return;
        // Mutter removes the user-active watch after its first callback.
        this._activeWatch = this._idle.add_user_active_watch(() => {
            this._activeWatch = 0;
            this._syncClock();
        });
        this._syncClock();
    }

    _syncLock() {
        this._button.visible = !Main.screenShield.locked;
        this._syncClock();
    }

    _syncClock() {
        const now = GLib.get_monotonic_time();
        const idleMs = this._idle.get_idletime();
        if (Main.screenShield.locked || this._activeWatch || idleMs >= IDLE_MS) {
            if (this._activeSince !== null) {
                // Account up to the idle threshold even if Mutter's callback
                // arrived a little late.
                const overIdle = Math.max(0, idleMs - IDLE_MS) * 1000;
                this._activeTime += Math.max(0, now - overIdle - this._activeSince);
                this._activeSince = null;
            }
            this._stop();
        } else {
            this._activeSince ??= now;
        }
    }

    _elapsed() {
        this._syncClock();
        return this._activeTime + (this._activeSince === null
            ? 0
            : GLib.get_monotonic_time() - this._activeSince);
    }

    ScheduleBreak(seconds, minutes, pid) {
        if (seconds < 5 || seconds > 60 || minutes < 1 || minutes > 120 || !pid)
            throw new Error('Invalid break schedule');
        const interval = minutes * 60 * SECOND_US;
        const elapsed = this._elapsed();
        // Keep one deadline for both delivery and the panel readout.
        if (pid !== this._schedulerPid) {
            this._schedulerPid = pid;
            this._due = elapsed + interval;
        } else if (elapsed >= this._due && this._activeSince !== null &&
                   Main.layoutManager.monitors.length > 0) {
            this._button.menu.close();
            this.ShowBreak(seconds);
            this._due = elapsed + interval;
        }
        return Math.max(0, this._due - elapsed);
    }

    ShowBreak(seconds) {
        if (seconds < 5 || seconds > 60 || !Main.layoutManager.monitors.length)
            throw new Error('Cannot show this break');
        if (this._timer || Main.screenShield.locked)
            return;

        const deadline = GLib.get_monotonic_time() + seconds * 1e6;
        const update = () => {
            const left = Math.ceil((deadline - GLib.get_monotonic_time()) / 1e6);
            if (left <= 0) {
                this._stop();
                return GLib.SOURCE_REMOVE;
            }
            for (const shade of this._shades)
                shade.child.text = `Rest your eyes  ·  ${left}s\nLook into the distance\n\nClick to skip`;
            return GLib.SOURCE_CONTINUE;
        };

        try {
            for (const {x, y, width, height} of Main.layoutManager.monitors) {
                const shade = new St.Button({
                    x, y, width, height,
                    style: 'background-color: rgba(5, 12, 14, 0.94);',
                    child: new St.Label({
                        style: 'color: #e2eee8; font-size: 20pt; text-align: center;',
                    }),
                });
                shade.connect('clicked', () => this._stop());
                this._shades.push(shade);
                Main.layoutManager.addTopChrome(shade, {trackFullscreen: false});
            }
            update();
            this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1000, update);
        } catch (error) {
            this._stop();
            throw error;
        }
    }

    _stop() {
        if (this._timer) {
            GLib.Source.remove(this._timer);
            this._timer = 0;
        }
        for (const shade of this._shades)
            shade.destroy();
        this._shades = [];
    }

    disable() {
        this._bus.unexport();
        this._stopMenuTimer();
        Main.screenShield.disconnect(this._lockSignal);
        this._idle.remove_watch(this._idleWatch);
        if (this._activeWatch)
            this._idle.remove_watch(this._activeWatch);
        this._idle = null;
        Main.layoutManager.disconnect(this._monitorId);
        this._stop();
        this._button.destroy();
        this._button = this._bus = null;
    }
}
