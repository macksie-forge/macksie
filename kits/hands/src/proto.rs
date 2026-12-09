//! The Hands wire protocol (DESIGN §3) — an original protocol,
//! written from public concepts only; nothing here copies
//! Deskflow's protocol bytes.
//!
//! Frame body layout (all integers little-endian):
//!   byte 0      : tag (see the table in `Frame::tag`)
//!   bytes 1..   : fields, in the order listed per variant below
//!
//! Field encodings:
//!   string      : u16 length + UTF-8 bytes
//!   opt-string  : u8 present (0/1) + string when present
//!   byte-string : u32 length + raw bytes (ECDH points, clip data)
//!   b64-string  : encoded as `string` (SPKI, nonces, signatures
//!                 travel as base64 text, the Core's own shapes)
//!   u32 / i32   : 4 bytes LE; u16: 2 bytes LE; f32: IEEE bits LE
//!   bool        : u8 (0/1)
//!
//! On the wire before the handshake completes, a frame is
//! `u32 LE length + body`. After the handshake, transport.rs
//! seals the same body with ChaCha20-Poly1305 and sends
//! `u32 LE length + sealed bytes`.
//!
//! Variants and fields:
//!   Hello    { name: string, device_id: opt-string,
//!              spki: string, nonce: string, ecdh_pub: string }
//!              — ecdh_pub is base64 of the raw 65-byte point.
//!   HelloSig { signature: string }
//!   Geometry { w: u32, h: u32 }
//!   Enter    { x: i32, y: i32 }   (target-screen logical coords)
//!   Leave    {}
//!   Motion   { x: i32, y: i32 }   (absolute, screen logical coords)
//!   Button   { code: u32, down: bool }
//!   Axis     { axis: u8, discrete: i32, continuous: f32 }
//!   Key      { evdev_code: u32, keysym: u32, down: bool }
//!   ClipOffer{ mime: string, len: u32 }
//!   ClipData { bytes: byte-string }
//!   DeskflowAttestation { device_id: string, fp_hex: string,
//!              signature: string }  (INTEGRATION §4.1/§4.5.2)
//!   Ping {} · Pong {} · Bye {}

use base64::{Engine as _, engine::general_purpose::STANDARD};

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    Hello {
        name: String,
        device_id: Option<String>,
        spki: String,
        nonce: String,
        ecdh_pub: String,
    },
    HelloSig {
        signature: String,
    },
    Geometry {
        w: u32,
        h: u32,
    },
    Enter {
        x: i32,
        y: i32,
    },
    Leave,
    Motion {
        x: i32,
        y: i32,
    },
    Button {
        code: u32,
        down: bool,
    },
    Axis {
        axis: u8,
        discrete: i32,
        continuous: f32,
    },
    Key {
        evdev_code: u32,
        keysym: u32,
        down: bool,
    },
    ClipOffer {
        mime: String,
        len: u32,
    },
    ClipData {
        bytes: Vec<u8>,
    },
    DeskflowAttestation {
        device_id: String,
        fp_hex: String,
        signature: String,
    },
    Ping,
    Pong,
    Bye,
}

impl Frame {
    fn tag(&self) -> u8 {
        match self {
            Frame::Hello { .. } => 1,
            Frame::HelloSig { .. } => 2,
            Frame::Geometry { .. } => 3,
            Frame::Enter { .. } => 4,
            Frame::Leave => 5,
            Frame::Motion { .. } => 6,
            Frame::Button { .. } => 7,
            Frame::Axis { .. } => 8,
            Frame::Key { .. } => 9,
            Frame::ClipOffer { .. } => 10,
            Frame::ClipData { .. } => 11,
            Frame::DeskflowAttestation { .. } => 15,
            Frame::Ping => 12,
            Frame::Pong => 13,
            Frame::Bye => 14,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![self.tag()];
        match self {
            Frame::Hello { name, device_id, spki, nonce, ecdh_pub } => {
                put_str(&mut out, name);
                match device_id {
                    Some(d) => {
                        out.push(1);
                        put_str(&mut out, d);
                    }
                    None => out.push(0),
                }
                put_str(&mut out, spki);
                put_str(&mut out, nonce);
                put_str(&mut out, ecdh_pub);
            }
            Frame::HelloSig { signature } => put_str(&mut out, signature),
            Frame::Geometry { w, h } => {
                out.extend_from_slice(&w.to_le_bytes());
                out.extend_from_slice(&h.to_le_bytes());
            }
            Frame::Enter { x, y } | Frame::Motion { x, y } => {
                out.extend_from_slice(&x.to_le_bytes());
                out.extend_from_slice(&y.to_le_bytes());
            }
            Frame::Leave | Frame::Ping | Frame::Pong | Frame::Bye => {}
            Frame::Button { code, down } => {
                out.extend_from_slice(&code.to_le_bytes());
                out.push(*down as u8);
            }
            Frame::Axis { axis, discrete, continuous } => {
                out.push(*axis);
                out.extend_from_slice(&discrete.to_le_bytes());
                out.extend_from_slice(&continuous.to_bits().to_le_bytes());
            }
            Frame::Key { evdev_code, keysym, down } => {
                out.extend_from_slice(&evdev_code.to_le_bytes());
                out.extend_from_slice(&keysym.to_le_bytes());
                out.push(*down as u8);
            }
            Frame::ClipOffer { mime, len } => {
                put_str(&mut out, mime);
                out.extend_from_slice(&len.to_le_bytes());
            }
            Frame::ClipData { bytes } => {
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(bytes);
            }
            Frame::DeskflowAttestation { device_id, fp_hex, signature } => {
                put_str(&mut out, device_id);
                put_str(&mut out, fp_hex);
                put_str(&mut out, signature);
            }
        }
        out
    }

    pub fn decode(body: &[u8]) -> Result<Frame, String> {
        let mut r = Reader { buf: body, pos: 0 };
        let tag = r.u8()?;
        let frame = match tag {
            1 => Frame::Hello {
                name: r.string()?,
                device_id: if r.u8()? == 1 { Some(r.string()?) } else { None },
                spki: r.string()?,
                nonce: r.string()?,
                ecdh_pub: r.string()?,
            },
            2 => Frame::HelloSig { signature: r.string()? },
            3 => Frame::Geometry { w: r.u32()?, h: r.u32()? },
            4 => Frame::Enter { x: r.i32()?, y: r.i32()? },
            5 => Frame::Leave,
            6 => Frame::Motion { x: r.i32()?, y: r.i32()? },
            7 => Frame::Button { code: r.u32()?, down: r.u8()? != 0 },
            8 => Frame::Axis {
                axis: r.u8()?,
                discrete: r.i32()?,
                continuous: f32::from_bits(r.u32()?),
            },
            9 => Frame::Key {
                evdev_code: r.u32()?,
                keysym: r.u32()?,
                down: r.u8()? != 0,
            },
            10 => Frame::ClipOffer { mime: r.string()?, len: r.u32()? },
            11 => {
                let n = r.u32()? as usize;
                Frame::ClipData { bytes: r.take(n)?.to_vec() }
            }
            15 => Frame::DeskflowAttestation {
                device_id: r.string()?,
                fp_hex: r.string()?,
                signature: r.string()?,
            },
            12 => Frame::Ping,
            13 => Frame::Pong,
            14 => Frame::Bye,
            other => return Err(format!("That Hands message does not read true (tag {other}).")),
        };
        if r.pos != body.len() {
            return Err("That Hands message has extra bytes at the end.".to_string());
        }
        Ok(frame)
    }

    /// Length-prefixed framing for the plaintext handshake phase.
    pub fn encode_framed(&self) -> Vec<u8> {
        let body = self.encode();
        let mut out = Vec::with_capacity(4 + body.len());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u16).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.buf.len() {
            return Err("That Hands message ends too soon.".to_string());
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.u16()? as usize;
        let bytes = self.take(n)?;
        String::from_utf8(bytes.to_vec())
            .map_err(|_| "That Hands message has words that do not read true.".to_string())
    }
}

/// Base64 helpers shared with the transport (standard alphabet,
/// the Core's shapes).
pub fn b64_encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    crate::keys::decode_b64_lenient(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_frames() -> Vec<Frame> {
        vec![
            Frame::Hello {
                name: "megadesk".into(),
                device_id: Some("dev-9".into()),
                spki: "MFkw".into(),
                nonce: "AAEC".into(),
                ecdh_pub: "BP==".into(),
            },
            Frame::Hello {
                name: "tinydesk".into(),
                device_id: None,
                spki: "MFkw".into(),
                nonce: "AAEC".into(),
                ecdh_pub: "BP==".into(),
            },
            Frame::HelloSig { signature: "MEUC".into() },
            Frame::Geometry { w: 1600, h: 900 },
            Frame::Enter { x: 0, y: 450 },
            Frame::Leave,
            Frame::Motion { x: -3, y: 899 },
            Frame::Button { code: 272, down: true },
            Frame::Axis { axis: 1, discrete: -1, continuous: -1.5 },
            Frame::Key { evdev_code: 30, keysym: 97, down: true },
            Frame::ClipOffer { mime: "text/plain".into(), len: 5 },
            Frame::ClipData { bytes: b"hello".to_vec() },
            Frame::DeskflowAttestation {
                device_id: "dev-abc".into(),
                fp_hex: "d564".into(),
                signature: "MEUC".into(),
            },
            Frame::Ping,
            Frame::Pong,
            Frame::Bye,
        ]
    }

    #[test]
    fn every_frame_round_trips() {
        for f in all_frames() {
            let back = Frame::decode(&f.encode()).expect("decode");
            assert_eq!(f, back, "round trip failed for {f:?}");
        }
    }

    #[test]
    fn framed_form_is_length_prefixed() {
        let f = Frame::Ping;
        let framed = f.encode_framed();
        let len = u32::from_le_bytes(framed[..4].try_into().unwrap()) as usize;
        assert_eq!(len, framed.len() - 4);
        assert_eq!(Frame::decode(&framed[4..]).unwrap(), f);
    }

    #[test]
    fn junk_is_refused() {
        assert!(Frame::decode(&[]).is_err());
        assert!(Frame::decode(&[99]).is_err());
        assert!(Frame::decode(&[3, 1, 0]).is_err()); // truncated Geometry
        let mut body = Frame::Ping.encode();
        body.push(0);
        assert!(Frame::decode(&body).is_err()); // trailing bytes
    }
}
