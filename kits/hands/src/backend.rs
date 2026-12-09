//! Screen backend traits (DESIGN §4) — traits only in this
//! lane. Later lanes implement them: InputCapture portal +
//! libei and RemoteDesktop portal + libei on Wayland, x11rb
//! (XI2 grab / XTest) on X11.
//!
//! The traits use async fns in traits; implementations are
//! used as concrete types / generics, not trait objects.

use crate::proto::Frame;
use tokio::sync::mpsc;

/// One input event travelling host → guest. The same shape as
/// the wire frames it converts to and from (see proto.rs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    Motion { x: i32, y: i32 },
    Button { code: u32, down: bool },
    Axis { axis: u8, discrete: i32, continuous: f32 },
    /// evdev keycode end-to-end (X11 backends add 8 on their
    /// side); keysym rides along for backends that prefer it.
    Key { evdev_code: u32, keysym: u32, down: bool },
}

impl From<InputEvent> for Frame {
    fn from(e: InputEvent) -> Frame {
        match e {
            InputEvent::Motion { x, y } => Frame::Motion { x, y },
            InputEvent::Button { code, down } => Frame::Button { code, down },
            InputEvent::Axis { axis, discrete, continuous } => {
                Frame::Axis { axis, discrete, continuous }
            }
            InputEvent::Key { evdev_code, keysym, down } => {
                Frame::Key { evdev_code, keysym, down }
            }
        }
    }
}

impl TryFrom<&Frame> for InputEvent {
    type Error = String;
    fn try_from(f: &Frame) -> Result<Self, String> {
        Ok(match *f {
            Frame::Motion { x, y } => InputEvent::Motion { x, y },
            Frame::Button { code, down } => InputEvent::Button { code, down },
            Frame::Axis { axis, discrete, continuous } => {
                InputEvent::Axis { axis, discrete, continuous }
            }
            Frame::Key { evdev_code, keysym, down } => {
                InputEvent::Key { evdev_code, keysym, down }
            }
            _ => return Err("That frame is not an input event.".to_string()),
        })
    }
}

/// Which edge of the host screen the pointer crossed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossEdge {
    Left,
    Right,
}

/// Events a capture backend reports to the service.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureEvent {
    /// The pointer hit a barrier edge. `pos` is the activation
    /// position in host logical coords and may sit past the
    /// edge — the engine clamps it (DESIGN §7.4).
    Activated { edge: CrossEdge, pos: (i32, i32) },
    /// Physical input while capture is active.
    Input(InputEvent),
    /// Capture ended normally (return crossing, user stop).
    Deactivated,
    /// Capture failed; the service must release at once
    /// (DESIGN §7.1). The string says what happened, in plain
    /// words.
    Failed(String),
}

/// The host side: watches the physical keyboard and mouse and
/// hands their events over while the pointer is crossed.
pub trait CaptureBackend: Send {
    /// Starts capture, reporting events on `events` until
    /// stopped. `restore_token` is the opaque portal token from
    /// config (None on first start); a backend that rotates it
    /// reports the new one through `CaptureEvent` handling in
    /// its own lane — v1 trait keeps tokens in the service.
    async fn start(
        &mut self,
        restore_token: Option<String>,
        events: mpsc::Sender<CaptureEvent>,
    ) -> Result<(), String>;

    /// Stops capture and gives the local desktop its input
    /// back.
    async fn stop(&mut self) -> Result<(), String>;

    /// Emergency release: Release + Disable, synchronously,
    /// first and questions later (DESIGN §7.1). Called on
    /// disconnect, EI error, or dead-man trip.
    async fn release(&mut self) -> Result<(), String>;
}

/// The guest side: puts the host's input into this machine's
/// desktop.
pub trait InjectBackend: Send {
    /// Applies one input event to the local desktop.
    async fn apply(&mut self, event: InputEvent) -> Result<(), String>;

    /// Sets this machine's clipboard text (DESIGN §6).
    async fn set_clipboard_text(&mut self, text: String) -> Result<(), String>;

    /// This machine's whole logical desktop size, (w, h).
    async fn desktop_size(&mut self) -> Result<(u32, u32), String>;
}
