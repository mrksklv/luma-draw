use crate::board::Brush;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

pub const GOLD: Color32 = Color32::from_rgb(255, 213, 74);
pub const DARK: Color32 = Color32::from_rgb(32, 31, 35);
const SOFT: Color32 = Color32::from_rgb(60, 59, 65);
const WHITE: Color32 = Color32::WHITE;
const COLORS: [Color32; 8] = [
    Color32::BLACK,
    WHITE,
    Color32::from_rgb(255, 82, 82),
    Color32::from_rgb(255, 145, 61),
    GOLD,
    Color32::from_rgb(65, 206, 130),
    Color32::from_rgb(66, 138, 255),
    Color32::from_rgb(173, 120, 255),
];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    #[default]
    Camera,
    White,
    Black,
    Image,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Tools,
    Color,
    Width,
    Present,
    Board,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Undo,
    Import,
    Export(View),
    Retry,
}

#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub position: Option<Pos2>,
    pub down: bool,
    pub pressed: bool,
}

#[derive(Default)]
pub struct Menu {
    pub view: View,
    pub brush: Brush,
    page: Page,
    owner: Option<usize>,
    drag: bool,
    blocked: [bool; 3],
    hover: Option<Pos2>,
    export: bool,
    active: bool,
}

#[derive(Clone, Copy)]
pub struct Layout {
    center: Pos2,
    save: Pos2,
    step: f32,
}

impl Layout {
    pub fn new(rect: Rect) -> Self {
        let step = (rect.width() / 9.6).min(rect.height() / 5.).min(78.);
        Self {
            center: pos2(rect.center().x, rect.bottom() - 0.94 * step),
            save: rect.right_top() + vec2(-0.74, 0.74) * step,
            step,
        }
    }

    fn panel(self, offset: f32) -> Pos2 {
        self.center + Vec2::X * self.step * offset
    }
    fn export(self, index: usize) -> Pos2 {
        self.save - Vec2::X * self.step * index as f32
    }
}

impl Menu {
    pub fn covers_palm(&self, layout: Layout, p: Pos2) -> bool {
        let delta = (p - layout.center) / layout.step;
        let width = if self.page != Page::Tools { 4.7 } else { 2.65 };
        delta.x.abs() <= width && delta.y.abs() <= 0.88
    }

    pub fn hit(&self, layout: Layout, p: Pos2) -> bool {
        self.covers_palm(layout, p) || self.over_export(layout, p)
    }

    fn over_export(&self, layout: Layout, p: Pos2) -> bool {
        let d = (layout.save - p) / layout.step;
        d.x >= -0.62 && d.x <= if self.export { 2.62 } else { 0.62 } && d.y.abs() <= 0.62
    }

    pub fn block(&mut self, pointers: &[Pointer; 3]) {
        for (i, p) in pointers.iter().enumerate() {
            if p.position.is_some() || i == 2 {
                self.blocked[i] = p.down;
            }
        }
        self.drag = false;
        self.owner = None;
        self.active = false;
        self.export = false;
        self.page = Page::Tools;
        self.hover = None;
    }

    pub fn choose(&mut self, view: View) {
        self.page = Page::Tools;
        self.view = view;
        match (view, self.brush.color) {
            (View::White, WHITE) => self.brush.color = Color32::BLACK,
            (View::Black, Color32::BLACK) => self.brush.color = WHITE,
            _ => {}
        }
    }

    // Hands 0 and 1 and the mouse share the same hit regions. A held click
    // remains captured after leaving a control, until the pointer releases.
    pub fn route(
        &mut self,
        layout: Layout,
        mut pointers: [Pointer; 3],
        drawing: [bool; 3],
        camera: bool,
    ) -> ([bool; 3], Option<Action>) {
        let over = std::array::from_fn::<_, 3, _>(|i| {
            !drawing[i]
                && pointers[i].position.is_some_and(|p| {
                    self.hit(layout, p) || (self.drag && self.owner == Some(i) && pointers[i].down)
                })
        });
        let mut captured = [false; 3];
        for i in 0..3 {
            // Losing tracking or repainting after a modal dialog is not a release.
            if self.blocked[i] {
                pointers[i].pressed = false;
            }
            if pointers[i].position.is_some() || i == 2 {
                self.blocked[i] = pointers[i].down && (over[i] || self.blocked[i]);
            }
            captured[i] = self.blocked[i] || over[i];
        }
        let clicked = (0..3).find(|&i| over[i] && pointers[i].pressed);
        let owner = clicked
            .or(self.owner.filter(|&i| over[i] && (i != 2 || self.drag)))
            .or_else(|| over.iter().position(|&b| b));
        if owner != self.owner {
            self.drag = false;
        }
        self.owner = owner;
        self.hover = owner.and_then(|i| pointers[i].position);
        let Some(i) = owner else {
            self.page = Page::Tools;
            self.active = false;
            self.export = false;
            return (captured, None);
        };
        let pointer = pointers[i];
        let p = pointer.position.unwrap();
        self.drag &= pointer.down;
        let was_open = self.export;
        self.export = !self.drag && self.over_export(layout, p);
        self.active = !self.export;
        let mut action = None;
        if self.export {
            self.page = Page::Tools;
            if was_open && pointer.pressed {
                let index = ((layout.save.x - p.x) / layout.step).round() as i32;
                action = match index {
                    0 if self.view == View::Image => Some(Action::Export(View::Image)),
                    0 if camera => Some(Action::Export(View::Camera)),
                    0 => Some(Action::Export(self.view)),
                    1 => Some(Action::Export(View::White)),
                    2 => Some(Action::Export(View::Black)),
                    _ => None,
                };
            }
        } else {
            let x = (p.x - layout.center.x) / layout.step;
            if self.page == Page::Width && (self.drag || (pointer.pressed && x >= -3.4)) {
                self.drag = true;
                self.brush.size = 1. + (39. * ((x + 2.85) / 6.45).clamp(0., 1.)).round();
            } else if pointer.pressed {
                action = self.select(x, camera);
            }
        }
        (captured, action)
    }

    fn select(&mut self, x: f32, camera: bool) -> Option<Action> {
        if self.page != Page::Tools && x < -3.5 {
            self.page = if self.page == Page::Board {
                Page::Present
            } else {
                Page::Tools
            };
            return None;
        }
        match self.page {
            Page::Tools => match x.round() as i32 {
                -2 => return Some(Action::Undo),
                -1 => self.brush.laser = !self.brush.laser,
                0 => self.page = Page::Color,
                1 => self.page = Page::Width,
                2 => self.page = Page::Present,
                _ => {}
            },
            Page::Color => {
                if let Some(&c) = COLORS.get((x.round() as i32 + 3) as usize) {
                    self.brush.color = c;
                    self.brush.laser = false;
                }
            }
            Page::Present => match x {
                -3.2..-0.8 if camera => self.choose(View::Camera),
                -3.2..-0.8 => return Some(Action::Retry),
                -0.7..1.7 => self.page = Page::Board,
                1.8..4.2 => return Some(Action::Import),
                _ => {}
            },
            Page::Board => {
                if (-2.4..0.).contains(&x) {
                    self.choose(View::White);
                }
                if (1.0..3.4).contains(&x) {
                    self.choose(View::Black);
                }
            }
            Page::Width => {}
        }
        None
    }

    pub fn paint(&self, p: &Painter, l: Layout, camera: bool) {
        let s = l.step;
        let expand = p
            .ctx()
            .animate_bool_with_time("dock".into(), self.active, 0.13);
        let h = s * (0.78 + 0.44 * expand);
        let width = if self.page == Page::Tools { 5.2 } else { 9.1 };
        pill(p, l.center, s * width, h, DARK);
        let hot = |pos: Pos2, r: f32| {
            self.hover.is_some_and(|v| (v.x - pos.x).abs() < s * r) && self.active
        };
        let text = |pos: Pos2, label: &str, size: f32, color| {
            p.text(
                pos,
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(s * size),
                color,
            );
        };
        let circle = |pos: Pos2, r: f32, c| {
            p.circle(pos, s * r, c, Stroke::new(1.4_f32, Color32::from_gray(135)));
        };
        if self.page != Page::Tools {
            let b = l.panel(-4.);
            icon(p, b, s, Icon::Back, if hot(b, 0.5) { GOLD } else { WHITE });
        }
        match self.page {
            Page::Tools => {
                let items = [
                    ("Undo", Icon::Undo),
                    ("Laser", Icon::Laser),
                    ("Color", Icon::Color),
                    ("Width", Icon::Width),
                    ("Present", Icon::Screen),
                ];
                for (i, (label, glyph)) in items.into_iter().enumerate() {
                    let center = l.panel(i as f32 - 2.);
                    let pos = center - vec2(0., s * 0.14 * expand);
                    let active = hot(center, 0.5);
                    let color = if active { GOLD } else { WHITE };
                    if active {
                        pill(p, center, 0.94 * s, h - 0.12 * s, SOFT);
                    }
                    match glyph {
                        Icon::Color => circle(pos, 0.19, self.brush.color),
                        Icon::Laser => {
                            if self.brush.laser {
                                p.circle_filled(pos, 0.28 * s, Color32::from_rgb(200, 40, 52));
                            }
                            icon(
                                p,
                                pos,
                                s,
                                glyph,
                                if self.brush.laser {
                                    WHITE
                                } else {
                                    Color32::from_rgb(255, 83, 92)
                                },
                            );
                        }
                        _ => icon(p, pos, s, glyph, color),
                    }
                    if expand > 0.7 {
                        text(center + vec2(0., s * 0.31), label, 0.19, color);
                    }
                }
            }
            Page::Color => {
                for (i, c) in COLORS.iter().enumerate() {
                    let pos = l.panel(i as f32 - 3.);
                    if hot(pos, 0.5) {
                        p.circle_stroke(pos, s * 0.405, Stroke::new(3_f32, GOLD));
                    }
                    circle(pos, 0.32, *c);
                    if self.brush.color == *c {
                        icon(p, pos, s, Icon::Tick, if i == 0 { WHITE } else { DARK });
                    }
                }
            }
            Page::Width => {
                let a = l.panel(-2.85);
                let b = l.panel(3.6);
                taper(p, a, b, 0.115 * s, WHITE);
                let knob = a.lerp(b, (self.brush.size - 1.) / 39.);
                p.circle_filled(knob, 0.4 * s, DARK);
                p.circle_filled(knob, 0.36 * s, GOLD);
                text(knob, &format!("{}", self.brush.size), 0.27, DARK);
            }
            Page::Present => {
                let labels = [if camera { "Camera" } else { "Connect" }, "Board", "Image"];
                for (i, label) in labels.into_iter().enumerate() {
                    let pos = l.panel(-2. + 2.5 * i as f32);
                    let active = hot(pos, 1.2);
                    pill(p, pos, s * 2.28, s * 0.83, if active { GOLD } else { SOFT });
                    let selected = match self.view {
                        View::Camera => 0,
                        View::Image => 2,
                        _ => 1,
                    };
                    text(
                        pos,
                        label,
                        0.29,
                        if active {
                            DARK
                        } else if selected == i {
                            GOLD
                        } else {
                            WHITE
                        },
                    );
                }
            }
            Page::Board => {
                for (x, color) in [(-1.2, WHITE), (2.2, Color32::BLACK)] {
                    let pos = l.panel(x);
                    if hot(pos, 1.2) {
                        p.circle_filled(pos, s * 0.49, GOLD);
                    }
                    circle(pos, 0.42, color);
                }
            }
        }
        if self.export {
            pill(p, l.export(1), 3.16 * s, 1.14 * s, DARK);
            for (i, color) in [(1, WHITE), (2, Color32::BLACK)] {
                let pos = l.export(i);
                if self.hover.is_some_and(|v| (v.x - pos.x).abs() < s * 0.5) {
                    p.circle_filled(pos, s * 0.44, GOLD);
                }
                circle(pos, 0.36, color);
            }
            let glyph = if self.view == View::Image {
                Icon::Picture
            } else if camera {
                Icon::Camera
            } else {
                Icon::Save
            };
            icon(p, l.save, s * 1.35, glyph, GOLD);
        } else {
            pill(p, l.save, 0.78 * s, 0.78 * s, DARK);
            icon(p, l.save, s, Icon::Save, WHITE);
        }
        if self.owner.is_some_and(|i| i < 2)
            && let Some(pos) = self.hover
        {
            p.circle(pos, 7., GOLD, Stroke::new(2_f32, DARK));
        }
    }
}

fn pill(p: &Painter, center: Pos2, w: f32, h: f32, color: Color32) {
    let v = Vec2::X * ((w - h) * 0.5);
    p.line_segment([center - v, center + v], Stroke::new(h, color));
    for pos in [center - v, center + v] {
        p.circle_filled(pos, h / 2., color);
    }
}

fn taper(p: &Painter, a: Pos2, b: Pos2, r: f32, color: Color32) {
    let dy = Vec2::Y * r;
    p.add(Shape::convex_polygon(
        vec![a - Vec2::Y, b - dy, b + dy, a + Vec2::Y],
        color,
        Stroke::NONE,
    ));
    p.circle_filled(b, r, color);
}

#[derive(Clone, Copy)]
pub enum Icon {
    Back,
    Undo,
    Laser,
    Color,
    Width,
    Screen,
    Tick,
    Save,
    Camera,
    Picture,
}

pub fn icon(p: &Painter, c: Pos2, size: f32, glyph: Icon, color: Color32) {
    let u = size / 50.;
    let pen = Stroke::new(2. * u, color);
    let at = |x, y| c + vec2(x, y) * u;
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            pen,
        ));
    };
    match glyph {
        Icon::Back => {
            line(&[(-8., 0.), (8., 0.)]);
            line(&[(-1., -7.), (-8., 0.), (-1., 7.)]);
        }
        Icon::Undo => {
            line(&[(-3., -10.), (-9., -4.), (-3., 2.)]);
            line(&[
                (-9., -4.),
                (3., -4.),
                (7., -2.),
                (9., 2.),
                (7., 6.),
                (3., 8.),
                (-4., 8.),
            ]);
        }
        Icon::Laser => {
            p.circle_stroke(c, 9. * u, pen);
            p.circle_filled(c, 2.4 * u, color);
        }
        Icon::Width => taper(p, at(-10., 0.), at(7., 0.), 4. * u, color),
        Icon::Screen => {
            line(&[(-10., -8.), (10., -8.), (10., 5.), (-10., 5.), (-10., -8.)]);
            line(&[(0., 5.), (0., 9.)]);
            line(&[(-5., 9.), (5., 9.)]);
        }
        Icon::Tick => line(&[(-7., 0.), (-2., 5.), (7., -5.)]),
        Icon::Save => {
            line(&[(0., -10.), (0., 3.)]);
            line(&[(-5., -2.), (0., 3.), (5., -2.)]);
            line(&[(-9., 3.), (-9., 9.), (9., 9.), (9., 3.)]);
        }
        Icon::Camera => {
            line(&[
                (-10., -6.),
                (-4., -6.),
                (-2., -9.),
                (2., -9.),
                (4., -6.),
                (10., -6.),
                (10., 8.),
                (-10., 8.),
                (-10., -6.),
            ]);
            p.circle_stroke(at(0., 1.), 4. * u, pen);
        }
        Icon::Picture => {
            line(&[(-10., -8.), (10., -8.), (10., 8.), (-10., 8.), (-10., -8.)]);
            line(&[(-10., 5.), (-4., -1.), (0., 3.), (4., -2.), (10., 5.)]);
            p.circle_filled(at(-4., -4.), 1.5 * u, color);
        }
        Icon::Color => {}
    }
}
