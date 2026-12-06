//! libmpv playback rendered into GTK's own GL surface (GtkGLArea) through
//! mpv's render API. There is no X11 window id and no mpv window on any
//! backend: with `vo=libmpv` mpv never opens a window of its own, so video
//! can only ever appear inside the app.
//!
//! The mpv core is created at startup; its GL render context is created on
//! the first frame (a GL context is current there). When mpv has a new
//! frame it sets a flag; a 10 ms main-loop poller turns that into
//! `queue_render`, which drives `Player::render_frame`.

use libmpv2::events::Event;
use libmpv2::render::{OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType};
use libmpv2::Mpv;
use std::ffi::{c_void, CString};
use std::os::raw::c_char;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};

#[derive(Debug)]
pub enum PlayerMsg {
    FileLoaded,
    /// reason is the raw mpv end-file code; `is_error` only for ERROR.
    Ended {
        reason: u32,
        is_error: bool,
    },
    Fatal(String),
}

/// mpv `mpv_end_file_reason` values (plain `c_uint` in the sys bindings).
const END_ERROR: u32 = 4;
const END_REDIRECT: u32 = 5;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetProcAddress(procname: *const c_char) -> *mut c_void;
}

fn get_proc_address(_ctx: &(), name: &str) -> *mut c_void {
    let Ok(cname) = CString::new(name) else {
        return std::ptr::null_mut();
    };
    unsafe { eglGetProcAddress(cname.as_ptr()) }
}

pub struct Player {
    mpv: &'static Mpv,
    render: std::cell::RefCell<Option<RenderContext<'static>>>,
    redraw: Arc<AtomicBool>,
}

impl Player {
    pub fn new(tx: mpsc::Sender<PlayerMsg>) -> Result<Self, String> {
        let mpv = Mpv::with_initializer(|init| {
            init.set_property("vo", "libmpv")?;
            init.set_property("hwdec", "auto-safe")?;
            init.set_property("keep-open", "no")?;
            init.set_property("msg-level", "all=warn")?;
            Ok(())
        })
        .map_err(|e| format!("mpv init: {e}"))?;
        mpv.disable_deprecated_events()
            .map_err(|e| format!("mpv events: {e}"))?;
        // The render context borrows the core, and both live as long as the
        // app, so the core is intentionally never freed (one per process).
        let mpv: &'static Mpv = Box::leak(Box::new(mpv));
        let player = Self {
            mpv,
            render: std::cell::RefCell::new(None),
            redraw: Arc::new(AtomicBool::new(false)),
        };
        let events = player.mpv;
        std::thread::spawn(move || loop {
            match events.wait_event(1.0) {
                Some(Ok(Event::FileLoaded)) => {
                    let _ = tx.send(PlayerMsg::FileLoaded);
                }
                Some(Ok(Event::EndFile(reason))) => {
                    if reason == END_REDIRECT {
                        continue;
                    }
                    let _ = tx.send(PlayerMsg::Ended {
                        reason,
                        is_error: reason == END_ERROR,
                    });
                }
                Some(Ok(Event::Shutdown)) => break,
                Some(Ok(_)) => {}
                Some(Err(e)) => {
                    let _ = tx.send(PlayerMsg::Fatal(format!("mpv event: {e}")));
                    break;
                }
                None => {}
            }
        });
        Ok(player)
    }

    /// Create the GL render context. Must run with a GL context current
    /// (called from the GtkGLArea render handler); afterwards frames render.
    pub fn init_render(&self) -> Result<(), String> {
        if self.render.borrow().is_some() {
            return Ok(());
        }
        let mut ctx = self
            .mpv
            .create_render_context(vec![
                RenderParam::ApiType(RenderParamApiType::OpenGl),
                RenderParam::InitParams(OpenGLInitParams {
                    get_proc_address,
                    ctx: (),
                }),
            ])
            .map_err(|e| format!("mpv render context: {e}"))?;
        let flag = Arc::clone(&self.redraw);
        ctx.set_update_callback(move || {
            flag.store(true, Ordering::SeqCst);
        });
        *self.render.borrow_mut() = Some(ctx);
        Ok(())
    }

    /// Render one frame into the currently bound framebuffer.
    /// Call from the GtkGLArea render handler with the surface size in px.
    pub fn render_frame(&self, width: i32, height: i32) -> Result<(), String> {
        let render = self.render.borrow();
        let Some(ctx) = render.as_ref() else {
            return Err("renderer not ready".into());
        };
        ctx.render::<()>(0, width, height, true)
            .map_err(|e| format!("mpv render: {e}"))
    }

    /// True when mpv flagged a new frame since the last call.
    pub fn take_redraw(&self) -> bool {
        self.redraw.swap(false, Ordering::SeqCst)
    }

    /// Play `url`, optionally resuming at `start_secs`. Falls back to a
    /// plain load if the player rejects the start option.
    pub fn load(&self, url: &str, start_secs: Option<f64>) -> Result<(), String> {
        if let Some(start) = start_secs {
            let opt = format!("start={start:.0}");
            if self
                .mpv
                .command("loadfile", &[url, "replace", opt.as_str()])
                .is_ok()
            {
                return Ok(());
            }
        }
        self.mpv
            .command("loadfile", &[url, "replace"])
            .map_err(|e| format!("mpv loadfile: {e}"))
    }

    pub fn stop(&self) {
        let _ = self.mpv.command("stop", &[]);
    }

    /// True when no file is loaded (fresh player or after Stop).
    pub fn is_idle(&self) -> bool {
        self.mpv.get_property::<bool>("idle-active").unwrap_or(true)
    }

    /// Returns the new paused state.
    pub fn toggle_pause(&self) -> bool {
        let paused = self.mpv.get_property::<bool>("pause").unwrap_or(false);
        let _ = self.mpv.set_property("pause", !paused);
        !paused
    }

    pub fn volume(&self) -> f64 {
        self.mpv.get_property::<f64>("volume").unwrap_or(100.0)
    }

    pub fn set_volume(&self, value: f64) {
        let _ = self.mpv.set_property("volume", value.clamp(0.0, 100.0));
    }

    pub fn muted(&self) -> bool {
        self.mpv.get_property::<bool>("mute").unwrap_or(false)
    }

    pub fn set_muted(&self, muted: bool) {
        let _ = self.mpv.set_property("mute", muted);
    }

    /// Cycle 16:9 / 4:3 / 2.35:1 / auto. Returns the new label.
    pub fn cycle_aspect(&self) -> String {
        const ORDER: &[&str] = &["-1", "16:9", "4:3", "2.35:1"];
        const LABELS: &[&str] = &["Auto", "16:9", "4:3", "2.35:1"];
        let current = self
            .mpv
            .get_property::<String>("video-aspect-override")
            .unwrap_or_else(|_| "-1".into());
        let index = ORDER.iter().position(|item| *item == current).unwrap_or(0);
        let next = (index + 1) % ORDER.len();
        let _ = self.mpv.set_property("video-aspect-override", ORDER[next]);
        LABELS[next].into()
    }

    /// Cycle audio track. Returns the new track id (`-1` = none).
    pub fn cycle_audio(&self) -> i64 {
        let _ = self.mpv.command("cycle", &["audio"]);
        self.mpv.get_property::<i64>("aid").unwrap_or(-1)
    }

    /// Cycle subtitle track. Returns the new track id (`-1` = none).
    pub fn cycle_sub(&self) -> i64 {
        let _ = self.mpv.command("cycle", &["sub"]);
        self.mpv.get_property::<i64>("sid").unwrap_or(-1)
    }

    /// One-line diagnostics: resolution + codecs + playback state.
    pub fn diagnostics(&self) -> String {
        let width = self.mpv.get_property::<i64>("dwidth").unwrap_or(0);
        let height = self.mpv.get_property::<i64>("dheight").unwrap_or(0);
        let vcodec = self
            .mpv
            .get_property::<String>("video-codec")
            .unwrap_or_else(|_| "-".into());
        let acodec = self
            .mpv
            .get_property::<String>("audio-codec")
            .unwrap_or_else(|_| "-".into());
        if width > 0 && height > 0 {
            format!("{width}x{height} {vcodec} / {acodec}")
        } else if vcodec != "-" {
            format!("{vcodec} / {acodec}")
        } else {
            "audio / no video signal".into()
        }
    }

    pub fn time_pos(&self) -> Option<f64> {
        self.mpv.get_property::<f64>("time-pos").ok()
    }

    pub fn duration(&self) -> Option<f64> {
        self.mpv.get_property::<f64>("duration").ok()
    }
}
