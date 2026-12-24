use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use cameras::{Camera, PixelFormat, Resolution, StreamConfig};
use eframe::egui::{self, vec2};
use image::{RgbImage, imageops};

use crate::tracker::{Hands, Tracker};

pub struct Frame {
    pub image: RgbImage,
    pub hands: Hands,
    pub captured: Instant,
}

// One replaceable frame keeps a slow renderer or an open dialog from building up latency.
#[derive(Default)]
pub struct Feed(Arc<Mutex<Option<Result<Frame>>>>);

impl Feed {
    pub fn start(ctx: egui::Context, mut board: Option<(u32, u32)>) -> Self {
        let feed = Self::default();
        let slot = Arc::downgrade(&feed.0);
        thread::spawn(move || {
            let publish = |result| {
                let Some(slot) = slot.upgrade() else {
                    return false;
                };
                *slot.lock().unwrap() = Some(result);
                ctx.request_repaint();
                true
            };
            let run = || -> Result<()> {
                let mut tracker = Tracker::new().context("Could not start hand tracking")?;
                let active = || slot.strong_count() > 0;
                let camera = open(active)?;
                while slot.strong_count() > 0 {
                    let mut raw = cameras::next_frame(&camera, Duration::from_secs(5))?;
                    while let Some(newer) = cameras::try_next_frame(&camera) {
                        raw = newer?;
                    }
                    let captured = Instant::now();
                    let rgb = cameras::to_rgb8(&raw)?;
                    let mut image = RgbImage::from_raw(raw.width, raw.height, rgb)
                        .context("Invalid camera frame")?;
                    ensure!(
                        raw.width >= 32 && raw.height >= 32,
                        "Invalid camera resolution"
                    );
                    imageops::flip_horizontal_in_place(&mut image);
                    let hands = tracker.track(&image)?;
                    let (image, hands) = preview(&image, hands, board);
                    board = Some(image.dimensions());
                    if !publish(Ok(Frame {
                        image,
                        hands,
                        captured,
                    })) {
                        break;
                    }
                }
                Ok(())
            };
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    publish(Err(e));
                }
                Err(_) => {
                    publish(Err(anyhow::anyhow!("Camera worker stopped unexpectedly")));
                }
            }
        });
        feed
    }

    pub fn take(&self) -> Option<Result<Frame>> {
        self.0.lock().unwrap().take()
    }
}

// Track the full frame, including a margin so fingertips can reach the edges.
// On reconnect, center-crop to the existing board aspect before resampling.
pub fn preview(image: &RgbImage, mut hands: Hands, board: Option<(u32, u32)>) -> (RgbImage, Hands) {
    let (w, h) = image.dimensions();
    let width = w - 2 * (w as f32 * 0.08).round() as u32;
    let height = h - 2 * (h as f32 * 0.08).round() as u32;
    let (bw, bh) = board.unwrap_or((width, height));
    let scale = (bw as f32 / width as f32).max(bh as f32 / height as f32);
    let cw = ((bw as f32 / scale).round() as u32).clamp(1, width);
    let ch = ((bh as f32 / scale).round() as u32).clamp(1, height);
    let (x, y) = ((w - cw) / 2, (h - ch) / 2);
    let crop = imageops::crop_imm(image, x, y, cw, ch);
    let image = if (cw, ch) == (bw, bh) {
        crop.to_image()
    } else {
        imageops::resize(&*crop, bw, bh, imageops::FilterType::Triangle)
    };
    for hand in hands.iter_mut().flatten() {
        for p in &mut hand.points {
            *p = ((p.to_vec2() - vec2(x as f32, y as f32))
                * vec2(bw as f32 / cw as f32, bh as f32 / ch as f32))
            .to_pos2();
        }
        for z in &mut hand.depth {
            *z *= scale;
        }
    }
    (image, hands)
}

fn open(active: impl Fn() -> bool) -> Result<Camera> {
    ensure!(active(), "Connection cancelled");
    let devices = cameras::devices()?;
    let device = devices.first().context("No camera detected")?;
    let resolution = Resolution {
        width: 1280,
        height: 720,
    };
    let mut config = StreamConfig {
        resolution,
        framerate: 30,
        pixel_format: PixelFormat::Bgra8,
    };
    // Prefer top-down YUV on Media Foundation. AVFoundation delivers BGRA.
    if cfg!(windows) {
        for format in [PixelFormat::Nv12, PixelFormat::Yuyv, PixelFormat::Mjpeg] {
            ensure!(active(), "Connection cancelled");
            config.pixel_format = format;
            if let Ok(camera) = cameras::open(device, config) {
                return Ok(camera);
            }
        }
        config.pixel_format = PixelFormat::Bgra8;
    }
    ensure!(active(), "Connection cancelled");
    cameras::open(device, config).with_context(|| format!("Could not open {}", device.name))
}
