use anyhow::{Result, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage, imageops};
use std::path::Path;
use tiny_skia::Pixmap;

pub fn save_png(path: &Path, image: &RgbImage) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    image.write_to(temp.as_file_mut(), image::ImageFormat::Png)?;
    temp.as_file().sync_all()?;
    if path.extension().is_none() {
        // The picker did not confirm replacement of the name with .png appended.
        temp.persist_noclobber(path.with_extension("png"))?;
    } else {
        ensure!(
            path.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("png")),
            "Choose a .png filename"
        );
        temp.persist(path)?;
    }
    Ok(())
}

pub fn load(path: &Path, width: u32, height: u32) -> Result<RgbImage> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let (w, h) = decoder.dimensions();
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 48_000_000,
        "Choose an image up to 48 megapixels"
    );
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let mut rgb = image.to_rgb8();
    if image.color().has_alpha() {
        for (pixel, rgba) in rgb.pixels_mut().zip(image.into_rgba8().pixels()) {
            let alpha = u16::from(rgba[3]);
            for v in &mut pixel.0 {
                *v = (255 - ((255 - u16::from(*v)) * alpha + 127) / 255) as u8;
            }
        }
    }
    let factor = (width as f64 / rgb.width() as f64).min(height as f64 / rgb.height() as f64);
    let w = (factor * rgb.width() as f64).round().max(1.) as u32;
    let h = (factor * rgb.height() as f64).round().max(1.) as u32;
    let scaled = imageops::resize(&rgb, w, h, imageops::FilterType::Lanczos3);
    let mut result = RgbImage::from_pixel(width, height, Rgb([255; 3]));
    imageops::replace(
        &mut result,
        &scaled,
        ((width - w) / 2).into(),
        ((height - h) / 2).into(),
    );
    Ok(result)
}

// Only the premultiplied permanent-ink layer participates in an export.
pub fn composite(mut background: RgbImage, ink: &Pixmap) -> RgbImage {
    assert_eq!(background.dimensions(), (ink.width(), ink.height()));
    for (dst, src) in background.pixels_mut().zip(ink.data().as_chunks::<4>().0) {
        let transparency = 255 - u16::from(src[3]);
        for (c, v) in dst.0.iter_mut().enumerate() {
            *v = src[c] + ((u16::from(*v) * transparency + 127) / 255) as u8;
        }
    }
    background
}
