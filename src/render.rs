use std::{collections::VecDeque, f32::consts::TAU, time::Duration};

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
    laser: Option<TextureHandle>,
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

// Rasterize only the trail's bounds. At joints and crossings the strongest
// sample wins, so overlapping round caps never accumulate extra opacity.
fn laser_image(
    trail: &VecDeque<(f64, Pos2, Pos2)>,
    canvas: Vec2,
    now: f64,
) -> Option<(Rect, ColorImage)> {
    const RADIUS: f32 = 7.;
    let mut bounds = Rect::NOTHING;
    for &(_, a, b) in trail {
        bounds.extend_with(a);
        bounds.extend_with(b);
    }
    bounds = bounds
        .expand(RADIUS + 1.)
        .intersect(Rect::from_min_size(Pos2::ZERO, canvas));
    if !bounds.is_positive() {
        return None;
    }
    bounds = Rect::from_min_max(bounds.min.floor(), bounds.max.ceil());
    let size = [bounds.width() as usize, bounds.height() as usize];
    let mut image = ColorImage::filled(size, Color32::TRANSPARENT);
    let colors: [Color32; 256] =
        std::array::from_fn(|i| Color32::from_rgba_unmultiplied(255, 24, 36, i as u8));
    for &(time, a, b) in trail {
        let alpha = (255. * (1. - (now - time) / FADE)) as f32;
        let delta = b - a;
        let inv_len_sq = 1. / delta.length_sq().max(f32::EPSILON);
        let area = Rect::from_two_pos(a, b)
            .expand(RADIUS + 0.5)
            .intersect(bounds);
        let start = area.min.floor() - bounds.min;
        let end = area.max.ceil() - bounds.min;
        for y in start.y as usize..end.y as usize {
            let row = &mut image.pixels[y * size[0]..(y + 1) * size[0]];
            for (x, pixel) in row
                .iter_mut()
                .enumerate()
                .take(end.x as usize)
                .skip(start.x as usize)
            {
                let offset = bounds.min - a + vec2(x as f32 + 0.5, y as f32 + 0.5);
                let t = (offset.dot(delta) * inv_len_sq).clamp(0., 1.);
                let coverage = (RADIUS + 0.5 - (offset - t * delta).length()).clamp(0., 1.);
                let opacity = (coverage * alpha) as u8;
                if opacity > pixel.a() {
                    *pixel = colors[opacity as usize];
                }
            }
        }
    }
    Some((bounds, image))
}

#[test]
fn laser_joints_and_stationary_points_fade_without_stacking() {
    let a = pos2(20., 25.);
    let b = pos2(50., 25.);
    let c = pos2(50., 60.);
    let trail = VecDeque::from([(0., a, b), (0., b, c), (0., b, b), (0., b, b)]);
    for (time, alpha) in [(0., 255), (FADE / 2., 127), (FADE, 0)] {
        let (rect, image) = laser_image(&trail, vec2(80., 80.), time).unwrap();
        for point in [a, a.lerp(b, 0.5), b, b.lerp(c, 0.5), c] {
            let xy = point - rect.min;
            assert_eq!(image[(xy.x as usize, xy.y as usize)].a(), alpha);
        }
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
        if let Some((bounds, image)) = laser_image(&self.board.trail, self.size(), now) {
            upload(p.ctx(), &mut self.textures.laser, "laser", image);
            show(
                p,
                &self.textures.laser,
                Rect::from_min_max(map(bounds.min), map(bounds.max)),
            );
            p.ctx().request_repaint_after(Duration::from_millis(16));
        } else {
            self.textures.laser = None;
        }
        for indicator in self.board.indicators.iter().flatten() {
            match *indicator {
                Indicator::Drawing(point) => {
                    p.circle_stroke(
                        map(point),
                        (6. + self.menu.brush.pixels() / 2.) * scale,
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
        let activity = self
            .board
            .activity(now, self.erasing, self.menu.brush.laser);
        self.menu
            .paint(p, Layout::new(rect), self.camera.is_some(), activity);
        if now < self.board.check_until {
            countdown(p, rect, 1., true);
            p.ctx()
                .request_repaint_after(Duration::from_secs_f64(self.board.check_until - now));
        } else if let Some(progress) = self.board.progress {
            countdown(p, rect, progress, false);
        }
        if self.error.is_some() || (self.feed.is_some() && self.camera.is_none()) {
            let msg = if let Some(reason) = &self.error {
                format!("{reason}\nChoose the screen, then the camera + icon to retry")
            } else {
                "Connecting camera…".to_owned()
            };
            let pos = rect.left_top() + vec2(16., (rect.height() * 0.26).min(106.));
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
