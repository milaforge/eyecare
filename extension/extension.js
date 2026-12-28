import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as Util from 'resource:///org/gnome/shell/misc/util.js';

const iface = `<node>
  <interface name="io.github.milaforge.EyeCare">
    <method name="ShowBreak"><arg type="u" direction="in"/></method>
  </interface>
</node>`;

export default class EyeCare extends Extension {
    enable() {
        const binary = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'bin', 'eyecare']);
        this._button = new PanelMenu.Button(0, 'EyeCare');
        this._button.add_child(new St.Icon({
            icon_name: 'view-reveal-symbolic', style_class: 'system-status-icon',
        }));
        this._button.menu.addAction('Take a break now', () => Util.spawn([binary, '--test-overlay']));
        this._button.menu.addAction('EyeCare Settings…', () => Util.spawn([binary]));
        Main.panel.addToStatusArea(this.uuid, this._button);

        this._shades = [];
        this._bus = Gio.DBusExportedObject.wrapJSObject(iface, this);
        this._bus.export(Gio.DBus.session, '/io/github/milaforge/EyeCare');
        this._monitorId = Main.layoutManager.connect('monitors-changed', () => this._stop());
    }

    ShowBreak(seconds) {
        if (seconds < 5 || seconds > 60 || !Main.layoutManager.monitors.length)
            throw new Error('Cannot show this break');
        if (this._timer)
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
        Main.layoutManager.disconnect(this._monitorId);
        this._stop();
        this._button.destroy();
        this._button = this._bus = null;
    }
}
