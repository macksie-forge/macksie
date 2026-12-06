//! The house's first look (TEDDY-QUEST.md §4.2 step 1): the
//! automatic first pass every photograph takes before the
//! Round Table may clear it for the public shelf.
//!
//! The screen is deliberately small and deliberately weak in
//! the right direction. It decodes the photograph on the
//! member's own node and looks for two things only:
//!
//! - **a possible person** — a large, smooth region of
//!   skin-coloured pixels (the classic YCbCr skin chroma
//!   range, a connected region, and a smoothness test so that
//!   fur and fabric, which share skin's colours but not its
//!   smoothness, speak more quietly);
//! - **possible words or numbers standing in the picture** —
//!   a localised knot of sharp edges, the shape print makes
//!   (a certificate, a house number, a page), measured
//!   against the picture's own background so a uniformly busy
//!   texture (fur, grass, gravel) does not cry wolf.
//!
//! What the screen may do: **flag**. Its flags ride the photo
//! case to the Table as plain sentences, with a coarse
//! "about here" (a ninth of the frame) so the human eye knows
//! where to look first. What the screen may never do: clear a
//! photo. Clearing is human, always (§4.2 step 2). A photo the
//! screen cannot even read is held back at the ask — the
//! house does not send before the Table what it could not
//! look at at all.
//!
//! The screen flags the photograph, not regions within it
//! beyond the coarse ninth; finer region-finding is later
//! work, named as such wherever this module is described.

use image::{DynamicImage, GenericImageView, Pixel};

/// The screen's reading of one photograph: whether it could
/// be read at all, and the flag sentences it raised (empty
/// when it found nothing to flag — which clears nothing).
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenReading {
    pub readable: bool,
    pub flags: Vec<String>,
}

/// The long side the screen works at: big enough for regions
/// and print to show, small enough that a phone photograph
/// costs a breath, not a wait.
const WORK_LONG_SIDE: u32 = 320;

/// The ninth of the frame a flag points at, in plain words.
fn ninth_name(col: usize, row: usize) -> &'static str {
    match (row, col) {
        (0, 0) => "the top left",
        (0, 1) => "the top",
        (0, _) => "the top right",
        (1, 0) => "the left",
        (1, 1) => "the middle",
        (1, _) => "the right",
        (_, 0) => "the bottom left",
        (_, 1) => "the bottom",
        (_, _) => "the bottom right",
    }
}

/// Look at a photograph's bytes. JPEG and PNG are the
/// pictures shelf's kinds; anything else — or a file that
/// will not decode — reads as unreadable, and the caller
/// holds the photo back on that word.
pub fn screen_photo(bytes: &[u8]) -> ScreenReading {
    let image = match image::load_from_memory(bytes) {
        Ok(image) => image,
        Err(_) => {
            return ScreenReading {
                readable: false,
                flags: Vec::new(),
            }
        }
    };
    ScreenReading {
        readable: true,
        flags: screen_image(&image),
    }
}

/// The screen's two tests over a decoded photograph.
fn screen_image(image: &DynamicImage) -> Vec<String> {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let scale = WORK_LONG_SIDE as f32 / width.max(height) as f32;
    let work = if scale < 1.0 {
        image.resize_exact(
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        image.clone()
    };
    let rgb = work.to_rgb8();
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let pixels: Vec<[u8; 3]> = rgb.pixels().map(|pixel| pixel.0).collect();

    let mut flags = Vec::new();
    if let Some(flag) = person_flag(&pixels, w, h) {
        flags.push(flag);
    }
    if let Some(flag) = words_flag(&pixels, w, h) {
        flags.push(flag);
    }
    flags
}

/// Is this pixel skin-coloured? The YCbCr chroma box the
/// literature settled on (Chai & Ngan): skin of every tone
/// clusters there because chroma, not brightness, carries it.
fn is_skin(pixel: &[u8; 3]) -> bool {
    let (r, g, b) = (pixel[0] as f32, pixel[1] as f32, pixel[2] as f32);
    let cb = 128.0 - 0.168736 * r - 0.331264 * g + 0.5 * b;
    let cr = 128.0 + 0.5 * r - 0.418688 * g - 0.081312 * b;
    (77.0..=127.0).contains(&cb) && (133.0..=173.0).contains(&cr)
}

/// A possible person: skin-coloured pixels forming one large
/// connected region that is mostly smooth. Fur and fabric
/// trip the colour test but break on smoothness; a face, a
/// hand, an arm pass all three.
fn person_flag(pixels: &[[u8; 3]], w: usize, h: usize) -> Option<String> {
    let total = w * h;
    if total == 0 {
        return None;
    }
    let skin: Vec<bool> = pixels.iter().map(is_skin).collect();
    let skin_count = skin.iter().filter(|held| **held).count();
    if skin_count * 50 < total {
        // Under 2% skin in the whole frame: no region can
        // reach the region bar either. Speak nothing.
        return None;
    }
    // The largest 4-connected skin region, and its centre.
    let mut seen = vec![false; total];
    let mut best: Vec<usize> = Vec::new();
    for start in 0..total {
        if !skin[start] || seen[start] {
            continue;
        }
        let mut region: Vec<usize> = Vec::new();
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(index) = stack.pop() {
            region.push(index);
            let (x, y) = (index % w, index / w);
            let neighbours = [
                (x.wrapping_sub(1), y, x > 0),
                (x + 1, y, x + 1 < w),
                (x, y.wrapping_sub(1), y > 0),
                (x, y + 1, y + 1 < h),
            ];
            for (nx, ny, inside) in neighbours {
                if inside {
                    let next = ny * w + nx;
                    if skin[next] && !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        if region.len() > best.len() {
            best = region;
        }
    }
    // The bars, conservative on purpose: the region is at
    // least ~1.2% of the frame, skin is at least 2% of the
    // frame, and at least 45% of the region reads smooth.
    if best.len() * 1000 < total * 12 {
        return None;
    }
    let smooth = best
        .iter()
        .filter(|&&index| {
            let (x, y) = (index % w, index / w);
            let here = pixels[index];
            let mut flat = true;
            if x + 1 < w {
                let next = pixels[index + 1];
                flat &= (0..3).all(|c| here[c].abs_diff(next[c]) <= 10);
            }
            if y + 1 < h {
                let next = pixels[index + w];
                flat &= (0..3).all(|c| here[c].abs_diff(next[c]) <= 10);
            }
            flat
        })
        .count();
    if smooth * 100 < best.len() * 45 {
        return None;
    }
    let (mut sum_x, mut sum_y) = (0usize, 0usize);
    for index in &best {
        sum_x += index % w;
        sum_y += index / w;
    }
    let centre_x = sum_x / best.len();
    let centre_y = sum_y / best.len();
    let col = (centre_x * 3 / w).min(2);
    let row = (centre_y * 3 / h).min(2);
    Some(format!(
        "The house's first look thinks a person may be in this photo, about {}.",
        ninth_name(col, row)
    ))
}

/// Possible words or numbers: one ninth of the frame holding
/// far more sharp edges than the frame's own middle ninth —
/// the localised knot print makes. A uniformly busy picture
/// (fur, grass) raises every ninth together and flags none.
fn words_flag(pixels: &[[u8; 3]], w: usize, h: usize) -> Option<String> {
    if w < 3 || h < 3 {
        return None;
    }
    let luma: Vec<u16> = pixels
        .iter()
        .map(|pixel| {
            ((pixel[0] as u32 * 299 + pixel[1] as u32 * 587 + pixel[2] as u32 * 114) / 1000)
                as u16
        })
        .collect();
    let mut density = [0f32; 9];
    let mut counts = [0usize; 9];
    let mut edges = [0usize; 9];
    for y in 0..h {
        for x in 0..w {
            let col = (x * 3 / w).min(2);
            let row = (y * 3 / h).min(2);
            let cell = row * 3 + col;
            counts[cell] += 1;
            let here = luma[y * w + x];
            let mut edge = false;
            if x + 1 < w {
                edge |= here.abs_diff(luma[y * w + x + 1]) >= 40;
            }
            if y + 1 < h {
                edge |= here.abs_diff(luma[(y + 1) * w + x]) >= 40;
            }
            if edge {
                edges[cell] += 1;
            }
        }
    }
    for cell in 0..9 {
        density[cell] = edges[cell] as f32 / counts[cell].max(1) as f32;
    }
    let mut sorted = density;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = sorted[4];
    let (densest, &peak) = density
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .expect("nine cells");
    if peak >= 0.35 && peak >= median * 1.6 {
        Some(format!(
            "The house's first look thinks words or numbers may stand in this photo, about {}.",
            ninth_name(densest % 3, densest / 3)
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn solid(width: u32, height: u32, colour: [u8; 3]) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb(colour)))
    }

    #[test]
    fn garbage_bytes_do_not_read() {
        let reading = screen_photo(b"this is not a photograph");
        assert!(!reading.readable);
        assert!(reading.flags.is_empty());
    }

    #[test]
    fn a_plain_photo_flags_nothing() {
        // A smooth grey-green gradient: no skin, no print.
        let mut image = RgbImage::new(240, 180);
        for (x, _y, pixel) in image.enumerate_pixels_mut() {
            let shade = 90 + (x / 4) as u8;
            *pixel = Rgb([shade, shade + 20, shade]);
        }
        let flags = screen_image(&DynamicImage::ImageRgb8(image));
        assert!(flags.is_empty(), "unexpected flags: {flags:?}");
    }

    #[test]
    fn a_smooth_skin_region_flags_a_possible_person() {
        // A plain wall with a large smooth skin-toned shape
        // standing in it — the screen's whole first job.
        let mut image = RgbImage::from_pixel(240, 180, Rgb([70, 90, 110]));
        for y in 40..140 {
            for x in 70..170 {
                image.put_pixel(x, y, Rgb([216, 172, 138]));
            }
        }
        let flags = screen_image(&DynamicImage::ImageRgb8(image));
        assert_eq!(flags.len(), 1, "flags: {flags:?}");
        assert!(
            flags[0].contains("a person may be in this photo"),
            "flag: {}",
            flags[0]
        );
    }

    #[test]
    fn busy_everywhere_flags_no_words() {
        // A fine checkerboard over the whole frame: edges in
        // every ninth alike — texture, not print.
        let mut image = RgbImage::new(240, 180);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            let on = (x / 3 + y / 3) % 2 == 0;
            *pixel = if on {
                Rgb([230, 230, 230])
            } else {
                Rgb([25, 25, 25])
            };
        }
        let flags = screen_image(&DynamicImage::ImageRgb8(image));
        assert!(
            flags.iter().all(|flag| !flag.contains("words or numbers")),
            "flags: {flags:?}"
        );
    }

    #[test]
    fn a_knot_of_print_flags_words() {
        // A calm photo with one small dense checkerboard in
        // the top-left ninth — a page or a sign behind the
        // thing.
        let mut image = RgbImage::from_pixel(240, 180, Rgb([120, 130, 120]));
        for y in 4..52 {
            for x in 4..72 {
                let on = (x / 2 + y / 2) % 2 == 0;
                image.put_pixel(
                    x,
                    y,
                    if on {
                        Rgb([235, 235, 235])
                    } else {
                        Rgb([20, 20, 20])
                    },
                );
            }
        }
        let flags = screen_image(&DynamicImage::ImageRgb8(image));
        assert_eq!(flags.len(), 1, "flags: {flags:?}");
        assert!(
            flags[0].contains("words or numbers may stand in this photo"),
            "flag: {}",
            flags[0]
        );
        assert!(flags[0].contains("the top left"), "flag: {}", flags[0]);
    }

    #[test]
    fn fur_does_not_flag_a_person() {
        // Skin-toned but rough everywhere: a plush bear's
        // colours with a stuffed animal's texture. The
        // smoothness test is what keeps the founding
        // collection playable.
        let mut image = RgbImage::new(240, 180);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            let jitter = ((x * 7 + y * 13) % 5) as u8 * 12;
            *pixel = Rgb([216 - jitter, 172 - jitter, 138 - jitter]);
        }
        let flags = screen_image(&DynamicImage::ImageRgb8(image));
        assert!(
            flags.iter().all(|flag| !flag.contains("a person may")),
            "flags: {flags:?}"
        );
    }
}
