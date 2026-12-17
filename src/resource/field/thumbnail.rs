//! Small versions of uploaded pictures, for lists and other places that draw
//! them a few pixels wide.
//!
//! One is made the first time it's asked for and kept in the app's storage, so
//! files uploaded before this existed get theirs too. Only files the panel
//! uploaded have one: their paths are never reused, so what's kept can't go
//! stale.

use std::{io::Cursor, path::Path};

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use loco_rs::app::AppContext;
use tokio::sync::Semaphore;

const FOLDER: &str = "stationmaster-thumbnails/";
/// The longest side, in pixels: enough for a list's square on a dense screen.
const SIDE: u32 = 160;
/// Most memory decoding one picture may take. A small file can claim to be
/// enormous.
const MEMORY: u64 = 128 * 1024 * 1024;
/// How many are made at once: a page of a list asks for all of its own together.
static MAKING: Semaphore = Semaphore::const_new(2);

fn kept_at(path: &str) -> String {
    format!("{FOLDER}{path}")
}

/// `content` scaled down, or `None` if it isn't a picture this can read.
fn scaled(content: &[u8]) -> Option<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(content))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) * 4 > MEMORY {
        return None;
    }
    // Phones store a photo sideways and say how to turn it.
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    if picture.width() > SIDE || picture.height() > SIDE {
        picture = picture.thumbnail(SIDE, SIDE);
    }
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(picture.into_rgba8())
        .write_to(&mut out, ImageFormat::Png)
        .ok()?;
    Some(out.into_inner())
}

/// The thumbnail of the upload at `path`, made now if there is none yet.
/// `None` when the file isn't a picture that can be scaled.
pub(crate) async fn of(ctx: &AppContext, path: &str) -> Option<Vec<u8>> {
    let kept = kept_at(path);
    if let Ok(thumbnail) = ctx.storage.download::<Vec<u8>>(Path::new(&kept)).await {
        return Some(thumbnail);
    }
    let _turn = MAKING.acquire().await.ok()?;
    let content: Vec<u8> = ctx.storage.download(Path::new(path)).await.ok()?;
    let thumbnail = tokio::task::spawn_blocking(move || scaled(&content))
        .await
        .ok()??;
    if let Err(error) = ctx
        .storage
        .upload(Path::new(&kept), &thumbnail.clone().into())
        .await
    {
        tracing::warn!(target: "loco_rs::stationmaster", %error, path, "couldn't keep a thumbnail");
    }
    Some(thumbnail)
}

/// Delete the thumbnail of `path`, if one was ever made.
pub(crate) async fn forget(ctx: &AppContext, path: &str) {
    let _ = ctx.storage.delete(Path::new(&kept_at(path))).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(width, height)
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    fn size_of(content: &[u8]) -> (u32, u32) {
        let picture = image::load_from_memory(content).unwrap();
        (picture.width(), picture.height())
    }

    #[test]
    fn scales_down_and_keeps_the_shape() {
        assert_eq!(size_of(&scaled(&png(800, 400)).unwrap()), (160, 80));
        assert_eq!(size_of(&scaled(&png(300, 900)).unwrap()), (53, 160));
    }

    #[test]
    fn a_small_picture_is_not_blown_up() {
        assert_eq!(size_of(&scaled(&png(40, 20)).unwrap()), (40, 20));
    }

    #[test]
    fn what_is_not_a_picture_has_none() {
        assert!(scaled(b"%PDF-1.7").is_none());
        assert!(scaled(b"\x89PNG\r\n\x1a\ntruncated").is_none());
    }

    #[test]
    fn a_picture_claiming_to_be_enormous_is_not_decoded() {
        let mut bomb = png(1, 1);
        // Width and height in the header, and the header's checksum.
        bomb[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        bomb[20..24].copy_from_slice(&60_000u32.to_be_bytes());
        let mut crc = !0u32;
        for byte in &bomb[12..29] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            }
        }
        bomb[29..33].copy_from_slice(&(!crc).to_be_bytes());
        assert!(scaled(&bomb).is_none());
    }
}
