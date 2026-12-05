//! Meet's photo privacy (founder rule, 2026-11-30): until a
//! pair has exchanged [`MEET_PHOTO_THRESHOLD`] Talk messages,
//! a member's Meet photo is served ONLY as a mosaicked
//! derivative made here, on the server. The sharp original
//! never leaves the Core for that viewer before the threshold
//! — a client-side blur over sharp bytes is not privacy, and
//! this module is the fix for the road that did exactly that.
//!
//! The threshold's inputs are the pair's own Talk thread: the
//! standing messages between the two members in
//! `crate::messages`, counted by
//! [`crate::messages::MessageStore::exchanged_between`] — the
//! same count a client would have to make from the thread it
//! can read, now made by the server before it decides which
//! bytes to serve.
//!
//! The mosaic itself reuses the tree's image pipeline: the
//! `image` crate the EXIF strip (`crate::library`) and the
//! house's first look (`crate::photoscreen`) already decode
//! with. A derivative is a real mosaic — the frame is cut into
//! blocks and every block is flattened to its own average
//! colour — not a re-encode of the sharp frame, and not a
//! blur a client could undo: the sharp pixels are simply not
//! in the answer. Derivatives are cached in memory, keyed by
//! the original bytes' SHA-256, so a standing photo is
//! mosaicked once, not per request.

use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

/// The sustained-texting threshold (founder rule, 2026-11-30):
/// 33 messages exchanged in the pair's Talk thread before a
/// member's photo may be served sharp to the other member.
pub const MEET_PHOTO_THRESHOLD: usize = 33;

/// The mosaic's block size, in pixels of the WORK image (the
/// decoded photo scaled so its long side is at most
/// [`MOSAIC_LONG_SIDE`]). Sixteen-pixel blocks at that scale
/// leave a face's presence — a person stands here — and take
/// its features: that is the ladder's first rung, in bytes.
const MOSAIC_BLOCK: u32 = 16;

/// The long side the mosaic works at, the photoscreen's own
/// working scale: big enough to stand as a card, small enough
/// that a phone photograph costs a breath, not a wait.
const MOSAIC_LONG_SIDE: u32 = 320;

/// Mosaicked derivatives, keyed by the SHA-256 of the
/// original bytes they were made from. Bounded by a simple
/// clear-when-full: a node's standing Meet photos are few,
/// and a derivative is cheap to remake.
fn cache() -> &'static Mutex<HashMap<String, Vec<u8>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

const CACHE_CAP: usize = 64;

/// The mosaicked derivative of one photograph's bytes (JPEG
/// or PNG — the pictures shelf's kinds, the same shapes the
/// strip and the screen read). The answer wears the original's
/// own format. Bytes that will not decode are refused whole:
/// a photo the house cannot read is never served at all,
/// sharp or mosaicked.
pub fn mosaic_photo(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let digest = Sha256::digest(bytes);
    let key = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if let Some(hit) = cache()
        .lock()
        .map_err(|_| "The Meet photo cache is tangled.".to_string())?
        .get(&key)
        .cloned()
    {
        return Ok(hit);
    }
    let derivative = mosaic_fresh(bytes)?;
    let mut cache = cache()
        .lock()
        .map_err(|_| "The Meet photo cache is tangled.".to_string())?;
    if cache.len() >= CACHE_CAP {
        cache.clear();
    }
    cache.insert(key, derivative.clone());
    Ok(derivative)
}

/// Make the derivative, uncached: decode, scale to the working
/// long side, flatten every block to its average colour, and
/// encode in the original's format.
fn mosaic_fresh(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let format = image::guess_format(bytes)
        .map_err(|error| format!("That photo would not speak: {error}"))?;
    let decoded = image::load_from_memory(bytes)
        .map_err(|error| format!("That photo would not speak: {error}"))?;
    let (width, height) = image::GenericImageView::dimensions(&decoded);
    if width == 0 || height == 0 {
        return Err("That photo would not speak: it has no frame.".to_string());
    }
    let scale = MOSAIC_LONG_SIDE as f32 / width.max(height) as f32;
    let work = if scale < 1.0 {
        decoded.resize_exact(
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        decoded
    };
    let mut rgb = work.to_rgb8();
    let (w, h) = (rgb.width(), rgb.height());
    for block_y in (0..h).step_by(MOSAIC_BLOCK as usize) {
        for block_x in (0..w).step_by(MOSAIC_BLOCK as usize) {
            let x_end = (block_x + MOSAIC_BLOCK).min(w);
            let y_end = (block_y + MOSAIC_BLOCK).min(h);
            let mut sum = [0u64; 3];
            let mut count = 0u64;
            for y in block_y..y_end {
                for x in block_x..x_end {
                    let pixel = rgb.get_pixel(x, y);
                    sum[0] += pixel[0] as u64;
                    sum[1] += pixel[1] as u64;
                    sum[2] += pixel[2] as u64;
                    count += 1;
                }
            }
            if count == 0 {
                continue;
            }
            let average = image::Rgb([
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
            ]);
            for y in block_y..y_end {
                for x in block_x..x_end {
                    rgb.put_pixel(x, y, average);
                }
            }
        }
    }
    let out_format = match format {
        image::ImageFormat::Png => image::ImageFormat::Png,
        _ => image::ImageFormat::Jpeg,
    };
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(rgb)
        .write_to(&mut std::io::Cursor::new(&mut out), out_format)
        .map_err(|error| format!("The mosaicked photo would not speak: {error}"))?;
    Ok(out)
}

/// Whether this viewer may be served the owner's Meet photo
/// sharp: the viewer IS the owner (a member always sees their
/// own photo sharp — the standing product rule, pinned by the
/// HTTP tests), or the pair's exchanged count has reached
/// the threshold.
pub fn may_serve_sharp(viewer: &str, owner: &str, exchanged: usize) -> bool {
    viewer.eq_ignore_ascii_case(owner) || exchanged >= MEET_PHOTO_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic photograph with real detail across the
    /// frame: a smooth gradient one way, a checker the other,
    /// so a mosaic has something to take.
    fn synthetic_photo() -> Vec<u8> {
        let mut img = image::RgbImage::new(64, 48);
        for y in 0..48 {
            for x in 0..64 {
                let checker = if (x / 4 + y / 4) % 2 == 0 { 60 } else { 0 };
                img.put_pixel(
                    x,
                    y,
                    image::Rgb([
                        ((x * 4) as u8).wrapping_add(checker),
                        ((y * 5) as u8).wrapping_add(checker),
                        ((x + y) * 2) as u8,
                    ]),
                );
            }
        }
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .expect("encode fixture");
        out
    }

    #[test]
    fn the_mosaic_is_a_valid_image_and_not_the_original() {
        let original = synthetic_photo();
        let mosaic = mosaic_fresh(&original).expect("mosaic");
        assert_ne!(mosaic, original, "the derivative must not be the original");
        let decoded = image::load_from_memory(&mosaic).expect("the derivative decodes");
        assert_eq!(image::GenericImageView::dimensions(&decoded), (64, 48));
    }

    #[test]
    fn the_mosaic_actually_flattens_the_frame() {
        // Every block of the derivative is one flat colour,
        // and the derivative differs from the original at the
        // pixel level — a re-encode of the sharp frame would
        // fail both.
        let original = synthetic_photo();
        let mosaic = mosaic_fresh(&original).expect("mosaic");
        let sharp = image::load_from_memory(&original).expect("sharp").to_rgb8();
        let flat = image::load_from_memory(&mosaic).expect("flat").to_rgb8();
        let mut differing = 0usize;
        for (a, b) in sharp.pixels().zip(flat.pixels()) {
            if a != b {
                differing += 1;
            }
        }
        assert!(differing > 0, "the mosaic must differ from the sharp frame");
        for block_y in (0..48).step_by(MOSAIC_BLOCK as usize) {
            for block_x in (0..64).step_by(MOSAIC_BLOCK as usize) {
                let first = flat.get_pixel(block_x, block_y);
                for y in block_y..(block_y + MOSAIC_BLOCK).min(48) {
                    for x in block_x..(block_x + MOSAIC_BLOCK).min(64) {
                        assert_eq!(flat.get_pixel(x, y), first, "block not flat at {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_threshold_and_the_own_photo_rule() {
        assert!(!may_serve_sharp("dame", "knight", 0));
        assert!(!may_serve_sharp("dame", "knight", MEET_PHOTO_THRESHOLD - 1));
        assert!(may_serve_sharp("dame", "knight", MEET_PHOTO_THRESHOLD));
        assert!(
            may_serve_sharp("knight", "knight", 0),
            "own photo is always sharp"
        );
        assert!(
            may_serve_sharp("Knight", "knight", 0),
            "names are case-insensitive"
        );
    }

    #[test]
    fn the_exchange_count_counts_both_directions_and_skips_house_lines() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = crate::messages::MessageStore::load_from_path(dir.path().join("talk.json"))
            .expect("store");
        store.send("knight", "dame", "one", 100).expect("send");
        store.send("dame", "knight", "two", 101).expect("send");
        store
            .send_system_line("knight", "dame", "The bond is ended.", 102)
            .expect("system line");
        store
            .send_system_notice("dame", "the house speaks", 103)
            .expect("system notice");
        // Another pair's words are not this pair's count.
        store
            .send("knight", "sage", "elsewhere", 104)
            .expect("send");
        assert_eq!(
            store
                .exchanged_between("knight", "dame", 200)
                .expect("count"),
            2
        );
        assert_eq!(
            store
                .exchanged_between("dame", "knight", 200)
                .expect("count"),
            2
        );
        // A removed message's words are withheld everywhere;
        // it no longer stands as texting.
        let third = store.send("knight", "dame", "three", 105).expect("send");
        assert_eq!(
            store
                .exchanged_between("knight", "dame", 200)
                .expect("count"),
            3
        );
        store.mark_removed(third.id).expect("remove");
        assert_eq!(
            store
                .exchanged_between("knight", "dame", 200)
                .expect("count"),
            2
        );
    }

    #[test]
    fn undecodable_bytes_are_refused() {
        assert!(mosaic_fresh(b"not a photograph").is_err());
        assert!(mosaic_photo(b"not a photograph").is_err());
    }
}
