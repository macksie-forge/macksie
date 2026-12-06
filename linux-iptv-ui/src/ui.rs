//! Three-column Macksie IPTV interface: left navigation, middle
//! playlist/category browser, main preview player with guide details.
//!
//! Every control does real work against the local SQLite cache, the Secret
//! Service, or the user's own provider. Sections without an implementation
//! yet say so in plain text instead of showing dead buttons.

use gtk4 as gtk;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc;

use crate::data::{self, JobResult};
use crate::player::{Player, PlayerMsg};
use macksie_iptv::store::{ChannelRow, EpisodeRow, PlaylistRow};

/// Guide timeline geometry: 6 hours at 2 px per minute.
pub const GUIDE_HOURS: i64 = 6;
pub const GUIDE_PPM: f64 = 2.0;
pub const GUIDE_WIDTH: i32 = 720;

pub const CSS: &str = "
window { background-color: #070912; color: #ece5d3; }
headerbar { background-color: #0b0e1c; color: #ece5d3; }
paned > separator { background-color: #232033; }
frame { border: 1px solid #2a2417; border-radius: 6px; }
list { background-color: #070912; color: #ece5d3; }
list row { padding: 5px 10px; font-size: 13px; }
list row:selected { background-color: #2e2514; color: #f5e9c8; }
list row:selected label { color: #f5e9c8; }
expander { color: #ece5d3; font-size: 13px; }
expander title { color: #c8b586; }
entry, spinbutton { background-color: #101322; color: #ece5d3; border-color: #232033; }
entry:focus { border-color: #9a8256; }
button { background-color: #161a2c; color: #e8e2d0; border-color: #232033; }
button:hover { background-color: #1f2440; }
button:active { background-color: #2e2514; }
togglebutton:checked { color: #e8c876; }
.channel-title { font-size: 17px; font-weight: bold; color: #f5efdc; }
.guide-now { font-size: 14px; font-weight: bold; color: #e8c876; }
.guide-next { font-size: 13px; color: #9fb6d8; }
.guide-live { border-color: #e8c876; color: #f5e9c8; }
.row-guide { font-size: 11px; color: #c8a95e; }
.guide-desc { font-size: 12px; color: #a49eb8; }
.diag-line { font-size: 11px; color: #6e6a80; font-family: monospace; }
.status-line { font-size: 12px; color: #9fb6d8; }
.logo-label { font-size: 20px; font-weight: bold; color: #e8c876; letter-spacing: 4px; }
.app-title { font-size: 14px; font-weight: bold; color: #e8c876; letter-spacing: 3px; }
.section-label { font-size: 11px; color: #8f8aa3; text-transform: uppercase; letter-spacing: 2px; }
.empty-label { font-size: 13px; color: #8f8aa3; }
spinbutton { background-color: #101322; }
";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Tv,
    Movies,
    Series,
    Guide,
    Favorites,
    History,
    Recordings,
    Settings,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::Tv => "TV",
            Section::Movies => "Movies",
            Section::Series => "TV Shows",
            Section::Guide => "Guide",
            Section::Favorites => "Favorites",
            Section::History => "History",
            Section::Recordings => "Recordings",
            Section::Settings => "Settings",
        }
    }

    fn kind_filter(self) -> Option<&'static str> {
        match self {
            Section::Tv => Some("live"),
            Section::Movies => Some("movie"),
            Section::Series => Some("series"),
            _ => None,
        }
    }

    fn all() -> [Section; 8] {
        use Section::*;
        [
            Tv, Movies, Series, Guide, Favorites, History, Recordings, Settings,
        ]
    }
}

pub struct State {
    pub playlists: Vec<PlaylistRow>,
    pub playlist_id: Option<i64>,
    pub categories: Vec<(String, i64)>,
    pub section: Section,
    pub search: String,
    pub current: Option<ChannelRow>,
    pub previous: Option<ChannelRow>,
    pub by_id: HashMap<i64, ChannelRow>,
    pub display_order: Vec<i64>,
    pub player: Option<Rc<Player>>,
    pub retry_count: u32,
    pub last_url: String,
    pub episodes: Vec<EpisodeRow>,
    pub suppress_fav: bool,
    pub guide_from: i64,
    pub guide_info: String,
    pub search_generation: u64,
    pub retry_at: i64,
    pub retry_url: String,
    pub recording: Option<crate::record::Recording>,
}

impl State {
    fn new() -> Self {
        Self {
            playlists: Vec::new(),
            playlist_id: None,
            categories: Vec::new(),
            section: Section::Tv,
            search: String::new(),
            current: None,
            previous: None,
            by_id: HashMap::new(),
            display_order: Vec::new(),
            player: None,
            retry_count: 0,
            last_url: String::new(),
            episodes: Vec::new(),
            suppress_fav: false,
            guide_from: 0,
            guide_info: String::new(),
            search_generation: 0,
            retry_at: 0,
            retry_url: String::new(),
            recording: None,
        }
    }

    fn playlist(&self) -> Option<&PlaylistRow> {
        let id = self.playlist_id?;
        self.playlists.iter().find(|p| p.id == id)
    }
}

/// Handles to widgets that callbacks update.
pub struct Widgets {
    pub window: adw::ApplicationWindow,
    pub toast: adw::ToastOverlay,
    pub left_sidebar: gtk::Box,
    pub playlist_drop: gtk::DropDown,
    pub middle_box: gtk::Box,
    pub search: gtk::SearchEntry,
    pub preview: gtk::GLArea,
    pub preview_idle: gtk::Box,
    pub spinner: gtk::Spinner,
    pub title_label: gtk::Label,
    pub meta_label: gtk::Label,
    pub now_label: gtk::Label,
    pub next_label: gtk::Label,
    pub desc_label: gtk::Label,
    pub diag_label: gtk::Label,
    pub status_label: gtk::Label,
    pub play_btn: gtk::Button,
    pub vol_scale: gtk::Scale,
    pub mute_btn: gtk::ToggleButton,
    pub aspect_btn: gtk::Button,
    pub audio_btn: gtk::Button,
    pub sub_btn: gtk::Button,
    pub fav_btn: gtk::ToggleButton,
    pub rec_btn: gtk::ToggleButton,
    pub episodes_box: gtk::Box,
    pub episodes_list: gtk::ListBox,
    pub episodes_title: gtk::Label,
    pub guide_box: gtk::Box,
    pub guide_header_fixed: gtk::Fixed,
    pub guide_rows_box: gtk::Box,
    pub guide_scroll: gtk::ScrolledWindow,
    pub guide_info_label: gtk::Label,
}

/// Lists currently shown in the middle column, for selection mapping.
pub struct MiddleLists {
    pub lists: Vec<(gtk::ListBox, Vec<ChannelRow>)>,
}

/// Expander content holders per category, for lazy row fills.
pub struct CategoryHolders {
    pub holders: Vec<(String, gtk::Box)>,
}

pub struct App {
    pub state: RefCell<State>,
    pub w: Widgets,
    pub lists: RefCell<MiddleLists>,
    pub holders: RefCell<CategoryHolders>,
    pub episode_rows: RefCell<Vec<gtk::ListBoxRow>>,
    pub logo_pending: RefCell<HashMap<String, Vec<gtk::Picture>>>,
    pub guide_queued: RefCell<bool>,
    pub row_epg: RefCell<HashMap<i64, gtk::Label>>,
    pub loaded: RefCell<std::collections::HashSet<(i64, String)>>,
    pub job_tx: mpsc::Sender<JobResult>,
    pub job_rx: RefCell<mpsc::Receiver<JobResult>>,
    pub player_tx: mpsc::Sender<PlayerMsg>,
    pub player_rx: RefCell<mpsc::Receiver<PlayerMsg>>,
}

pub type AppRef = Rc<App>;

fn section_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("section-label");
    label
}

fn status(app: &AppRef, message: &str) {
    app.w.status_label.set_text(message);
}

fn toast(app: &AppRef, message: &str) {
    app.w.toast.add_toast(adw::Toast::new(message));
}

/// Build the window. Returns the app handle; callers kick off loading.
pub fn build(app: &gtk::Application, width: i32, height: i32) -> AppRef {
    let window = adw::ApplicationWindow::new(app);
    window.set_title(Some("Macksie IPTV"));
    window.set_default_size(width, height);

    let toast_overlay = adw::ToastOverlay::new();
    window.set_content(Some(&toast_overlay));

    let header = gtk::HeaderBar::new();
    let header_title = gtk::Label::new(Some("MACKSIE IPTV"));
    header_title.add_css_class("app-title");
    header.set_title_widget(Some(&header_title));
    let full_btn = gtk::Button::from_icon_name("view-fullscreen");
    full_btn.set_tooltip_text(Some("Fullscreen"));
    header.pack_end(&full_btn);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    toast_overlay.set_child(Some(&root));

    // --- three columns ---
    let outer = gtk::Paned::new(gtk::Orientation::Horizontal);
    outer.set_vexpand(true);
    outer.set_shrink_start_child(false);
    outer.set_shrink_end_child(false);
    outer.set_position(216);
    root.append(&outer);

    // LEFT sidebar
    let left = gtk::Box::new(gtk::Orientation::Vertical, 6);
    left.set_size_request(216, -1);
    left.set_margin_start(8);
    left.set_margin_end(8);
    left.set_margin_top(8);
    left.set_margin_bottom(8);
    outer.set_start_child(Some(&left));

    let logo = gtk::Label::new(Some("MACKSIE"));
    logo.set_xalign(0.0);
    logo.add_css_class("logo-label");
    left.append(&logo);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search"));
    left.append(&search);

    left.append(&section_label("Library"));
    let nav = gtk::ListBox::new();
    nav.set_selection_mode(gtk::SelectionMode::Single);
    left.append(&nav);
    for section in Section::all() {
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&gtk::Label::new(Some(section.title()))));
        row.set_activatable(true);
        nav.append(&row);
    }

    // MIDDLE + MAIN paned
    let inner = gtk::Paned::new(gtk::Orientation::Horizontal);
    inner.set_shrink_start_child(false);
    inner.set_shrink_end_child(false);
    inner.set_position(268);
    outer.set_end_child(Some(&inner));

    // MIDDLE sidebar
    let middle = gtk::Box::new(gtk::Orientation::Vertical, 6);
    middle.set_size_request(268, -1);
    middle.set_margin_start(4);
    middle.set_margin_end(4);
    middle.set_margin_top(8);
    middle.set_margin_bottom(8);
    inner.set_start_child(Some(&middle));

    let playlist_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let playlist_drop = gtk::DropDown::from_strings(&["No playlists"]);
    playlist_drop.set_hexpand(true);
    playlist_drop.set_tooltip_text(Some("Playlist"));
    let add_btn = gtk::Button::from_icon_name("list-add");
    add_btn.set_tooltip_text(Some("Add playlist"));
    let refresh_btn = gtk::Button::from_icon_name("view-refresh");
    refresh_btn.set_tooltip_text(Some("Refresh current playlist"));
    playlist_row.append(&playlist_drop);
    playlist_row.append(&add_btn);
    playlist_row.append(&refresh_btn);
    middle.append(&playlist_row);

    let middle_scroll = gtk::ScrolledWindow::new();
    middle_scroll.set_vexpand(true);
    middle_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    middle.append(&middle_scroll);
    let middle_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    middle_box.set_vexpand(true);
    middle_scroll.set_child(Some(&middle_box));

    // MAIN content
    let main_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    main_box.set_hexpand(true);
    main_box.set_margin_start(4);
    main_box.set_margin_end(8);
    main_box.set_margin_top(8);
    main_box.set_margin_bottom(8);
    inner.set_end_child(Some(&main_box));

    // Video renders into GTK's own GL surface (mpv render API): no X11
    // window id, no separate player window on any backend. The idle hint
    // floats over it until the first successful load.
    let preview_frame = gtk::Frame::new(None);
    let preview_overlay = gtk::Overlay::new();
    preview_overlay.set_size_request(-1, 360);
    let preview = gtk::GLArea::new();
    preview.set_auto_render(true);
    preview.set_hexpand(true);
    preview.set_vexpand(true);
    preview.set_can_focus(true);
    preview_overlay.set_child(Some(&preview));
    let preview_idle = gtk::Box::new(gtk::Orientation::Vertical, 6);
    preview_idle.set_halign(gtk::Align::Center);
    preview_idle.set_valign(gtk::Align::Center);
    let idle_label = gtk::Label::new(Some("Select a channel to start watching"));
    idle_label.add_css_class("empty-label");
    preview_idle.append(&idle_label);
    preview_overlay.add_overlay(&preview_idle);
    preview_frame.set_child(Some(&preview_overlay));
    main_box.append(&preview_frame);

    let spinner_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let spinner = gtk::Spinner::new();
    spinner.set_spinning(false);
    spinner_row.append(&spinner);
    let spinner_text = gtk::Label::new(Some(""));
    spinner_text.add_css_class("status-line");
    spinner_row.append(&spinner_text);
    main_box.append(&spinner_row);

    let title_label = gtk::Label::new(Some("No channel selected"));
    title_label.set_xalign(0.0);
    title_label.add_css_class("channel-title");
    main_box.append(&title_label);

    let meta_label = gtk::Label::new(Some(""));
    meta_label.set_xalign(0.0);
    meta_label.add_css_class("status-line");
    main_box.append(&meta_label);

    let now_label = gtk::Label::new(Some(""));
    now_label.set_xalign(0.0);
    now_label.add_css_class("guide-now");
    main_box.append(&now_label);

    let next_label = gtk::Label::new(Some(""));
    next_label.set_xalign(0.0);
    next_label.add_css_class("guide-next");
    main_box.append(&next_label);

    let desc_label = gtk::Label::new(Some(""));
    desc_label.set_xalign(0.0);
    desc_label.set_wrap(true);
    desc_label.add_css_class("guide-desc");
    main_box.append(&desc_label);

    // Guide timeline (Guide section only)
    let guide_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    guide_box.set_visible(false);
    let guide_controls = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let guide_back = gtk::Button::with_label("−3h");
    guide_back.set_tooltip_text(Some("Back 3 hours"));
    let guide_now_btn = gtk::Button::with_label("Now");
    guide_now_btn.set_tooltip_text(Some("Jump to now"));
    let guide_fwd = gtk::Button::with_label("+3h");
    guide_fwd.set_tooltip_text(Some("Forward 3 hours"));
    let guide_fetch = gtk::Button::with_label("Fetch guide");
    guide_fetch.set_tooltip_text(Some("Download the full programme guide"));
    let guide_info_label = gtk::Label::new(Some(""));
    guide_info_label.set_xalign(0.0);
    guide_info_label.add_css_class("status-line");
    guide_info_label.set_hexpand(true);
    for button in [&guide_back, &guide_now_btn, &guide_fwd, &guide_fetch] {
        guide_controls.append(button);
    }
    guide_controls.append(&guide_info_label);
    guide_box.append(&guide_controls);
    let guide_hint = gtk::Label::new(Some(
        "The timeline follows the channels loaded on the left — expand categories or search.",
    ));
    guide_hint.set_xalign(0.0);
    guide_hint.add_css_class("diag-line");
    guide_box.append(&guide_hint);
    let guide_header_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let guide_corner = gtk::Label::new(Some("Channel"));
    guide_corner.set_size_request(160, -1);
    guide_corner.set_xalign(0.0);
    guide_corner.add_css_class("section-label");
    guide_header_row.append(&guide_corner);
    let guide_header_scroll = gtk::ScrolledWindow::new();
    guide_header_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
    guide_header_scroll.set_hexpand(true);
    let guide_header_fixed = gtk::Fixed::new();
    guide_header_fixed.set_size_request(GUIDE_WIDTH, 24);
    guide_header_scroll.set_child(Some(&guide_header_fixed));
    guide_header_row.append(&guide_header_scroll);
    guide_box.append(&guide_header_row);
    let guide_scroll = gtk::ScrolledWindow::new();
    guide_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    guide_scroll.set_min_content_height(320);
    guide_scroll.set_vexpand(true);
    guide_header_scroll.set_hadjustment(Some(&guide_scroll.hadjustment()));
    let guide_rows_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    guide_scroll.set_child(Some(&guide_rows_box));
    guide_box.append(&guide_scroll);
    main_box.append(&guide_box);

    // NOTE: guide button wiring happens in wire_guide(), called from build()
    // once the App handle exists (see below).

    // Episodes (series only)
    let episodes_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    episodes_box.set_visible(false);
    let episodes_title = gtk::Label::new(Some("Episodes"));
    episodes_title.set_xalign(0.0);
    episodes_title.add_css_class("section-label");
    episodes_box.append(&episodes_title);
    let episodes_scroll = gtk::ScrolledWindow::new();
    episodes_scroll.set_min_content_height(160);
    episodes_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let episodes_list = gtk::ListBox::new();
    episodes_scroll.set_child(Some(&episodes_list));
    episodes_box.append(&episodes_scroll);
    main_box.append(&episodes_box);

    // Transport controls
    let transport = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let play_btn = gtk::Button::from_icon_name("media-playback-start");
    play_btn.set_tooltip_text(Some("Play / pause"));
    let stop_btn = gtk::Button::from_icon_name("media-playback-stop");
    stop_btn.set_tooltip_text(Some("Stop"));
    let prev_btn = gtk::Button::from_icon_name("media-skip-backward");
    prev_btn.set_tooltip_text(Some("Previous channel"));
    let up_btn = gtk::Button::with_label("Ch+");
    up_btn.set_tooltip_text(Some("Channel up"));
    let down_btn = gtk::Button::with_label("Ch-");
    down_btn.set_tooltip_text(Some("Channel down"));
    let aspect_btn = gtk::Button::with_label("16:9");
    aspect_btn.set_tooltip_text(Some("Aspect ratio"));
    let audio_btn = gtk::Button::with_label("A–");
    audio_btn.set_tooltip_text(Some("Cycle audio track"));
    let sub_btn = gtk::Button::with_label("S–");
    sub_btn.set_tooltip_text(Some("Cycle subtitle track"));
    let mute_btn = gtk::ToggleButton::with_label("Mute");
    let fav_btn = gtk::ToggleButton::with_label("☆");
    fav_btn.set_tooltip_text(Some("Favorite"));
    let rec_btn = gtk::ToggleButton::with_label("●");
    rec_btn.set_tooltip_text(Some("Record this stream to disk"));
    if crate::record::ffmpeg_path().is_none() {
        rec_btn.set_sensitive(false);
        rec_btn.set_tooltip_text(Some("Recording needs ffmpeg installed"));
    }
    let vol_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    vol_scale.set_value(100.0);
    vol_scale.set_hexpand(true);
    vol_scale.set_tooltip_text(Some("Volume"));
    for button in [&play_btn, &stop_btn, &prev_btn, &up_btn, &down_btn] {
        transport.append(button);
    }
    transport.append(&vol_scale);
    transport.append(&mute_btn);
    transport.append(&aspect_btn);
    transport.append(&audio_btn);
    transport.append(&sub_btn);
    transport.append(&fav_btn);
    transport.append(&rec_btn);
    main_box.append(&transport);

    let diag_label = gtk::Label::new(Some(""));
    diag_label.set_xalign(0.0);
    diag_label.add_css_class("diag-line");
    main_box.append(&diag_label);

    let status_label = gtk::Label::new(Some("Starting…"));
    status_label.set_xalign(0.0);
    status_label.add_css_class("status-line");
    main_box.append(&status_label);

    let (job_tx, job_rx) = mpsc::channel::<JobResult>();
    let (player_tx, player_rx) = mpsc::channel::<PlayerMsg>();

    let handle = Rc::new(App {
        state: RefCell::new(State::new()),
        w: Widgets {
            window: window.clone(),
            toast: toast_overlay,
            left_sidebar: left.clone(),
            playlist_drop,
            middle_box,
            search,
            preview,
            preview_idle,
            spinner,
            title_label,
            meta_label,
            now_label,
            next_label,
            desc_label,
            diag_label,
            status_label,
            play_btn,
            vol_scale,
            mute_btn,
            aspect_btn,
            audio_btn,
            sub_btn,
            fav_btn,
            rec_btn,
            episodes_box,
            episodes_list,
            episodes_title,
            guide_box,
            guide_header_fixed,
            guide_rows_box,
            guide_scroll,
            guide_info_label,
        },
        lists: RefCell::new(MiddleLists { lists: vec![] }),
        holders: RefCell::new(CategoryHolders { holders: vec![] }),
        episode_rows: RefCell::new(Vec::new()),
        logo_pending: RefCell::new(HashMap::new()),
        guide_queued: RefCell::new(false),
        row_epg: RefCell::new(HashMap::new()),
        loaded: RefCell::new(std::collections::HashSet::new()),
        job_tx,
        job_rx: RefCell::new(job_rx),
        player_tx,
        player_rx: RefCell::new(player_rx),
    });

    wire_navigation(&handle, &nav);
    wire_middle_header(&handle, &add_btn, &refresh_btn);
    wire_guide(
        &handle,
        &guide_back,
        &guide_now_btn,
        &guide_fwd,
        &guide_fetch,
    );
    wire_transport(&handle, &stop_btn, &prev_btn, &up_btn, &down_btn, &full_btn);
    wire_volume(&handle);
    wire_episodes(&handle);
    wire_recording(&handle);
    {
        let closing = handle.clone();
        handle.w.window.connect_close_request(move |_| {
            if let Some(recording) = closing.state.borrow_mut().recording.take() {
                let _ = crate::record::stop(recording);
            }
            glib::Propagation::Proceed
        });
    }
    {
        // Esc leaves fullscreen and brings the sidebar back.
        let keys_handle = handle.clone();
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, keyval, _, _| {
            if keyval == gtk::gdk::Key::Escape && keys_handle.w.window.is_fullscreen() {
                keys_handle.w.window.unfullscreen();
                keys_handle.w.left_sidebar.set_visible(true);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        handle.w.window.add_controller(keys);
    }
    {
        // Keep the sidebar in sync when fullscreen changes outside our own
        // toggle (e.g. a window-manager shortcut).
        let notify_handle = handle.clone();
        handle
            .w
            .window
            .connect_notify_local(Some("fullscreened"), move |window, _| {
                if let Some(window) = window.downcast_ref::<adw::ApplicationWindow>() {
                    notify_handle
                        .w
                        .left_sidebar
                        .set_visible(!window.is_fullscreen());
                }
            });
    }

    handle.w.search.connect_search_changed({
        let handle = handle.clone();
        move |entry| {
            // Debounce keystroke storms: rebuild once the user pauses.
            let generation = {
                let mut state = handle.state.borrow_mut();
                state.search_generation += 1;
                state.search = entry.text().to_string();
                state.search_generation
            };
            let settled = handle.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
                if settled.state.borrow().search_generation == generation {
                    rebuild_middle(&settled);
                }
            });
        }
    });

    handle.w.playlist_drop.connect_selected_notify({
        let handle = handle.clone();
        move |_| on_playlist_selected(&handle)
    });

    match Player::new(handle.player_tx.clone()) {
        Ok(player) => {
            handle.state.borrow_mut().player = Some(Rc::new(player));
            status(&handle, "Player ready.");
        }
        Err(e) => {
            status(&handle, &format!("Player failed to start: {e}"));
            toast(&handle, &format!("Player failed to start: {e}"));
        }
    }

    handle.w.preview.connect_render({
        let handle = handle.clone();
        move |area, _ctx| {
            // Without this, GL draws into the void and the preview stays
            // black while audio plays.
            area.attach_buffers();
            let player = handle.state.borrow().player.clone();
            let Some(player) = player else {
                return glib::Propagation::Proceed;
            };
            if let Err(e) = player.init_render() {
                status(&handle, &format!("Video unavailable: {e}"));
                return glib::Propagation::Proceed;
            }
            let scale = area.scale_factor().max(1);
            let (width, height) = (area.width() * scale, area.height() * scale);
            if width > 0 && height > 0 {
                if let Err(e) = player.render_frame(width, height) {
                    status(&handle, &format!("Video error: {e}"));
                }
            }
            glib::Propagation::Proceed
        }
    });

    // mpv flags new frames; turn each flag into a redraw at display rate.
    {
        let handle = handle.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(10), move || {
            let redraw = handle
                .state
                .borrow()
                .player
                .clone()
                .is_some_and(|player| player.take_redraw());
            if redraw {
                handle.w.preview.queue_render();
            }
            glib::ControlFlow::Continue
        });
    }

    let click = gtk::GestureClick::new();
    click.set_button(1);
    click.connect_pressed({
        let handle = handle.clone();
        move |_, n_press, _, _| {
            if n_press == 2 {
                toggle_fullscreen(&handle);
            }
        }
    });
    handle.w.preview.add_controller(click);

    window.present();
    data::load_playlists(handle.job_tx.clone());
    status(&handle, "Loading playlists…");
    pump(&handle);
    handle
}

fn clear_middle(app: &AppRef) {
    let mut child = app.w.middle_box.first_child();
    while let Some(node) = child {
        child = node.next_sibling();
        app.w.middle_box.remove(&node);
    }
    app.lists.borrow_mut().lists.clear();
    app.holders.borrow_mut().holders.clear();
    app.logo_pending.borrow_mut().clear();
    app.loaded.borrow_mut().clear();
    app.row_epg.borrow_mut().clear();
    app.state.borrow_mut().by_id.clear();
    app.state.borrow_mut().display_order.clear();
}

/// Load a cached logo file at thumbnail scale. Provider logos can be
/// 800px+; decoding them full-size for a 44px row would eat gigabytes.
fn set_logo_file(picture: &gtk::Picture, path: &std::path::Path) {
    match gdk_pixbuf::Pixbuf::from_file_at_scale(path, 88, 60, true) {
        Ok(pixbuf) => picture.set_pixbuf(Some(&pixbuf)),
        Err(_) => picture.set_filename(Some(path)),
    }
}

/// Small logo for a row. Served from the disk cache when present, fetched in
/// the background otherwise (`LogoReady` fills it in). `budget_ok` caps work
/// so huge lists stay fast: oversized lists get no pictures.
fn logo_picture(app: &AppRef, url: &str, budget_ok: bool) -> gtk::Picture {
    let picture = gtk::Picture::new();
    picture.set_content_fit(gtk4::ContentFit::ScaleDown);
    picture.set_size_request(44, 30);
    if url.is_empty() || !budget_ok {
        return picture;
    }
    let path = data::logo_path(url);
    if path.is_file() {
        set_logo_file(&picture, &path);
        return picture;
    }
    let mut pending = app.logo_pending.borrow_mut();
    if let Some(list) = pending.get_mut(url) {
        list.push(picture.clone());
    } else {
        pending.insert(url.to_owned(), vec![picture.clone()]);
        data::request_logo(app.job_tx.clone(), url.to_owned());
    }
    picture
}

fn channel_row_widget(app: &AppRef, row: &ChannelRow, with_logo: bool) -> gtk::ListBoxRow {
    let item = gtk::ListBoxRow::new();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.append(&logo_picture(app, &row.logo, with_logo));
    let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
    text.set_hexpand(true);
    let title_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let title = gtk::Label::new(Some(&row.title));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title_line.append(&title);
    if row.favorite {
        let star = gtk::Label::new(Some("★"));
        title_line.append(&star);
    }
    text.append(&title_line);
    // TiviMate-style second line: filled in when guide data arrives.
    let sub = gtk::Label::new(None);
    sub.set_xalign(0.0);
    sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
    sub.add_css_class("row-guide");
    text.append(&sub);
    line.append(&text);
    app.row_epg.borrow_mut().insert(row.id, sub.clone());
    item.set_child(Some(&line));
    item.set_activatable(true);
    item
}

fn append_channel_list(app: &AppRef, parent: &gtk::Box, rows: Vec<ChannelRow>) {
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    let with_logo = rows.len() <= 300;
    for row in &rows {
        list.append(&channel_row_widget(app, row, with_logo));
    }
    let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    {
        let mut state = app.state.borrow_mut();
        for row in &rows {
            state.by_id.insert(row.id, row.clone());
        }
        state.display_order.extend(ids);
    }
    app.lists.borrow_mut().lists.push((list.clone(), rows));
    let selected = app.clone();
    let selected_list = list.clone();
    list.connect_row_selected(move |_, row| {
        if let Some(row) = row {
            on_row_chosen(&selected, &selected_list, row.index());
        }
    });
    let played = app.clone();
    let play_list = list.clone();
    list.connect_row_activated(move |_, row| {
        on_row_chosen(&played, &play_list, row.index());
        play_current(&played);
    });
    parent.append(&list);
}

/// Rebuild the middle column for the current section/playlist/search.
pub fn rebuild_middle(app: &AppRef) {
    clear_middle(app);
    let (section, playlist_id, search) = {
        let state = app.state.borrow();
        (state.section, state.playlist_id, state.search.clone())
    };
    let Some(playlist_id) = playlist_id else {
        let hint = gtk::Label::new(Some("No playlists yet — press + to add one."));
        hint.add_css_class("empty-label");
        hint.set_wrap(true);
        app.w.middle_box.append(&hint);
        return;
    };
    match section {
        Section::Recordings => build_recordings(app),
        Section::Settings => build_settings(app, playlist_id),
        Section::Favorites => {
            data::load_rows(
                app.job_tx.clone(),
                playlist_id,
                None,
                None,
                search,
                true,
                false,
            );
            status(app, "Loading favorites…");
        }
        Section::History => {
            data::load_rows(
                app.job_tx.clone(),
                playlist_id,
                None,
                None,
                search,
                false,
                true,
            );
            status(app, "Loading history…");
        }
        Section::Tv | Section::Movies | Section::Series | Section::Guide => {
            let kind = section.kind_filter();
            if !search.trim().is_empty() {
                data::load_rows(
                    app.job_tx.clone(),
                    playlist_id,
                    None,
                    kind.map(str::to_owned),
                    search,
                    false,
                    false,
                );
                status(app, "Searching…");
                return;
            }
            let categories = app.state.borrow().categories.clone();
            if categories.is_empty() {
                let hint = gtk::Label::new(Some("Loading…"));
                hint.add_css_class("empty-label");
                app.w.middle_box.append(&hint);
                return;
            }
            for (category, count) in categories {
                let expander = gtk::Expander::new(Some(&format!("{category} ({count})")));
                expander.set_expanded(false);
                let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
                expander.set_child(Some(&holder));
                app.w.middle_box.append(&expander);
                app.holders
                    .borrow_mut()
                    .holders
                    .push((category.clone(), holder));
                // Rows load only when the expander is first opened, so
                // startup never builds tens of thousands of widgets.
                let opened = app.clone();
                expander.connect_expanded_notify(move |expander| {
                    if !expander.is_expanded() {
                        return;
                    }
                    let (pid, section) = {
                        let state = opened.state.borrow();
                        (state.playlist_id, state.section)
                    };
                    let Some(pid) = pid else { return };
                    if !opened.loaded.borrow_mut().insert((pid, category.clone())) {
                        return;
                    }
                    data::load_rows(
                        opened.job_tx.clone(),
                        pid,
                        Some(category.clone()),
                        section.kind_filter().map(str::to_owned),
                        String::new(),
                        false,
                        false,
                    );
                });
            }
        }
    }
}

fn find_row(app: &AppRef, list: &gtk::ListBox, index: i32) -> Option<ChannelRow> {
    app.lists
        .borrow()
        .lists
        .iter()
        .find(|(known, _)| known == list)
        .and_then(|(_, rows)| rows.get(index as usize).cloned())
}

/// Single click / keyboard selection: show details, remember position.
fn on_row_chosen(app: &AppRef, list: &gtk::ListBox, index: i32) {
    let Some(row) = find_row(app, list, index) else {
        return;
    };
    select_channel(app, row, false, None);
}

/// Select a channel. `guide` carries (now, next, description) from a timeline
/// programme click and skips the async now/next lookup for that channel.
pub fn select_channel(
    app: &AppRef,
    row: ChannelRow,
    autoplay: bool,
    guide: Option<(String, String, String)>,
) {
    save_position_of_current(app);
    {
        let mut state = app.state.borrow_mut();
        if let Some(current) = state.current.replace(row.clone()) {
            state.previous = Some(current);
        }
        state.retry_count = 0;
        state.episodes.clear();
    }
    app.w.title_label.set_text(&row.title);
    let meta = match row.kind.as_str() {
        "movie" => format!("Movie{}", rating_suffix(&row)),
        "series" => format!("Series{}", rating_suffix(&row)),
        _ => format!("Live TV{}", rating_suffix(&row)),
    };
    app.w.meta_label.set_text(&meta);
    app.w.now_label.set_text("");
    app.w.next_label.set_text("");
    app.w.desc_label.set_text(if row.plot.is_empty() {
        ""
    } else {
        row.plot.as_str()
    });
    app.w.diag_label.set_text("");
    app.w.episodes_box.set_visible(false);
    clear_episodes(app);
    {
        app.state.borrow_mut().suppress_fav = true;
        let fav = app.w.fav_btn.clone();
        fav.set_active(row.favorite);
        fav.set_label(if row.favorite { "★" } else { "☆" });
        app.state.borrow_mut().suppress_fav = false;
    }
    status(app, &format!("Selected {}", row.title));
    let content_id = row.id;
    let guided = guide.is_some();
    if let Some((now, next, desc)) = guide {
        if !now.is_empty() {
            app.w.now_label.set_text(&format!("Now: {now}"));
        }
        if !next.is_empty() {
            app.w.next_label.set_text(&format!("Next: {next}"));
        }
        if !desc.is_empty() {
            app.w.desc_label.set_text(&desc);
        }
    } else {
        data::load_now_next(app.job_tx.clone(), content_id);
    }
    if row.kind == "series" {
        let playlist_id = app.state.borrow().playlist_id.unwrap_or(0);
        data::load_episodes(
            app.job_tx.clone(),
            content_id,
            playlist_id,
            row.stream_id.clone(),
        );
        status(app, "Loading episodes…");
    } else if row.kind == "live" && !guided {
        // Xtream short-EPG fills gaps where no XMLTV data was imported.
        let playlist_id = app.state.borrow().playlist_id.unwrap_or(0);
        let stream_id = row.stream_id.clone();
        let tx = app.job_tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            data::fetch_short_epg(tx, content_id, playlist_id, stream_id);
        });
    }
    if autoplay {
        play_current(app);
    }
}

fn rating_suffix(row: &ChannelRow) -> String {
    if row.rating.trim().is_empty() {
        String::new()
    } else {
        format!(" · ★ {}", row.rating.trim())
    }
}

/// Save resume position for the outgoing movie/series (live TV has no timeline).
fn save_position_of_current(app: &AppRef) {
    let (player, current) = (
        app.state.borrow().player.clone(),
        app.state.borrow().current.clone(),
    );
    let (Some(player), Some(current)) = (player, current) else {
        return;
    };
    if current.kind == "live" {
        return;
    }
    if let (Some(pos), Some(dur)) = (player.time_pos(), player.duration()) {
        if dur > 30.0 {
            let content_id = current.id;
            std::thread::spawn(move || {
                if let Ok(conn) = macksie_iptv::open_db() {
                    let _ = macksie_iptv::store::save_position(
                        &conn,
                        content_id,
                        (pos * 1000.0) as i64,
                        (dur * 1000.0) as i64,
                    );
                }
            });
        }
    }
}

/// Play the selected channel/movie/episode through libmpv.
pub fn play_current(app: &AppRef) {
    let (player, current) = (
        app.state.borrow().player.clone(),
        app.state.borrow().current.clone(),
    );
    let Some(player) = player else {
        toast(app, "Video is not ready yet (no X11 embed).");
        return;
    };
    let Some(current) = current else {
        toast(app, "Select a channel first.");
        return;
    };
    if current.stream_url.trim().is_empty() {
        toast(app, "This entry has no playable stream address.");
        return;
    }
    // Resume movies/series where they stopped.
    let start = if current.kind == "live" {
        None
    } else {
        std::thread::spawn({
            let content_id = current.id;
            move || {
                macksie_iptv::open_db()
                    .ok()
                    .and_then(|conn| macksie_iptv::store::load_position(&conn, content_id).ok())
            }
        })
        .join()
        .ok()
        .flatten()
        .filter(|(pos, dur)| *pos > 10_000 && *dur > 0 && *pos < *dur - 30_000)
        .map(|(pos, _)| pos as f64 / 1000.0)
    };
    match player.load(&current.stream_url, start) {
        Ok(()) => {
            {
                let mut state = app.state.borrow_mut();
                state.retry_count = 0;
                state.retry_at = 0;
                state.retry_url.clear();
                state.last_url = current.stream_url.clone();
            }
            app.w.play_btn.set_icon_name("media-playback-pause");
            app.w.spinner.set_spinning(true);
            status(app, &format!("Loading {}…", current.title));
            let content_id = current.id;
            std::thread::spawn(move || {
                if let Ok(conn) = macksie_iptv::open_db() {
                    let _ = macksie_iptv::store::mark_watched(&conn, content_id);
                }
            });
        }
        Err(e) => {
            app.w.spinner.set_spinning(false);
            status(app, &format!("Playback failed: {e}"));
            toast(app, &format!("Playback failed: {e}"));
        }
    }
}

pub fn stop_playback(app: &AppRef) {
    save_position_of_current(app);
    if let Some(player) = app.state.borrow().player.clone() {
        player.stop();
    }
    app.w.play_btn.set_icon_name("media-playback-start");
    app.w.spinner.set_spinning(false);
    app.w.diag_label.set_text("");
    status(app, "Stopped.");
}

/// Step through the visible channel order, wrapping around.
fn step_channel(app: &AppRef, direction: i32) {
    let (order, current_id) = {
        let state = app.state.borrow();
        (
            state.display_order.clone(),
            state.current.as_ref().map(|row| row.id),
        )
    };
    if order.is_empty() {
        return;
    }
    let next_id = match current_id.and_then(|id| order.iter().position(|known| *known == id)) {
        Some(index) => order[(index as i32 + direction).rem_euclid(order.len() as i32) as usize],
        None => order[0],
    };
    let row = app.state.borrow().by_id.get(&next_id).cloned();
    if let Some(row) = row {
        select_channel(app, row, true, None);
    }
}

fn play_previous(app: &AppRef) {
    let previous = app.state.borrow().previous.clone();
    if let Some(row) = previous {
        select_channel(app, row, true, None);
    } else {
        toast(app, "No previous channel yet.");
    }
}

fn clear_episodes(app: &AppRef) {
    let mut child = app.w.episodes_list.first_child();
    while let Some(node) = child {
        child = node.next_sibling();
        app.w.episodes_list.remove(&node);
    }
    app.episode_rows.borrow_mut().clear();
}

fn render_episodes(app: &AppRef) {
    clear_episodes(app);
    let episodes = app.state.borrow().episodes.clone();
    if episodes.is_empty() {
        return;
    }
    let mut last_season = -1;
    for episode in &episodes {
        if episode.season != last_season {
            last_season = episode.season;
            let header = gtk::ListBoxRow::new();
            header.set_selectable(false);
            header.set_activatable(false);
            let label = gtk::Label::new(Some(&format!("Season {}", episode.season)));
            label.set_xalign(0.0);
            label.add_css_class("section-label");
            header.set_child(Some(&label));
            app.w.episodes_list.append(&header);
        }
        let row = gtk::ListBoxRow::new();
        let title = if episode.title.trim().is_empty() {
            format!("Episode {}", episode.episode)
        } else {
            format!("E{} · {}", episode.episode, episode.title)
        };
        let label = gtk::Label::new(Some(&title));
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.set_child(Some(&label));
        row.set_activatable(true);
        app.w.episodes_list.append(&row);
        app.episode_rows.borrow_mut().push(row);
    }
    app.w
        .episodes_title
        .set_text(&format!("Episodes ({})", episodes.len()));
    app.w.episodes_box.set_visible(true);
}

/// Fullscreen with the interface following it: the left sidebar hides so
/// the middle column and preview take the screen; restoring brings it back.
fn toggle_fullscreen(app: &AppRef) {
    let fullscreen = !app.w.window.is_fullscreen();
    if fullscreen {
        app.w.window.fullscreen();
    } else {
        app.w.window.unfullscreen();
    }
    app.w.left_sidebar.set_visible(!fullscreen);
}

/// Drain background results and player events on the main loop.
fn pump(app: &AppRef) {
    let weak = Rc::downgrade(app);
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        let Some(app) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        while let Ok(job) = app.job_rx.borrow().try_recv() {
            handle_job(&app, job);
        }
        while let Ok(event) = app.player_rx.borrow().try_recv() {
            handle_player_event(&app, event);
        }
        // Scheduled live-stream retry, handled here so no worker thread
        // needs to own the (not thread-safe) player.
        let due = {
            let mut state = app.state.borrow_mut();
            if state.retry_at != 0 && data::unix_now() >= state.retry_at {
                state.retry_at = 0;
                Some((state.retry_url.clone(), state.retry_count))
            } else {
                None
            }
        };
        if let Some((url, attempt)) = due {
            if !url.is_empty() {
                if let Some(player) = app.state.borrow().player.clone() {
                    let _ = player.load(&url, None);
                    status(&app, &format!("Retrying ({attempt}/3)…"));
                }
            }
        }
        glib::ControlFlow::Continue
    });
}

fn handle_job(app: &AppRef, job: JobResult) {
    match job {
        JobResult::Failed(e) => {
            status(app, &format!("Error: {e}"));
            toast(app, &format!("Error: {e}"));
        }
        JobResult::Playlists(playlists) => on_playlists(app, playlists),
        JobResult::Channels {
            playlist_id,
            categories,
        } => {
            if app.state.borrow().playlist_id == Some(playlist_id) {
                app.state.borrow_mut().categories = categories;
                rebuild_middle(app);
            }
        }
        JobResult::Rows {
            rows,
            category,
            total,
            playlist_id,
        } => on_rows(app, rows, category, total, playlist_id),
        JobResult::NowNext {
            content_id,
            now,
            next,
            desc,
        } => {
            let current_id = app.state.borrow().current.as_ref().map(|row| row.id);
            if current_id != Some(content_id) {
                return;
            }
            if !now.is_empty() {
                app.w.now_label.set_text(&format!("Now: {now}"));
            }
            if !next.is_empty() {
                app.w.next_label.set_text(&format!("Next: {next}"));
            }
            if !desc.is_empty() && app.w.desc_label.text().is_empty() {
                app.w.desc_label.set_text(&desc);
            }
        }
        JobResult::ShortEpg {
            content_id,
            now,
            next,
        } => {
            // Only fills gaps: XMLTV data already shown wins.
            let current_id = app.state.borrow().current.as_ref().map(|row| row.id);
            if current_id != Some(content_id) || (now.is_empty() && next.is_empty()) {
                return;
            }
            if !now.is_empty() && app.w.now_label.text().is_empty() {
                app.w.now_label.set_text(&format!("Now: {now}"));
            }
            if !next.is_empty() && app.w.next_label.text().is_empty() {
                app.w.next_label.set_text(&format!("Next: {next}"));
            }
        }
        JobResult::RowEpg { spans } => {
            render_row_epg(app, &spans);
        }
        JobResult::GuideSpans { from, spans } => {
            if app.state.borrow().section != Section::Guide {
                return;
            }
            if app.state.borrow().guide_from != from {
                return;
            }
            render_guide(app, from, &spans);
            // Keep the now-line in view on fresh loads.
            let now = data::unix_now();
            if now >= from {
                let x = ((now - from).min(GUIDE_HOURS * 3600) as f64 / 60.0) * GUIDE_PPM;
                app.w
                    .guide_scroll
                    .hadjustment()
                    .set_value((x - 200.0).max(0.0));
            }
        }
        JobResult::LogoReady { url, ok } => {
            let Some(pictures) = app.logo_pending.borrow_mut().remove(&url) else {
                return;
            };
            if !ok {
                return;
            }
            let path = data::logo_path(&url);
            for picture in pictures {
                set_logo_file(&picture, &path);
            }
        }
        JobResult::GuideFetched {
            playlist_id,
            programs,
            mapped,
            total,
        } => {
            let info = format!("Guide: {programs} programmes · {mapped}/{total} channels mapped");
            app.state.borrow_mut().guide_info = info.clone();
            app.w.guide_info_label.set_text(&info);
            toast(app, &info);
            if app.state.borrow().playlist_id == Some(playlist_id)
                && app.state.borrow().section == Section::Guide
            {
                reload_guide_spans(app);
            }
        }
        JobResult::Episodes {
            content_id,
            episodes,
        } => {
            let current_id = app.state.borrow().current.as_ref().map(|row| row.id);
            if current_id != Some(content_id) {
                return;
            }
            app.state.borrow_mut().episodes = episodes;
            render_episodes(app);
            status(app, "Episodes loaded.");
        }
        JobResult::Imported { name, count } => {
            toast(app, &format!("Added {name}: {count} entries."));
            data::load_playlists(app.job_tx.clone());
        }
        JobResult::Refreshed { playlist_id, count } => {
            toast(app, &format!("Refreshed: {count} entries."));
            if app.state.borrow().playlist_id == Some(playlist_id) {
                data::load_channel_index(app.job_tx.clone(), playlist_id);
            }
        }
    }
}

fn capped_hint(total: usize, shown: usize) -> Option<gtk::Label> {
    if total > shown {
        let hint = gtk::Label::new(Some(&format!(
            "Showing first {shown} of {total} — narrow the search to see more."
        )));
        hint.set_xalign(0.0);
        hint.set_wrap(true);
        hint.add_css_class("diag-line");
        Some(hint)
    } else {
        None
    }
}

fn on_rows(
    app: &AppRef,
    rows: Vec<ChannelRow>,
    category: Option<String>,
    total: usize,
    playlist_id: i64,
) {
    // Drop results that arrived after the user switched playlists.
    if app.state.borrow().playlist_id != Some(playlist_id) {
        return;
    }
    let section = app.state.borrow().section;
    match section {
        Section::Tv | Section::Movies | Section::Series | Section::Guide => {
            if let Some(category) = category {
                // Lazy per-category fill into its expander.
                let holder = app
                    .holders
                    .borrow()
                    .holders
                    .iter()
                    .find(|(name, _)| *name == category)
                    .map(|(_, holder)| holder.clone());
                if let Some(holder) = holder {
                    if let Some(hint) = capped_hint(total, rows.len()) {
                        holder.append(&hint);
                    }
                    let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
                    append_channel_list(app, &holder, rows);
                    if section == Section::Guide {
                        reload_guide_spans(app);
                    } else {
                        request_row_epg(app, &ids);
                    }
                }
            } else {
                clear_middle(app);
                if rows.is_empty() {
                    let hint = gtk::Label::new(Some("Nothing here yet."));
                    hint.add_css_class("empty-label");
                    app.w.middle_box.append(&hint);
                } else {
                    if let Some(hint) = capped_hint(total, rows.len()) {
                        app.w.middle_box.append(&hint);
                    }
                    let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
                    append_channel_list(app, &app.w.middle_box.clone(), rows);
                    if section != Section::Guide {
                        request_row_epg(app, &ids);
                    }
                }
                if section == Section::Guide {
                    reload_guide_spans(app);
                }
                status(app, "Ready.");
            }
        }
        Section::Favorites | Section::History => {
            clear_middle(app);
            if rows.is_empty() {
                let hint = gtk::Label::new(Some(if section == Section::Favorites {
                    "No favorites yet — press ☆ on anything you watch."
                } else {
                    "Nothing watched yet — play something first."
                }));
                hint.add_css_class("empty-label");
                hint.set_wrap(true);
                app.w.middle_box.append(&hint);
            } else {
                append_channel_list(app, &app.w.middle_box.clone(), rows);
            }
            status(app, "Ready.");
        }
        Section::Recordings | Section::Settings => {}
    }
}

fn handle_player_event(app: &AppRef, event: PlayerMsg) {
    match event {
        PlayerMsg::FileLoaded => {
            app.w.spinner.set_spinning(false);
            app.w.preview_idle.set_visible(false);
            if let Some(player) = app.state.borrow().player.clone() {
                app.w.diag_label.set_text(&player.diagnostics());
                app.w.vol_scale.set_value(player.volume());
                let muted = app.w.mute_btn.clone();
                muted.set_active(player.muted());
            }
            let title = app
                .state
                .borrow()
                .current
                .as_ref()
                .map(|row| row.title.clone())
                .unwrap_or_default();
            status(app, &format!("Playing {title}"));
        }
        PlayerMsg::Ended { reason, is_error } => {
            app.w.spinner.set_spinning(false);
            let kind = app
                .state
                .borrow()
                .current
                .as_ref()
                .map(|row| row.kind.clone())
                .unwrap_or_default();
            if is_error && kind == "live" {
                let retries = app.state.borrow().retry_count;
                if retries < 3 {
                    // Retry from the main loop (no worker thread owns the player).
                    let mut state = app.state.borrow_mut();
                    state.retry_count = retries + 1;
                    state.retry_url = state.last_url.clone();
                    state.retry_at = data::unix_now() + 3;
                    drop(state);
                    status(app, &format!("Signal lost — retrying ({}/3)…", retries + 1));
                    app.w.spinner.set_spinning(true);
                    return;
                }
                status(app, "Stream failed after 3 retries.");
                toast(app, "Stream failed after 3 retries.");
            } else if is_error {
                status(app, &format!("Playback error (mpv code {reason})."));
                toast(app, &format!("Playback error (mpv code {reason})."));
            } else {
                status(app, "Ended.");
            }
            app.w.diag_label.set_text("");
        }
        PlayerMsg::Fatal(e) => {
            app.w.spinner.set_spinning(false);
            status(app, &format!("Player error: {e}"));
            toast(app, &format!("Player error: {e}"));
        }
    }
}

fn on_playlists(app: &AppRef, playlists: Vec<PlaylistRow>) {
    let keep = app.state.borrow().playlist_id;
    app.state.borrow_mut().playlists = playlists.clone();
    let names: Vec<String> = playlists.iter().map(|p| p.name.clone()).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let strings = if refs.is_empty() {
        gtk::StringList::new(&["No playlists"])
    } else {
        gtk::StringList::new(&refs)
    };
    app.w.playlist_drop.set_model(Some(&strings));
    let select = keep
        .and_then(|id| playlists.iter().position(|p| p.id == id))
        .unwrap_or(0);
    if playlists.is_empty() {
        app.state.borrow_mut().playlist_id = None;
        rebuild_middle(app);
        status(app, "No playlists — press + to add one.");
        return;
    }
    // Triggers on_playlist_selected through the notify signal; set state first.
    app.w.playlist_drop.set_selected(select as u32);
    // The signal may not fire when the index is unchanged — sync directly.
    on_playlist_selected(app);
    // Startup: honor per-playlist auto-refresh intervals.
    let now = data::unix_now();
    for playlist in &playlists {
        if playlist.kind == "m3u-url"
            && playlist.refresh_hours > 0
            && now - playlist.refreshed_at > playlist.refresh_hours * 3600
        {
            status(app, &format!("Auto-refreshing {}…", playlist.name));
            data::refresh_playlist(app.job_tx.clone(), playlist.id);
        }
    }
}

fn on_playlist_selected(app: &AppRef) {
    let index = app.w.playlist_drop.selected() as usize;
    let playlist = app.state.borrow().playlists.get(index).cloned();
    let Some(playlist) = playlist else {
        return;
    };
    if app.state.borrow().playlist_id == Some(playlist.id) {
        return;
    }
    stop_playback(app);
    app.state.borrow_mut().playlist_id = Some(playlist.id);
    app.state.borrow_mut().current = None;
    app.state.borrow_mut().categories.clear();
    clear_box(&app.w.guide_rows_box);
    app.w.title_label.set_text("No channel selected");
    app.w.meta_label.set_text("");
    app.w.now_label.set_text("");
    app.w.next_label.set_text("");
    app.w.desc_label.set_text("");
    app.w.episodes_box.set_visible(false);
    status(app, &format!("Loading {}…", playlist.name));
    data::load_channel_index(app.job_tx.clone(), playlist.id);
}

fn wire_navigation(app: &AppRef, nav: &gtk::ListBox) {
    let handle = app.clone();
    nav.connect_row_selected(move |_, row| {
        let Some(row) = row else { return };
        let section = Section::all()[row.index() as usize % Section::all().len()];
        if handle.state.borrow().section == section {
            return;
        }
        handle.state.borrow_mut().section = section;
        enter_section(&handle, section);
        rebuild_middle(&handle);
        status(&handle, section.title());
    });
    // Start on TV.
    nav.select_row(nav.row_at_index(0).as_ref());
}

/// Show/hide section-specific panels when the left navigation changes.
fn enter_section(app: &AppRef, section: Section) {
    let guide = section == Section::Guide;
    app.w.guide_box.set_visible(guide);
    if guide {
        clear_box(&app.w.guide_rows_box);
        status(app, "Loading timeline…");
    }
}

fn wire_middle_header(app: &AppRef, add_btn: &gtk::Button, refresh_btn: &gtk::Button) {
    add_btn.connect_clicked({
        let handle = app.clone();
        move |_| show_add_dialog(&handle)
    });
    refresh_btn.connect_clicked({
        let handle = app.clone();
        move |_| {
            let Some(id) = handle.state.borrow().playlist_id else {
                toast(&handle, "Add a playlist first.");
                return;
            };
            let kind = handle
                .state
                .borrow()
                .playlist()
                .map(|p| p.kind.clone())
                .unwrap_or_default();
            if kind == "m3u-file" || kind == "m3u-text" {
                toast(&handle, "Local files refresh by re-importing them.");
                return;
            }
            status(&handle, "Refreshing…");
            data::refresh_playlist(handle.job_tx.clone(), id);
        }
    });
}

fn wire_transport(
    app: &AppRef,
    stop_btn: &gtk::Button,
    prev_btn: &gtk::Button,
    up_btn: &gtk::Button,
    down_btn: &gtk::Button,
    full_btn: &gtk::Button,
) {
    app.w.play_btn.connect_clicked({
        let handle = app.clone();
        move |button| {
            // No selection yet: play means "play the selected row".
            if handle.state.borrow().current.is_none() {
                play_current(&handle);
                return;
            }
            let Some(player) = handle.state.borrow().player.clone() else {
                play_current(&handle);
                return;
            };
            // Start (not toggle) when nothing is loaded, or when the
            // selection differs from what's playing.
            let should_start = player.is_idle()
                || handle
                    .state
                    .borrow()
                    .current
                    .as_ref()
                    .is_some_and(|row| row.stream_url != handle.state.borrow().last_url);
            if should_start {
                play_current(&handle);
                button.set_icon_name("media-playback-pause");
                return;
            }
            let paused = player.toggle_pause();
            button.set_icon_name(if paused {
                "media-playback-start"
            } else {
                "media-playback-pause"
            });
        }
    });
    stop_btn.connect_clicked({
        let handle = app.clone();
        move |_| stop_playback(&handle)
    });
    prev_btn.connect_clicked({
        let handle = app.clone();
        move |_| play_previous(&handle)
    });
    up_btn.connect_clicked({
        let handle = app.clone();
        move |_| step_channel(&handle, 1)
    });
    down_btn.connect_clicked({
        let handle = app.clone();
        move |_| step_channel(&handle, -1)
    });
    full_btn.connect_clicked({
        let handle = app.clone();
        move |_| toggle_fullscreen(&handle)
    });
    app.w.aspect_btn.connect_clicked({
        let handle = app.clone();
        move |button| {
            if let Some(player) = handle.state.borrow().player.clone() {
                button.set_label(&player.cycle_aspect());
            } else {
                toast(&handle, "Player is not ready yet.");
            }
        }
    });
    app.w.audio_btn.connect_clicked({
        let handle = app.clone();
        move |button| {
            if let Some(player) = handle.state.borrow().player.clone() {
                button.set_label(&format!("A{}", player.cycle_audio()));
            } else {
                toast(&handle, "Player is not ready yet.");
            }
        }
    });
    app.w.sub_btn.connect_clicked({
        let handle = app.clone();
        move |button| {
            if let Some(player) = handle.state.borrow().player.clone() {
                let sid = player.cycle_sub();
                let label = if sid < 0 {
                    "S–".to_owned()
                } else {
                    format!("S{sid}")
                };
                button.set_label(&label);
            } else {
                toast(&handle, "Player is not ready yet.");
            }
        }
    });
    app.w.fav_btn.connect_toggled({
        let handle = app.clone();
        move |button| {
            if handle.state.borrow().suppress_fav {
                return;
            }
            let active = button.is_active();
            button.set_label(if active { "★" } else { "☆" });
            let current = handle.state.borrow().current.clone();
            let Some(current) = current else { return };
            let content_id = current.id;
            std::thread::spawn(move || {
                if let Ok(conn) = macksie_iptv::open_db() {
                    let _ = macksie_iptv::store::set_favorite(&conn, content_id, active);
                }
            });
            // Keep the in-memory copy in sync for ch+/ch- and details.
            if let Some(known) = handle.state.borrow_mut().by_id.get_mut(&content_id) {
                known.favorite = active;
            }
            if let Some(current) = handle.state.borrow_mut().current.as_mut() {
                current.favorite = active;
            }
            if handle.state.borrow().section == Section::Favorites {
                rebuild_middle(&handle);
            }
        }
    });
}

fn wire_volume(app: &AppRef) {
    app.w.vol_scale.connect_value_changed({
        let handle = app.clone();
        move |scale| {
            if let Some(player) = handle.state.borrow().player.clone() {
                player.set_volume(scale.value());
            }
        }
    });
    app.w.mute_btn.connect_toggled({
        let handle = app.clone();
        move |button| {
            if let Some(player) = handle.state.borrow().player.clone() {
                player.set_muted(button.is_active());
            }
        }
    });
}

fn wire_recording(app: &AppRef) {
    app.w.rec_btn.connect_toggled({
        let handle = app.clone();
        move |button| {
            if button.is_active() {
                if handle.state.borrow().recording.is_some() {
                    return;
                }
                let current = handle.state.borrow().current.clone();
                let Some(current) = current else {
                    button.set_active(false);
                    toast(&handle, "Select a channel first.");
                    return;
                };
                if current.stream_url.trim().is_empty() {
                    button.set_active(false);
                    toast(&handle, "This entry has no stream address.");
                    return;
                }
                match crate::record::start(&current.stream_url, &current.title) {
                    Ok(recording) => {
                        status(&handle, &format!("● Recording {}…", current.title));
                        handle.state.borrow_mut().recording = Some(recording);
                        button.set_label("■");
                    }
                    Err(e) => {
                        button.set_active(false);
                        toast(&handle, &format!("Recording failed: {e}"));
                    }
                }
            } else {
                button.set_label("●");
                let recording = handle.state.borrow_mut().recording.take();
                let Some(recording) = recording else {
                    return;
                };
                match crate::record::stop(recording) {
                    Ok((path, bytes)) => {
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("recording");
                        let mb = bytes as f64 / 1048576.0;
                        status(&handle, &format!("Saved {name} ({mb:.1} MB)"));
                        toast(&handle, &format!("Saved {name} ({mb:.1} MB)"));
                        if handle.state.borrow().section == Section::Recordings {
                            rebuild_middle(&handle);
                        }
                    }
                    Err(e) => toast(&handle, &format!("Stop failed: {e}")),
                }
            }
        }
    });
}

/// Recordings on disk. Rows play the file; the bin button deletes it
/// (two presses to confirm).
fn build_recordings(app: &AppRef) {
    clear_middle(app);
    let files = crate::record::list();
    if files.is_empty() {
        let hint = gtk::Label::new(Some(
            "No recordings yet — press ● in the transport bar while watching.",
        ));
        hint.add_css_class("empty-label");
        hint.set_wrap(true);
        app.w.middle_box.append(&hint);
        status(app, "No recordings.");
        return;
    }
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    for file in &files {
        let item = gtk::ListBoxRow::new();
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let mb = file.bytes as f64 / 1048576.0;
        let label = gtk::Label::new(Some(&format!("{} ({mb:.1} MB)", file.name)));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        line.append(&label);
        let delete = gtk::Button::from_icon_name("user-trash");
        delete.set_tooltip_text(Some("Delete recording"));
        delete.set_has_frame(false);
        let armed = std::rc::Rc::new(std::cell::Cell::new(false));
        {
            let handle = app.clone();
            let path = file.path.clone();
            delete.connect_clicked(move |button| {
                if !armed.get() {
                    armed.set(true);
                    button.set_icon_name("user-trash-full");
                    button.set_tooltip_text(Some("Click again to confirm deletion"));
                    return;
                }
                if std::fs::remove_file(&path).is_ok() {
                    rebuild_middle(&handle);
                } else {
                    toast(&handle, "Could not delete the file.");
                }
            });
        }
        line.append(&delete);
        item.set_child(Some(&line));
        item.set_activatable(true);
        list.append(&item);
    }
    let count = files.len();
    let played = app.clone();
    let owned: Vec<crate::record::RecordingFile> = files;
    list.connect_row_activated(move |_, row| {
        if let Some(file) = owned.get(row.index() as usize) {
            play_recording(&played, file);
        }
    });
    app.w.middle_box.append(&list);
    status(app, &format!("{count} recordings."));
}

fn play_recording(app: &AppRef, file: &crate::record::RecordingFile) {
    let player = app.state.borrow().player.clone();
    let Some(player) = player else {
        toast(app, "Player is not ready yet.");
        return;
    };
    let url = format!("file://{}", file.path.display());
    match player.load(&url, None) {
        Ok(()) => {
            save_position_of_current(app);
            {
                // Recordings are files, not catalog rows: clear the selection
                // so favorite/resume act on provider content, never on these.
                let mut state = app.state.borrow_mut();
                if let Some(current) = state.current.take() {
                    state.previous = Some(current);
                }
                state.retry_count = 0;
                state.last_url = url;
                state.suppress_fav = true;
            }
            app.w.fav_btn.set_active(false);
            app.w.fav_btn.set_label("☆");
            app.state.borrow_mut().suppress_fav = false;
            app.w.spinner.set_spinning(true);
            app.w.title_label.set_text(&file.name);
            app.w.meta_label.set_text("Recording");
            app.w.now_label.set_text("");
            app.w.next_label.set_text("");
            app.w.desc_label.set_text("");
            app.w.diag_label.set_text("");
            status(app, &format!("Playing {}", file.name));
        }
        Err(e) => toast(app, &format!("Playback failed: {e}")),
    }
}

fn wire_episodes(app: &AppRef) {
    let handle = app.clone();
    app.w
        .episodes_list
        .connect_row_activated(move |_list, row| {
            let episodes = handle.state.borrow().episodes.clone();
            let position = handle
                .episode_rows
                .borrow()
                .iter()
                .position(|known| known == row);
            let Some(episode) = position.and_then(|index| episodes.get(index).cloned()) else {
                return;
            };
            play_episode(&handle, &episode);
        });
}

fn play_episode(app: &AppRef, episode: &macksie_iptv::store::EpisodeRow) {
    let playlist = app.state.borrow().playlist().cloned();
    let Some(playlist) = playlist else { return };
    let password = std::thread::spawn(move || {
        macksie_iptv::secret::lookup_secret(playlist.id)
            .unwrap_or_default()
            .unwrap_or_default()
    })
    .join()
    .unwrap_or_default();
    let url = macksie_iptv::stream_url(
        &macksie_iptv::Creds {
            base: app
                .state
                .borrow()
                .playlist()
                .map(|p| p.url.clone())
                .unwrap_or_default(),
            username: app
                .state
                .borrow()
                .playlist()
                .map(|p| p.username.clone())
                .unwrap_or_default(),
            password,
        },
        "series",
        &episode.stream_id,
        &episode.container,
    )
    .unwrap_or_default();
    if url.is_empty() {
        toast(app, "Could not build this episode's stream address.");
        return;
    }
    let player = app.state.borrow().player.clone();
    let Some(player) = player else {
        toast(app, "Player is not ready yet.");
        return;
    };
    match player.load(&url, None) {
        Ok(()) => {
            app.state.borrow_mut().last_url = url;
            app.state.borrow_mut().retry_count = 0;
            app.w.spinner.set_spinning(true);
            status(app, &format!("Loading {}…", episode.title));
        }
        Err(e) => toast(app, &format!("Playback failed: {e}")),
    }
}

/// Playlist management form (Settings section). Every control writes through
/// to the database or the Secret Service.
fn build_settings(app: &AppRef, playlist_id: i64) {
    let Some(playlist) = app.state.borrow().playlist().cloned() else {
        return;
    };
    let form = gtk::Box::new(gtk::Orientation::Vertical, 8);
    form.append(&section_label("Playlist"));

    let name_entry = gtk::Entry::new();
    name_entry.set_text(&playlist.name);
    form.append(&name_entry);
    let rename_btn = gtk::Button::with_label("Rename");
    {
        let handle = app.clone();
        rename_btn.connect_clicked(move |_| {
            let name = name_entry.text().to_string();
            match macksie_iptv::open_db().and_then(|conn| {
                macksie_iptv::store::rename_playlist(&conn, playlist_id, &name)
                    .map_err(|e| format!("{e}"))
            }) {
                Ok(()) => data::load_playlists(handle.job_tx.clone()),
                Err(e) => toast(&handle, &format!("Rename failed: {e}")),
            }
        });
    }
    form.append(&rename_btn);

    let kind_label = gtk::Label::new(Some(&format!("Type: {} · {}", playlist.kind, playlist.url)));
    kind_label.set_xalign(0.0);
    kind_label.set_wrap(true);
    kind_label.add_css_class("status-line");
    form.append(&kind_label);

    form.append(&section_label("Auto-refresh (hours, 0 = off)"));
    let hours = gtk::SpinButton::with_range(0.0, 720.0, 1.0);
    hours.set_value(playlist.refresh_hours as f64);
    {
        let handle = app.clone();
        hours.connect_value_changed(move |spin| {
            if let Ok(conn) = macksie_iptv::open_db() {
                let _ =
                    macksie_iptv::store::set_refresh_hours(&conn, playlist_id, spin.value() as i64);
            } else {
                toast(&handle, "Could not save the interval.");
            }
        });
    }
    form.append(&hours);

    let refresh_btn = gtk::Button::with_label("Refresh now");
    {
        let handle = app.clone();
        refresh_btn.connect_clicked(move |_| {
            status(&handle, "Refreshing…");
            data::refresh_playlist(handle.job_tx.clone(), playlist_id);
        });
    }
    form.append(&refresh_btn);

    let order_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let up_btn = gtk::Button::with_label("Move up");
    let down_btn = gtk::Button::with_label("Move down");
    for (button, direction) in [(&up_btn, -1), (&down_btn, 1)] {
        let handle = app.clone();
        button.connect_clicked(move |_| {
            let moved = macksie_iptv::open_db()
                .map(|conn| {
                    macksie_iptv::store::move_playlist(&conn, playlist_id, direction)
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            if moved {
                data::load_playlists(handle.job_tx.clone());
            }
        });
    }
    order_row.append(&up_btn);
    order_row.append(&down_btn);
    form.append(&order_row);

    let remove_btn = gtk::Button::with_label("Remove playlist");
    {
        let handle = app.clone();
        let armed = std::rc::Rc::new(std::cell::Cell::new(false));
        remove_btn.connect_clicked(move |button| {
            if !armed.get() {
                armed.set(true);
                button.set_label("Click again to confirm removal");
                return;
            }
            let removed = macksie_iptv::open_db()
                .map(|conn| macksie_iptv::store::delete_playlist(&conn, playlist_id).is_ok())
                .unwrap_or(false);
            if removed {
                let _ = macksie_iptv::secret::clear_secret(playlist_id);
                stop_playback(&handle);
                handle.state.borrow_mut().playlist_id = None;
                handle.state.borrow_mut().current = None;
                data::load_playlists(handle.job_tx.clone());
            } else {
                toast(&handle, "Removal failed.");
            }
        });
    }
    form.append(&remove_btn);

    let dir = macksie_iptv::data_dir();
    let info = gtk::Label::new(Some(&format!("Data: {}", dir.display())));
    info.set_xalign(0.0);
    info.set_wrap(true);
    info.add_css_class("diag-line");
    form.append(&info);

    app.w.middle_box.append(&form);
}

/// Add-playlist dialog: M3U URL, local M3U file, or Xtream login.
/// Network work runs on background threads; the dialog only collects input.
fn show_add_dialog(app: &AppRef) {
    let dialog = gtk::Dialog::with_buttons(
        Some("Add playlist"),
        Some(&app.w.window),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Add", gtk::ResponseType::Ok),
        ],
    );
    let content = dialog.content_area();
    content.set_spacing(6);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);

    let name_entry = gtk::Entry::new();
    name_entry.set_placeholder_text(Some("Playlist name"));
    content.append(&name_entry);

    let kind_drop = gtk::DropDown::from_strings(&["M3U URL", "M3U file", "Xtream login"]);
    content.append(&kind_drop);

    let url_entry = gtk::Entry::new();
    url_entry.set_placeholder_text(Some("https://…/playlist.m3u or /path/to/list.m3u"));
    content.append(&url_entry);

    let epg_entry = gtk::Entry::new();
    epg_entry.set_placeholder_text(Some("Optional XMLTV guide URL"));
    content.append(&epg_entry);

    let server_entry = gtk::Entry::new();
    server_entry.set_placeholder_text(Some("Xtream server URL"));
    server_entry.set_visible(false);
    content.append(&server_entry);

    let user_entry = gtk::Entry::new();
    user_entry.set_placeholder_text(Some("Xtream username"));
    user_entry.set_visible(false);
    content.append(&user_entry);

    let pass_entry = gtk::PasswordEntry::new();
    pass_entry.set_placeholder_text(Some("Xtream password"));
    pass_entry.set_visible(false);
    content.append(&pass_entry);

    kind_drop.connect_selected_notify({
        let url_entry = url_entry.clone();
        let epg_entry = epg_entry.clone();
        let server_entry = server_entry.clone();
        let user_entry = user_entry.clone();
        let pass_entry = pass_entry.clone();
        move |drop| {
            let selected = drop.selected();
            let xtream = selected == 2;
            url_entry.set_visible(!xtream);
            epg_entry.set_visible(selected == 0);
            server_entry.set_visible(xtream);
            user_entry.set_visible(xtream);
            pass_entry.set_visible(xtream);
        }
    });

    let handle = app.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Ok {
            let name = name_entry.text().to_string();
            if name.trim().is_empty() {
                toast(&handle, "Give the playlist a name.");
                return;
            }
            match kind_drop.selected() {
                0 => {
                    let url = url_entry.text().to_string();
                    if url.trim().is_empty() {
                        toast(&handle, "Enter the M3U URL.");
                        return;
                    }
                    let epg = {
                        let text = epg_entry.text().to_string();
                        if text.trim().is_empty() {
                            None
                        } else {
                            Some(text)
                        }
                    };
                    status(&handle, &format!("Importing {name}…"));
                    data::import_m3u_url(handle.job_tx.clone(), name, url, epg);
                }
                1 => {
                    let path = url_entry.text().to_string();
                    if path.trim().is_empty() {
                        toast(&handle, "Enter the file path.");
                        return;
                    }
                    status(&handle, &format!("Importing {name}…"));
                    data::import_m3u_file(handle.job_tx.clone(), name, path);
                }
                _ => {
                    let server = server_entry.text().to_string();
                    let username = user_entry.text().to_string();
                    let password = pass_entry.text().to_string();
                    if server.trim().is_empty() || username.trim().is_empty() {
                        toast(&handle, "Enter the server, username and password.");
                        return;
                    }
                    status(&handle, &format!("Logging in to {name}…"));
                    data::import_xtream(handle.job_tx.clone(), name, server, username, password);
                }
            }
        }
        dialog.close();
    });
    dialog.present();
}

/// Hour-aligned unix time at or before `moment`.
fn floor_hour(moment: i64) -> i64 {
    moment - moment.rem_euclid(3600)
}

fn wire_guide(
    app: &AppRef,
    back: &gtk::Button,
    now_btn: &gtk::Button,
    fwd: &gtk::Button,
    fetch: &gtk::Button,
) {
    back.connect_clicked({
        let handle = app.clone();
        move |_| {
            let mut state = handle.state.borrow_mut();
            if state.guide_from == 0 {
                state.guide_from = floor_hour(data::unix_now());
            }
            state.guide_from -= 3 * 3600;
            drop(state);
            reload_guide_spans(&handle);
        }
    });
    now_btn.connect_clicked({
        let handle = app.clone();
        move |_| {
            handle.state.borrow_mut().guide_from = floor_hour(data::unix_now());
            reload_guide_spans(&handle);
        }
    });
    fwd.connect_clicked({
        let handle = app.clone();
        move |_| {
            let mut state = handle.state.borrow_mut();
            if state.guide_from == 0 {
                state.guide_from = floor_hour(data::unix_now());
            }
            state.guide_from += 3 * 3600;
            drop(state);
            reload_guide_spans(&handle);
        }
    });
    fetch.connect_clicked({
        let handle = app.clone();
        move |_| {
            let Some(id) = handle.state.borrow().playlist_id else {
                toast(&handle, "Add a playlist first.");
                return;
            };
            status(
                &handle,
                "Downloading programme guide… (this can take a minute)",
            );
            data::fetch_guide(handle.job_tx.clone(), id);
        }
    });
}

/// Queue one windowed guide lookup for freshly built rows (single query for
/// the whole visible set, not one per row).
fn request_row_epg(app: &AppRef, ids: &[i64]) {
    if ids.is_empty() {
        return;
    }
    data::load_row_epg(app.job_tx.clone(), ids.to_vec());
}

/// Fill TiviMate-style row subtitles from stored programmes.
fn render_row_epg(app: &AppRef, spans: &[macksie_iptv::store::EpgSpan]) {
    let now = data::unix_now();
    let mut by_channel: std::collections::HashMap<i64, Vec<&macksie_iptv::store::EpgSpan>> =
        std::collections::HashMap::new();
    for span in spans {
        by_channel.entry(span.content_id).or_default().push(span);
    }
    let labels = app.row_epg.borrow();
    for (content_id, list) in &by_channel {
        let Some(label) = labels.get(content_id) else {
            continue;
        };
        let mut ordered: Vec<&&macksie_iptv::store::EpgSpan> = list.iter().collect();
        ordered.sort_by_key(|span| span.start);
        let current = ordered
            .iter()
            .find(|span| span.start <= now && now < span.stop)
            .map(|span| span.title.clone());
        let upcoming = ordered
            .iter()
            .find(|span| span.start > now)
            .map(|span| span.title.clone());
        let text = match (current, upcoming) {
            (Some(cur), Some(next)) => format!("{cur} › {next}"),
            (Some(cur), None) => cur,
            (None, Some(next)) => format!("Next: {next}"),
            (None, None) => String::new(),
        };
        label.set_text(&text);
    }
}

/// Re-query stored programmes for the channels currently loaded in the middle
/// column. The timeline follows those rows (cap 200). Coalesced through one
/// idle callback so a burst of category arrivals renders once, not 200 times.
fn reload_guide_spans(app: &AppRef) {
    if app.state.borrow().section != Section::Guide {
        return;
    }
    if *app.guide_queued.borrow() {
        return;
    }
    *app.guide_queued.borrow_mut() = true;
    let handle = app.clone();
    glib::idle_add_local_once(move || {
        *handle.guide_queued.borrow_mut() = false;
        if handle.state.borrow().section != Section::Guide {
            return;
        }
        let from = {
            let mut state = handle.state.borrow_mut();
            if state.guide_from == 0 {
                state.guide_from = floor_hour(data::unix_now());
            }
            state.guide_from
        };
        let mut ids: Vec<i64> = handle
            .state
            .borrow()
            .display_order
            .iter()
            .take(200)
            .copied()
            .collect();
        ids.retain(|id| {
            handle
                .state
                .borrow()
                .by_id
                .get(id)
                .is_some_and(|row| row.kind == "live")
        });
        if ids.is_empty() {
            render_guide(&handle, from, &[]);
            return;
        }
        status(&handle, "Loading timeline…");
        data::load_guide_spans(handle.job_tx.clone(), ids, from, GUIDE_HOURS);
    });
}

fn clear_box(node: &gtk::Box) {
    let mut child = node.first_child();
    while let Some(next) = child {
        child = next.next_sibling();
        node.remove(&next);
    }
}

/// Minutes from `from`, clamped to the visible window.
fn guide_x(moment: i64, from: i64) -> f64 {
    ((moment - from).clamp(0, GUIDE_HOURS * 3600) as f64 / 60.0) * GUIDE_PPM
}

fn rel_time(moment: i64, now: i64) -> String {
    let delta = moment - now;
    if delta <= 0 {
        let ago = (-delta) / 60;
        if ago < 1 {
            "just now".into()
        } else {
            format!("{ago} min ago")
        }
    } else if delta < 3600 {
        format!("in {} min", delta / 60)
    } else {
        format!("in {}h {}m", delta / 3600, (delta % 3600) / 60)
    }
}

/// Render the timeline grid for the loaded channels and spans.
fn render_guide(app: &AppRef, from: i64, spans: &[macksie_iptv::store::EpgSpan]) {
    clear_box(&app.w.guide_rows_box);
    let header = &app.w.guide_header_fixed;
    let mut child = header.first_child();
    while let Some(next) = child {
        child = next.next_sibling();
        header.remove(&next);
    }
    let now = data::unix_now();
    for hour in 0..=GUIDE_HOURS {
        let tick = gtk::Label::new(Some(&format!("+{hour}h")));
        tick.add_css_class("diag-line");
        header.put(&tick, (hour * 60) as f64 * GUIDE_PPM, 2.0);
    }
    let now_x = guide_x(now, from);
    if now >= from && now < from + GUIDE_HOURS * 3600 {
        let marker = gtk::Label::new(Some("▼ now"));
        marker.add_css_class("guide-now");
        header.put(&marker, (now_x - 12.0).max(0.0), 2.0);
    }
    let mut by_channel: std::collections::HashMap<i64, Vec<&macksie_iptv::store::EpgSpan>> =
        std::collections::HashMap::new();
    for span in spans {
        by_channel.entry(span.content_id).or_default().push(span);
    }
    let order: Vec<i64> = app.state.borrow().display_order.clone();
    let mut shown = 0;
    for content_id in order.into_iter().take(200) {
        let row = app.state.borrow().by_id.get(&content_id).cloned();
        let Some(row) = row else { continue };
        if row.kind != "live" {
            continue;
        }
        shown += 1;
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let name_cell = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        name_cell.set_size_request(160, 34);
        name_cell.append(&logo_picture(app, &row.logo, true));
        let name = gtk::Label::new(Some(&row.title));
        name.set_xalign(0.0);
        name.set_hexpand(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name_cell.append(&name);
        line.append(&name_cell);
        let track = gtk::Fixed::new();
        track.set_size_request(GUIDE_WIDTH, 34);
        if let Some(list) = by_channel.get(&content_id) {
            for span in list {
                let x = guide_x(span.start.max(from), from);
                let w = guide_x(span.stop, from) - x;
                if w < 4.0 {
                    continue;
                }
                let button = gtk::Button::with_label(&span.title);
                button.set_size_request(w.max(28.0) as i32, 30);
                if span.start <= now && now < span.stop {
                    button.add_css_class("guide-live");
                }
                button.set_tooltip_text(Some(&format!(
                    "{}\n{} – {} ({} min)\n{}",
                    span.title,
                    rel_time(span.start, now),
                    rel_time(span.stop, now),
                    (span.stop - span.start).max(0) / 60,
                    span.desc
                )));
                if span.stop <= now {
                    button.set_opacity(0.5);
                }
                let handle = app.clone();
                let channel = row.clone();
                let span = (*span).clone();
                button.connect_clicked(move |_| {
                    guide_program_selected(&handle, &channel, &span);
                });
                track.put(&button, x, 2.0);
            }
        } else {
            let none = gtk::Label::new(Some("No guide data"));
            none.add_css_class("diag-line");
            track.put(&none, 4.0, 8.0);
        }
        if now >= from && now < from + GUIDE_HOURS * 3600 {
            let line_marker = gtk::Separator::new(gtk::Orientation::Vertical);
            line_marker.set_size_request(2, 34);
            track.put(&line_marker, now_x, 0.0);
        }
        line.append(&track);
        app.w.guide_rows_box.append(&line);
    }
    if shown == 0 {
        let hint = gtk::Label::new(Some(
            "No channels loaded — expand a category on the left, or search.",
        ));
        hint.add_css_class("empty-label");
        app.w.guide_rows_box.append(&hint);
    }
    let info = app.state.borrow().guide_info.clone();
    if !info.is_empty() {
        app.w.guide_info_label.set_text(&info);
    }
    status(app, &format!("Guide: {shown} channels."));
}

/// A timeline programme was clicked: show details, and play immediately when
/// the programme is airing right now.
fn guide_program_selected(
    app: &AppRef,
    channel: &macksie_iptv::store::ChannelRow,
    span: &macksie_iptv::store::EpgSpan,
) {
    let now = data::unix_now();
    let live = span.start <= now && now < span.stop;
    let detail = if live {
        (span.title.clone(), String::new(), span.desc.clone())
    } else {
        (
            format!("{} ({})", span.title, rel_time(span.start, now)),
            String::new(),
            span.desc.clone(),
        )
    };
    select_channel(app, channel.clone(), live, Some(detail));
}
