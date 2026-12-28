// Standalone visual preview, not a way to force an app above other windows.
imports.gi.versions.Gtk = '4.0';
imports.gi.versions.Gdk = '4.0';
const {Gdk, GLib, Gtk} = imports.gi;
Gtk.init();
const loop = new GLib.MainLoop(null, false);
const display = Gdk.Display.get_default();
const monitors = display.get_monitors();
if (!monitors.get_n_items())
    throw new Error('No displays available');
const css = new Gtk.CssProvider();
css.load_from_string('window {background: rgba(5,12,14,0.94); color: #e2eee8; font-size: 20pt;}');
Gtk.StyleContext.add_provider_for_display(display, css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION);

const labels = [];
for (let i = 0; i < monitors.get_n_items(); i++) {
    const label = new Gtk.Label({justify: Gtk.Justification.CENTER});
    labels.push(label);
    const window = new Gtk.Window({title: 'EyeCare', decorated: false, child: label});
    const click = new Gtk.GestureClick();
    click.connect('released', () => loop.quit());
    window.add_controller(click);
    const keys = new Gtk.EventControllerKey();
    keys.connect('key-pressed', (_, key) => {
        if (key === Gdk.KEY_Escape)
            loop.quit();
        return false;
    });
    window.add_controller(keys);
    window.connect('close-request', () => {
        loop.quit();
        return false;
    });
    window.fullscreen_on_monitor(monitors.get_item(i));
    window.present();
}
const deadline = GLib.get_monotonic_time() + Number(ARGV[0]) * 1e6;
function update() {
    const left = Math.ceil((deadline - GLib.get_monotonic_time()) / 1e6);
    if (left <= 0) {
        loop.quit();
        return GLib.SOURCE_REMOVE;
    }
    for (const label of labels)
        label.label = `Rest your eyes  ·  ${left}s\nLook into the distance\n\nClick to skip`;
    return GLib.SOURCE_CONTINUE;
}
update();
GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1000, update);
loop.run();
