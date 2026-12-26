use crate::board::{Activity, Brush};
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

pub const GOLD: Color32 = Color32::from_rgb(255, 213, 74);
pub const DARK: Color32 = Color32::from_rgb(32, 31, 35);
const SOFT: Color32 = Color32::from_rgb(60, 59, 65);
const WHITE: Color32 = Color32::WHITE;
const SLIDER_START: f32 = -3.8;
const SLIDER_END: f32 = 2.85;
const BACK: f32 = 4.;
const BACK_EDGE: f32 = BACK - 0.5;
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
    Guide,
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

    fn help(self) -> Pos2 {
        pos2(2. * self.center.x - self.save.x, self.save.y)
    }

    pub fn over_help(self, p: Pos2) -> bool {
        self.help().distance(p) <= 0.5 * self.step
    }

    pub fn help_button(self, painter: &Painter, close: bool, hover: Option<Pos2>) {
        let hot = hover.is_some_and(|p| self.over_help(p));
        let fg = if hot { DARK } else { WHITE };
        let bg = if hot {
            GOLD
        } else if close {
            SOFT
        } else {
            DARK
        };
        let c = self.help();
        painter.circle_filled(c, self.step * 0.39, bg);
        if close {
            for dx in [-0.13, 0.13] {
                let v = vec2(dx, 0.13) * self.step;
                painter.line_segment([c - v, c + v], Stroke::new(0.045 * self.step, fg));
            }
        } else {
            painter.text(
                c,
                Align2::CENTER_CENTER,
                "?",
                FontId::proportional(self.step * 0.5),
                fg,
            );
        }
    }
}

impl Menu {
    pub fn covers_palm(&self, layout: Layout, p: Pos2) -> bool {
        let delta = (p - layout.center) / layout.step;
        let (width, height) = match (self.active, self.page) {
            (false, _) => (0.84, 0.48),
            (true, Page::Tools) => (3.15, 0.73),
            _ => (4.7, 0.88),
        };
        delta.x.abs() <= width && delta.y.abs() <= height
    }

    pub fn hit(&self, layout: Layout, p: Pos2) -> bool {
        self.covers_palm(layout, p) || self.over_export(layout, p) || layout.over_help(p)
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
        let was_active = self.active;
        self.export = !self.drag && self.over_export(layout, p);
        if !self.drag && layout.over_help(p) {
            self.page = Page::Tools;
            self.active = false;
            return (captured, pointer.pressed.then_some(Action::Guide));
        }
        self.active = !self.export;
        let mut action = None;
        if self.export {
            self.page = Page::Tools;
            if was_open && pointer.pressed {
                action = Some(Action::Export(match self.export_index(layout) {
                    0 if self.view == View::Image => View::Image,
                    0 if camera => View::Camera,
                    0 => self.view,
                    1 => View::White,
                    _ => View::Black,
                }));
            }
        } else {
            let x = (p.x - layout.center.x) / layout.step;
            if self.page == Page::Width && (self.drag || (pointer.pressed && x < BACK_EDGE)) {
                self.drag = true;
                let fraction = ((x - SLIDER_START) / (SLIDER_END - SLIDER_START)).clamp(0., 1.);
                self.brush.width = 1 + (99. * fraction).round() as u8;
            } else if was_active && pointer.pressed {
                action = self.select(x, camera);
            }
        }
        (captured, action)
    }

    fn export_index(&self, layout: Layout) -> usize {
        let x = self.hover.unwrap_or(layout.save).x;
        (((layout.save.x - x) / layout.step).round() as usize).min(2)
    }

    fn select(&mut self, x: f32, camera: bool) -> Option<Action> {
        if self.page != Page::Tools && x >= BACK_EDGE {
            self.page = if self.page == Page::Board {
                Page::Present
            } else {
                Page::Tools
            };
            return None;
        }
        match self.page {
            Page::Tools => match x.floor() as i32 {
                -2 => self.brush.laser = !self.brush.laser,
                -1 => self.page = Page::Color,
                0 => self.page = Page::Width,
                1 => self.page = Page::Present,
                _ => {}
            },
            Page::Color => {
                if let Some(&c) = COLORS.get((x.round() as i32 + 4) as usize) {
                    self.brush.color = c;
                    self.brush.laser = false;
                }
            }
            Page::Present => match x + 1. {
                -3.2..-0.8 if camera => self.choose(View::Camera),
                -3.2..-0.8 => return Some(Action::Retry),
                -0.7..1.7 => self.page = Page::Board,
                1.8..4.2 => return Some(Action::Import),
                _ => {}
            },
            Page::Board => {
                if (-3.4..-1.).contains(&x) {
                    self.choose(View::White);
                }
                if (0.0..2.4).contains(&x) {
                    self.choose(View::Black);
                }
            }
            Page::Width => {}
        }
        None
    }

    pub fn paint(&self, p: &Painter, l: Layout, camera: bool, activity: Activity) {
        l.help_button(p, false, self.hover);
        let s = l.step;
        let expand = p
            .ctx()
            .animate_bool_with_time("dock".into(), self.active, 0.13);
        let (width, h) = if self.page == Page::Tools {
            (1.56 + 4.54 * expand, s * (0.8 + 0.32 * expand))
        } else {
            (9.1, 1.22 * s)
        };
        pill(p, l.center, s * width, h, DARK);
        let hot = |pos: Pos2, r: f32| {
            self.hover.is_some_and(|v| (v.x - pos.x).abs() < s * r) && self.active
        };
        let circle = |pos: Pos2, r: f32, c| {
            p.circle(pos, s * r, c, Stroke::new(1.4_f32, Color32::from_gray(135)));
        };
        if self.page != Page::Tools {
            let b = l.panel(BACK);
            let hovered = self.active
                && !self.drag
                && self.hover.is_some_and(|v| v.x >= l.panel(BACK_EDGE).x);
            p.circle_filled(b, s * 0.42, if hovered { GOLD } else { WHITE });
            icon(p, b, s * 1.35, Icon::Back, DARK);
        }
        match self.page {
            Page::Tools => {
                let edge = 0.37 + 2.13 * expand;
                let logo = l.panel(-edge);
                for i in 0..4 {
                    let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * s * 0.18;
                    let r = 0.039 * s;
                    p.line_segment([logo - v, logo + v], Stroke::new(2. * r, GOLD));
                    p.circle_filled(logo - v, r, GOLD);
                    p.circle_filled(logo + v, r, GOLD);
                }
                let status = l.panel(edge);
                let (glyph, fill, ink) = match activity {
                    Activity::Idle => (Icon::Pen, SOFT, WHITE),
                    Activity::Drawing => (Icon::Pen, GOLD, DARK),
                    Activity::Wiping => (Icon::Eraser, GOLD, DARK),
                    Activity::Clearing => (Icon::Clear, GOLD, DARK),
                    Activity::Laser => (Icon::Laser, Color32::from_rgb(200, 40, 52), WHITE),
                };
                p.circle_filled(status, 0.31 * s, fill);
                icon(p, status, s, glyph, ink);
                let items = [Icon::Laser, Icon::Color, Icon::Width, Icon::Screen];
                for (i, glyph) in items.into_iter().enumerate() {
                    if expand <= 0.01 {
                        break;
                    }
                    let offset = i as f32 - 1.5;
                    let pos = l.panel(offset * expand);
                    let active = hot(l.panel(offset), 0.5);
                    let unit = s * expand;
                    let selected = matches!(glyph, Icon::Laser) && self.brush.laser;
                    let fill = if active {
                        GOLD
                    } else if selected {
                        Color32::from_rgb(200, 40, 52)
                    } else {
                        SOFT
                    };
                    p.circle_filled(pos, 0.42 * unit, fill);
                    let color = if active { DARK } else { WHITE };
                    match glyph {
                        Icon::Color => circle(pos, 0.26 * expand, self.brush.color),
                        Icon::Laser if !selected && !active => {
                            icon(p, pos, unit, glyph, Color32::from_rgb(255, 83, 92));
                        }
                        _ => icon(p, pos, unit, glyph, color),
                    }
                }
            }
            Page::Color => {
                for (i, c) in COLORS.iter().enumerate() {
                    let pos = l.panel(i as f32 - 4.);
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
                let a = l.panel(SLIDER_START);
                let b = l.panel(SLIDER_END);
                taper(p, a, b, 0.115 * s, WHITE);
                let knob = a.lerp(b, self.brush.fraction());
                p.circle_filled(knob, 0.4 * s, DARK);
                p.circle_filled(knob, 0.36 * s, GOLD);
                p.text(
                    knob,
                    Align2::CENTER_CENTER,
                    self.brush.width.to_string(),
                    FontId::proportional(s * 0.27),
                    DARK,
                );
            }
            Page::Present => {
                let camera_icon = if camera { Icon::Camera } else { Icon::Connect };
                for (i, glyph) in [camera_icon, Icon::Screen, Icon::Picture]
                    .into_iter()
                    .enumerate()
                {
                    let pos = l.panel(-3. + 2.5 * i as f32);
                    let active = hot(pos, 1.2);
                    pill(p, pos, s * 2.28, s * 0.83, if active { GOLD } else { SOFT });
                    let selected = match self.view {
                        View::Camera => 0,
                        View::Image => 2,
                        _ => 1,
                    };
                    icon(
                        p,
                        pos,
                        s * 1.35,
                        glyph,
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
                for (x, color) in [(-2.2, WHITE), (1.2, Color32::BLACK)] {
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
            let selected = self.export_index(l);
            p.circle_stroke(l.export(selected), s * 0.415, Stroke::new(s * 0.06, GOLD));
            for (i, color) in [(1, WHITE), (2, Color32::BLACK)] {
                let pos = l.export(i);
                circle(pos, 0.36, color);
            }
            let glyph = if self.view == View::Image {
                Icon::Picture
            } else if camera {
                Icon::Camera
            } else {
                Icon::Save
            };
            icon(
                p,
                l.save,
                s * 1.25,
                glyph,
                if selected == 0 { GOLD } else { WHITE },
            );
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
    Pen,
    Eraser,
    Clear,
    Connect,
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
            let bold = Stroke::new(3. * u, color);
            p.line_segment([at(-9., 0.), at(10., 0.)], bold);
            p.add(Shape::line(
                vec![at(-1., -8.), at(-9., 0.), at(-1., 8.)],
                bold,
            ));
        }
        Icon::Pen => {
            line(&[
                (-8., 8.),
                (-7., 3.),
                (4., -8.),
                (8., -4.),
                (-3., 7.),
                (-8., 8.),
            ]);
            line(&[(1., -5.), (5., -1.)]);
        }
        Icon::Eraser => {
            line(&[
                (-5., 7.),
                (-9., 3.),
                (2., -8.),
                (9., -1.),
                (1., 7.),
                (-5., 7.),
                (9., 7.),
            ]);
            line(&[(-5., -1.), (2., 6.)]);
        }
        Icon::Clear => {
            line(&[(-8., -5.), (8., -5.)]);
            line(&[(-3., -8.), (3., -8.)]);
            line(&[(-6., -5.), (-5., 8.), (5., 8.), (6., -5.)]);
            for x in [-2., 2.] {
                line(&[(x, -1.), (x, 4.)]);
            }
        }
        Icon::Connect => {
            icon(p, c, size, Icon::Camera, color);
            p.circle_filled(at(8., 6.), 5.5 * u, DARK);
            line(&[(8., 3.), (8., 9.)]);
            line(&[(5., 6.), (11., 6.)]);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn route(menu: &mut Menu, layout: Layout, position: Pos2, pressed: bool) -> Option<Action> {
        let mut pointers = [Pointer::default(); 3];
        pointers[2] = Pointer {
            position: Some(position),
            down: pressed,
            pressed,
        };
        menu.route(layout, pointers, [false; 3], true).1
    }

    #[test]
    fn right_button_goes_back_one_level_without_changing_the_brush() {
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1000., 600.)));
        for page in [Page::Width, Page::Present, Page::Board, Page::Color] {
            let mut menu = Menu {
                active: true,
                page,
                ..Default::default()
            };
            let width = menu.brush.width;
            assert_eq!(route(&mut menu, layout, layout.panel(4.), true), None);
            assert!(
                menu.page
                    == if page == Page::Board {
                        Page::Present
                    } else {
                        Page::Tools
                    }
            );
            assert_eq!(menu.brush.width, width);
        }
    }
    #[test]
    fn slider_has_one_hundred_steps_and_maps_to_board_pixels() {
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1000., 600.)));
        let mut menu = Menu::default();
        route(&mut menu, layout, layout.center, false);
        route(&mut menu, layout, layout.panel(0.5), true);
        for n in 1..=100 {
            let t = f32::from(n - 1) / 99.;
            let pos = layout.panel(SLIDER_START + t * (SLIDER_END - SLIDER_START));
            route(&mut menu, layout, pos, false);
            route(&mut menu, layout, pos, true);
            assert_eq!(menu.brush.width, n);
            assert_eq!(menu.brush.pixels(), 1. + 39. * t);
        }
    }

    #[test]
    fn export_highlight_matches_the_selected_background() {
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1000., 600.)));
        for view in [View::Camera, View::Image] {
            let mut menu = Menu::default();
            menu.choose(view);
            route(&mut menu, layout, layout.save, false);
            for (i, expected) in [(2, View::Black), (1, View::White), (0, view)] {
                let pos = layout.export(i);
                route(&mut menu, layout, pos, false);
                assert_eq!(menu.export_index(layout), i);
                assert_eq!(
                    route(&mut menu, layout, pos, true),
                    Some(Action::Export(expected))
                );
            }
        }
    }
}
