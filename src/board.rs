use std::collections::VecDeque;

use crate::gesture::{Capsule, Gesture, Hand};
use crate::tracker::Hands;
use eframe::egui::{Color32, Pos2, Rect};
use tiny_skia::{BlendMode, IntRect, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub const HOLD: f64 = 2.;
pub const FADE: f64 = 2.;
const GAP: f64 = 0.15;
pub const WIPE_DELAY: f64 = 0.2;

#[derive(Clone, Copy)]
pub struct Brush {
    pub color: Color32,
    pub width: u8,
    pub laser: bool,
}

impl Brush {
    pub fn fraction(self) -> f32 {
        (f32::from(self.width) - 1.) / 99.
    }

    pub fn pixels(self) -> f32 {
        1. + 39. * self.fraction()
    }
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            color: Color32::BLACK,
            width: 14,
            laser: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Pen {
    pending: Pos2,
    confirmed: Option<Pos2>,
    time: f64,
    uncertain: bool,
}

#[derive(Default)]
struct Contact {
    center: Option<Pos2>,
    pen: Option<Pen>,
    wipe: Option<f64>,
    fist: Option<f64>,
}

#[derive(Clone, Copy)]
pub enum Indicator {
    Aim(Pos2),
    Drawing(Pos2),
    Wiping(Capsule),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Activity {
    Idle,
    Drawing,
    Wiping,
    Clearing,
    Laser,
}

pub struct Board {
    pub ink: Pixmap,
    pub dirty: Option<IntRect>,
    pub indicators: [Option<Indicator>; 2],
    pub trail: VecDeque<(f64, Pos2, Pos2)>,
    pub progress: Option<f32>,
    pub check_until: f64,
    contacts: [Contact; 2],
    cleared: bool,
    mouse: Option<Pos2>,
    editing: bool,
    undo: VecDeque<Pixmap>,
    redo: Vec<Pixmap>,
}

impl Board {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            ink: Pixmap::new(w, h).unwrap(),
            dirty: IntRect::from_xywh(0, 0, w, h),
            indicators: [None; 2],
            contacts: Default::default(),
            trail: VecDeque::new(),
            progress: None,
            check_until: 0.,
            cleared: false,
            mouse: None,
            editing: false,
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }

    pub fn reset_input(&mut self) {
        self.contacts = Default::default();
        self.indicators = [None; 2];
        self.progress = None;
        self.mouse = None;
        self.editing = false;
    }

    fn remember(&mut self, before: Pixmap) {
        self.redo.clear();
        // Keep a bounded history for long lessons, independent of camera size.
        let limit = (64 * 1024 * 1024 / self.ink.data().len()).clamp(1, 32);
        if self.undo.len() >= limit {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.editing = true;
    }

    pub fn history(&mut self, redo: bool) {
        self.reset_input();
        self.check_until = 0.;
        if redo {
            if let Some(next) = self.redo.pop() {
                self.undo.push_back(std::mem::replace(&mut self.ink, next));
            }
        } else if let Some(prev) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.ink, prev));
        }
        self.dirty = IntRect::from_xywh(0, 0, self.ink.width(), self.ink.height());
    }

    fn stroke(&mut self, line: Capsule, color: Option<Color32>) {
        let bounds = Rect::from_two_pos(line.a, line.b).expand(0.5 * line.width + 2.);
        let Some(area) = IntRect::from_ltrb(
            bounds.left().floor().max(0.) as i32,
            bounds.top().floor().max(0.) as i32,
            (bounds.right().ceil() as i32).min(self.ink.width() as i32),
            (bounds.bottom().ceil() as i32).min(self.ink.height() as i32),
        ) else {
            return;
        };
        if color.is_none()
            && !(area.top()..area.bottom()).any(|y| {
                let start = y as usize * self.ink.width() as usize + area.left() as usize;
                self.ink.pixels()[start..start + area.width() as usize]
                    .iter()
                    .any(|pixel| pixel.alpha() > 0)
            })
        {
            return;
        }
        let before = (!self.editing).then(|| self.ink.clone());
        let mut paint = Paint::default();
        if let Some(c) = color {
            paint.set_color_rgba8(c.r(), c.g(), c.b(), 255);
        } else {
            paint.blend_mode = BlendMode::Clear;
        }
        let mut path = PathBuilder::new();
        path.move_to(line.a.x, line.a.y);
        path.line_to(line.b.x, line.b.y);
        let style = Stroke {
            width: line.width,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        self.ink.stroke_path(
            &path.finish().unwrap(),
            &paint,
            &style,
            Transform::identity(),
            None,
        );
        if let Some(before) = before {
            if before.data() == self.ink.data() {
                return;
            }
            self.remember(before);
        }
        self.dirty = match self.dirty {
            None => Some(area),
            Some(old) => IntRect::from_ltrb(
                old.left().min(area.left()),
                old.top().min(area.top()),
                old.right().max(area.right()),
                old.bottom().max(area.bottom()),
            ),
        };
    }

    pub fn clear(&mut self, now: f64) {
        self.reset_input();
        if self.ink.pixels().iter().any(|pixel| pixel.alpha() > 0) {
            self.remember(self.ink.clone());
            self.ink.data_mut().fill(0);
            self.dirty = IntRect::from_xywh(0, 0, self.ink.width(), self.ink.height());
            self.editing = false;
        }
        self.trail.clear();
        self.check_until = now + 0.75;
    }

    pub fn drawing(&self, i: usize, now: f64) -> bool {
        self.contacts[i].pen.is_some_and(|p| now - p.time < GAP)
    }

    pub fn mouse_active(&self) -> bool {
        self.mouse.is_some()
    }

    pub fn activity(&self, now: f64, erasing: bool, laser: bool) -> Activity {
        if self.progress.is_some() || now < self.check_until {
            Activity::Clearing
        } else if (self.mouse_active() && erasing)
            || self
                .indicators
                .iter()
                .any(|i| matches!(i, Some(Indicator::Wiping(_))))
        {
            Activity::Wiping
        } else if laser {
            Activity::Laser
        } else if self.mouse_active()
            || self
                .indicators
                .iter()
                .any(|i| matches!(i, Some(Indicator::Drawing(_))))
        {
            Activity::Drawing
        } else {
            Activity::Idle
        }
    }

    pub fn mouse(&mut self, point: Option<Pos2>, erase: bool, brush: Brush, now: f64) {
        if let Some(b) = point {
            let a = self.mouse.unwrap_or(b);
            if erase {
                self.stroke(
                    Capsule {
                        a,
                        b,
                        width: brush.pixels().max(32.),
                    },
                    None,
                );
            } else if brush.laser {
                self.trail.push_back((now, a, b));
            } else {
                self.stroke(
                    Capsule {
                        a,
                        b,
                        width: brush.pixels(),
                    },
                    Some(brush.color),
                );
            }
        }
        self.mouse = point;
        self.end_edit_if_idle();
    }

    fn end_edit_if_idle(&mut self) {
        if self.mouse.is_none()
            && self
                .contacts
                .iter()
                .all(|c| c.pen.is_none() && c.wipe.is_none())
        {
            self.editing = false;
        }
    }

    // One look-ahead sample rejects isolated jumps without rounding fast corners.
    fn commit(&mut self, pen: Pen, next: Pos2, scale: f32, brush: Brush) -> Pos2 {
        let a = pen.confirmed.unwrap_or(pen.pending);
        let distance = a.distance(pen.pending);
        let excursion = distance.min(pen.pending.distance(next));
        if excursion > 0.85 * scale && next.distance(a) < 0.45 * excursion {
            return a;
        }
        let b = a.lerp(pen.pending, (distance / (0.18 * scale)).clamp(0.3, 1.));
        self.stroke(
            Capsule {
                a,
                b,
                width: brush.pixels(),
            },
            Some(brush.color),
        );
        b
    }

    fn update_hand(&mut self, i: usize, hand: Hand, now: f64, brush: Brush) {
        let mut old = std::mem::take(&mut self.contacts[i]);
        let point = hand.cursor();
        let scale = hand.scale();
        if old
            .center
            .is_some_and(|p| p.distance(hand.center()) > 1.5 * scale)
        {
            old = Contact::default();
        }
        let prev = old
            .pen
            .filter(|p| now - p.time < GAP && p.pending.distance(point) < 2.5 * scale);
        let action = hand.gesture(prev.is_some_and(|p| p.confirmed.is_some()));
        let mut contact = Contact {
            center: Some(hand.center()),
            ..Default::default()
        };
        let mut indicator = None;
        match action {
            Gesture::Pinch => {
                let confirmed = if brush.laser {
                    self.trail
                        .push_back((now, prev.map_or(point, |p| p.pending), point));
                    Some(point)
                } else {
                    prev.map(|p| self.commit(p, point, scale, brush))
                };
                contact.pen = Some(Pen {
                    pending: point,
                    confirmed,
                    time: now,
                    uncertain: false,
                });
                if !brush.laser {
                    indicator = Some(Indicator::Drawing(confirmed.unwrap_or(point)));
                }
            }
            Gesture::Uncertain if prev.is_some_and(|p| !p.uncertain) => {
                contact.pen = prev.map(|p| Pen {
                    uncertain: true,
                    ..p
                });
            }
            Gesture::Fist => contact.fist = old.fist.or(Some(now)),
            Gesture::Wipe => {
                let start = old.wipe.unwrap_or(now);
                contact.wipe = Some(start);
                if now - start >= WIPE_DELAY {
                    indicator = Some(Indicator::Wiping(hand.eraser()));
                }
            }
            _ => indicator = Some(Indicator::Aim(point)),
        }
        if !brush.laser
            && contact.pen.is_none()
            && let Some(pen) = prev.filter(|p| p.confirmed.is_some())
        {
            self.commit(pen, point, scale, brush);
        }
        self.indicators[i] = indicator;
        self.contacts[i] = contact;
    }

    pub fn update(&mut self, hands: Hands, captured: [bool; 2], brush: Brush, now: f64) {
        self.indicators = [None; 2];
        for (i, hand) in hands.into_iter().enumerate() {
            if captured[i] {
                self.contacts[i] = Contact::default();
            } else if let Some(hand) = hand {
                self.update_hand(i, hand, now, brush);
            } else {
                let pen = self.contacts[i].pen.filter(|p| now - p.time < GAP);
                self.contacts[i] = Contact {
                    pen,
                    center: self.contacts[i].center,
                    ..Default::default()
                };
            }
        }
        // Erase last so simultaneous drawing and wiping are independent of slot order.
        for indicator in self.indicators {
            if let Some(Indicator::Wiping(line)) = indicator {
                self.stroke(line, None);
            }
        }
        self.end_edit_if_idle();
        self.progress = None;
        let first = self.contacts.iter().filter_map(|c| c.fist).reduce(f64::min);
        if let Some(start) = first {
            if !self.cleared {
                if now - start >= HOLD {
                    self.clear(now);
                    self.cleared = true;
                } else {
                    self.progress = Some(((now - start) / HOLD) as f32);
                }
            }
        } else {
            self.cleared = false;
        }
    }
}
