//! Cover art: caching what files carry or services offer, and the sizes
//! players want.

use crate::model::Artwork;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use std::path::Path;

/// Largest cover the app embeds in a file. Bigger ones bloat files and make
/// some players slow to load a track.
pub const MAX_EMBED: u32 = 1000;

fn jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    let rgb = DynamicImage::ImageRgb8(img.to_rgb8());
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    rgb.write_with_encoder(enc).map_err(|e| e.to_string())?;
    Ok(out)
}

/// A square crop from the centre, then resized to `size`.
fn square(img: &DynamicImage, size: u32) -> DynamicImage {
    let (w, h) = img.dimensions();
    let s = w.min(h);
    img.crop_imm((w - s) / 2, (h - s) / 2, s, s).resize_exact(size, size, FilterType::Lanczos3)
}

/// Saves a picture to the cache: a full-size JPEG (at most 1400 px) and a
/// 240 px thumbnail. Files are named by content, so storing the same
/// picture twice is free.
pub fn store(cache: &Path, bytes: &[u8], source: &str) -> Result<Artwork, String> {
    let dir = cache.join("art");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let hash = sha1_smol::Sha1::from(bytes).digest().to_string();
    let full = dir.join(format!("{hash}.jpg"));
    let thumb = dir.join(format!("{hash}_t.jpg"));
    let img = image::load_from_memory(bytes).map_err(|e| format!("not a picture: {e}"))?;
    let (w, h) = img.dimensions();
    if !full.exists() {
        let big = if w.max(h) > 1400 { img.resize(1400, 1400, FilterType::Lanczos3) } else { img.clone() };
        std::fs::write(&full, jpeg(&big, 90)?).map_err(|e| e.to_string())?;
    }
    if !thumb.exists() {
        std::fs::write(&thumb, jpeg(&square(&img, 240), 85)?).map_err(|e| e.to_string())?;
    }
    Ok(Artwork {
        path: full.to_string_lossy().to_string(),
        thumb: thumb.to_string_lossy().to_string(),
        width: w,
        height: h,
        source: source.to_string(),
    })
}

/// Downloads a picture and stores it.
pub async fn fetch(client: &reqwest::Client, cache: &Path, url: &str, source: &str) -> Result<Artwork, String> {
    let bytes = client.get(url).send().await.map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
    store(cache, &bytes, source)
}

/// The cover to embed in a file: square-ish JPEG, at most MAX_EMBED px.
pub fn for_embedding(art: &Artwork) -> Result<Vec<u8>, String> {
    let img = image::open(&art.path).map_err(|e| e.to_string())?;
    let (w, h) = img.dimensions();
    let img = if w.max(h) > MAX_EMBED { img.resize(MAX_EMBED, MAX_EMBED, FilterType::Lanczos3) } else { img };
    jpeg(&img, 90)
}

/// The two files rekordbox puts on a stick for each cover: aN.jpg (80 px)
/// and aN_m.jpg (240 px).
pub fn for_stick(art_path: &Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    let img = image::open(art_path).map_err(|e| e.to_string())?;
    Ok((jpeg(&square(&img, 80), 85)?, jpeg(&square(&img, 240), 85)?))
}
