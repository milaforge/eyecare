// Embedded by Rust. Only Save writes a result to stdout.
imports.gi.versions.Gtk = '4.0';
const {Adw, Gtk, GLib} = imports.gi;
Adw.init();
const loop = new GLib.MainLoop(null, false);
const window = new Adw.Window({title: 'EyeCare', default_width: 420, resizable: false});
const view = new Adw.ToolbarView();
const bar = new Adw.HeaderBar({show_start_title_buttons: false, show_end_title_buttons: false});
const save = new Gtk.Button({label: 'Save', css_classes: ['suggested-action']});
const cancel = new Gtk.Button({label: 'Cancel'});
bar.pack_start(cancel);
bar.pack_end(save);
view.add_top_bar(bar);

const group = new Adw.PreferencesGroup({
    title: 'Eye breaks',
    description: 'Saving starts a new interval when EyeCare is installed.',
    margin_start: 24, margin_end: 24, margin_top: 16, margin_bottom: 24,
});
function spin(title, min, max, initial) {
    const row = Adw.SpinRow.new_with_range(min, max, 1);
    row.title = title;
    row.value = Number(initial);
    group.add(row);
    return row;
}
const interval = spin('Interval (minutes)', 1, 120, ARGV[0]);
const duration = spin('Break (seconds)', 5, 60, ARGV[1]);
view.content = group;
window.content = view;
window.connect('close-request', () => {
    loop.quit();
    return false;
});
cancel.connect('clicked', () => window.close());
save.connect('clicked', () => {
    print(`${Math.round(interval.value)} ${Math.round(duration.value)}`);
    window.close();
});
window.present();
loop.run();
