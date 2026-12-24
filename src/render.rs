use std::{f32::consts::TAU, time::Duration};

use crate::{
    Luma,
    board::{FADE, HOLD, Indicator},
    menu::{DARK, GOLD, Icon, Layout, View, icon},
};
use eframe::egui::{
    Align2, Color32, ColorImage, Context, FontId, Painter, Pos2, Rect, Shape, Stroke,
    TextureHandle, TextureOptions, Vec2, pos2, vec2,
};
use image::RgbImage;

#[derive(Default)]
pub struct Textures {
    pub camera: Option<TextureHandle>,
    picture: Option<TextureHandle>,
    ink: Option<TextureHandle>,
}

fn upload(ctx: &Context, slot: &mut Option<TextureHandle>, name: &str, image: ColorImage) {
    if let Some(texture) = slot {
        texture.set(image, TextureOptions::LINEAR);
    } else {
        *slot = Some(ctx.load_texture(name, image, TextureOptions::LINEAR));
    }
}

fn rgb(image: &RgbImage) -> ColorImage {
    ColorImage::from_rgb([image.width() as usize, image.height() as usize], image)
}

impl Textures {
    pub fn set_camera(&mut self, ctx: &Context, image: &RgbImage) {
        upload(ctx, &mut self.camera, "camera", rgb(image));
    }
    pub fn set_picture(&mut self, ctx: &Context, image: &RgbImage) {
        upload(ctx, &mut self.picture, "picture", rgb(image));
    }
}

fn show(p: &Painter, texture: &Option<TextureHandle>, rect: Rect) {
    if let Some(t) = texture {
        p.image(
            t.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
}

impl Luma {
    pub fn paint(&mut self, p: &Painter, rect: Rect, now: f64) {
        let view = if self.photo.is_some() {
            View::Camera
        } else {
            self.menu.view
        };
        match view {
            View::White => {
                p.rect_filled(rect, 0., Color32::WHITE);
            }
            View::Black => {
                p.rect_filled(rect, 0., Color32::BLACK);
            }
            View::Camera => show(p, &self.textures.camera, rect),
            View::Image => show(p, &self.textures.picture, rect),
        }
        if view != View::Camera && self.camera.is_some() {
            let max = rect.max - Vec2::splat(rect.height() * 0.025);
            let inset = Rect::from_min_max(max - rect.size() * 0.2, max);
            p.rect_filled(inset.expand(2.), 2., DARK);
            show(p, &self.textures.camera, inset);
        }
        if let Some(area) = self.board.dirty.take() {
            let ink = &self.board.ink;
            let size = [ink.width() as usize, ink.height() as usize];
            // Ordinary pen movements only upload the affected rectangle.
            if let Some(texture) = self.textures.ink.as_mut().filter(|t| t.size() == size)
                && (area.width(), area.height()) != (ink.width(), ink.height())
            {
                let part = ink.clone_rect(area).unwrap();
                let image = ColorImage::from_rgba_premultiplied(
                    [area.width() as usize, area.height() as usize],
                    part.data(),
                );
                texture.set_partial(
                    [area.left() as usize, area.top() as usize],
                    image,
                    TextureOptions::LINEAR,
                );
            } else {
                let image = ColorImage::from_rgba_premultiplied(size, ink.data());
                upload(p.ctx(), &mut self.textures.ink, "ink", image);
            }
        }
        show(p, &self.textures.ink, rect);
        if let Some(start) = self.photo {
            countdown(
                p,
                rect,
                (start.elapsed().as_secs_f64() / HOLD).min(1.) as f32,
                false,
            );
            p.ctx().request_repaint_after(Duration::from_millis(16));
            return;
        }
        let scale = rect.width() / self.size().x;
        let map = |point: Pos2| rect.min + point.to_vec2() * scale;
        self.board.trail.retain(|(time, _, _)| now - time < FADE);
        for &(time, a, b) in &self.board.trail {
            let alpha = (255. * (1. - (now - time) / FADE)) as u8;
            let color = Color32::from_rgba_unmultiplied(255, 24, 36, alpha);
            p.line_segment([map(a), map(b)], Stroke::new(16. * scale, color));
            p.circle_filled(map(b), 8. * scale, color);
        }
        if !self.board.trail.is_empty() {
            p.ctx().request_repaint_after(Duration::from_millis(16));
        }
        for indicator in self.board.indicators.iter().flatten() {
            match *indicator {
                Indicator::Drawing(point) => {
                    p.circle_stroke(
                        map(point),
                        (6. + self.menu.brush.size / 2.) * scale,
                        Stroke::new(2_f32, GOLD),
                    );
                }
                Indicator::Aim(point) if view != View::Camera => {
                    p.circle(map(point), 6., GOLD, Stroke::new(2_f32, DARK));
                }
                Indicator::Aim(_) => {}
                Indicator::Wiping(line) => {
                    let a = map(line.a);
                    let b = map(line.b);
                    let axis = (b - a).angle();
                    let mut points = Vec::new();
                    for (center, angle) in [(b, axis - TAU / 4.), (a, axis + TAU / 4.)] {
                        for i in 0..=24 {
                            points.push(
                                center
                                    + Vec2::angled(angle + i as f32 * TAU / 48.)
                                        * (line.width * scale / 2.),
                            );
                        }
                    }
                    p.add(Shape::closed_line(points, Stroke::new(3_f32, GOLD)));
                }
            }
        }
        self.menu.paint(p, Layout::new(rect), self.camera.is_some());
        if now < self.board.check_until {
            countdown(p, rect, 1., true);
            p.ctx()
                .request_repaint_after(Duration::from_secs_f64(self.board.check_until - now));
        } else if let Some(progress) = self.board.progress {
            countdown(p, rect, progress, false);
        }
        if self.error.is_some() || (self.feed.is_some() && self.camera.is_none()) {
            let msg = if let Some(reason) = &self.error {
                format!("{reason}\nPresent → Connect to retry")
            } else {
                "Connecting camera…".to_owned()
            };
            let pos = rect.left_top() + vec2(16., 16.);
            let font = FontId::proportional((rect.width() / 30.).min(15.));
            let label = p.layout_no_wrap(msg, font, Color32::WHITE);
            p.rect_filled(Rect::from_min_size(pos, label.size()).expand(7.), 7., DARK);
            p.galley(pos, label, Color32::WHITE);
        }
    }
}

fn countdown(p: &Painter, rect: Rect, progress: f32, done: bool) {
    let c = rect.center();
    let r = (rect.height() * 0.15).min(66.);
    p.circle(c, r, DARK, Stroke::new(7_f32, DARK));
    let arc = (0..=96)
        .map(|i| c + Vec2::angled(TAU * (i as f32 / 96. * progress - 0.25)) * r)
        .collect();
    p.add(Shape::line(arc, Stroke::new(7_f32, GOLD)));
    if done {
        icon(p, c, r * 2.35, Icon::Tick, GOLD);
    } else {
        let seconds = (HOLD * (1. - f64::from(progress))).ceil() as u32;
        p.text(
            c,
            Align2::CENTER_CENTER,
            format!("{seconds}s"),
            FontId::proportional(r * 0.68),
            GOLD,
        );
    }
}
