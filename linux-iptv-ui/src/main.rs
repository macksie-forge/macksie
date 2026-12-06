//! Macksie IPTV — native Linux desktop application.
//!
//! Video renders into GTK's own GL surface through mpv's render API, so the
//! app runs natively on both Wayland and X11 with no separate video window.

use gtk4::prelude::*;
use libadwaita as adw;

mod data;
mod player;
mod record;
mod ui;

fn main() {
    // libmpv refuses to initialize unless the numeric locale is C.
    // Set before any toolkit init, which is what publishes it via setlocale.
    std::env::set_var("LC_NUMERIC", "C");
    adw::init().expect("libadwaita init");
    let app = gtk4::Application::builder()
        .application_id("com.macksie.iptv")
        .build();
    app.connect_startup(|_| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(ui::CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    app.connect_activate(|app| {
        ui::build(app, 1280, 800);
    });
    std::process::exit(app.run().into());
}
