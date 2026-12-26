use crate::{
    board::{HOLD, WIPE_DELAY},
    gesture::Gesture,
    menu::{DARK, GOLD, Icon, Layout, Pointer, icon},
    tracker::Hands,
};
use eframe::egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
    epaint::CubicBezierShape, vec2,
};

const WHITE: Color32 = Color32::WHITE;
const MUTED: Color32 = Color32::from_gray(202);

#[derive(Default)]
pub struct Guide {
    initial: bool,
    poses: [(Gesture, f64); 2],
    pointers: [Pointer; 3],
}

impl Guide {
    pub fn first_run() -> Self {
        Self {
            initial: true,
            ..Self::default()
        }
    }

    fn geometry(&self, area: Rect) -> (f32, Pos2, Option<Rect>) {
        let height = if self.initial { 556. } else { 480. };
        let scale = (area.size() / vec2(800., height)).min_elem().min(1.35);
        let top = area.center() - Vec2::Y * (height * scale * 0.5);
        let ok = self.initial.then(|| {
            Rect::from_center_size(top + Vec2::Y * (504. * scale), vec2(272., 64.) * scale)
        });
        (scale, top, ok)
    }

    pub fn over_close(&self, area: Rect, layout: Layout, pos: Pos2) -> bool {
        match self.geometry(area).2 {
            Some(button) => button.contains(pos),
            None => layout.over_help(pos),
        }
    }

    pub fn update(&mut self, hands: Hands, pointers: [Pointer; 3], now: f64) {
        self.pointers = pointers;
        for (pose, hand) in self.poses.iter_mut().zip(hands) {
            let gesture = hand.map_or(Gesture::Idle, |h| h.gesture(pose.0 == Gesture::Pinch));
            if pose.0 != gesture {
                *pose = (gesture, now);
            }
        }
    }

    fn progress(&self, gesture: Gesture, now: f64) -> Option<f32> {
        let duration = match gesture {
            Gesture::Fist => HOLD,
            Gesture::Wipe => WIPE_DELAY,
            _ => 0.,
        };
        self.poses
            .iter()
            .filter(|(pose, _)| *pose == gesture)
            .map(|(_, start)| {
                if duration == 0. {
                    1.
                } else {
                    ((now - start) / duration).clamp(0., 1.) as f32
                }
            })
            .reduce(f32::max)
    }

    pub fn paint(&self, p: &Painter, screen: Rect, layout: Layout, now: f64) {
        let (scale, top, ok) = self.geometry(screen);
        let at = |x, y| top + vec2(x - 400., y) * scale;
        let text = |x, y, align, label: &str, size, color| {
            p.text(
                at(x, y),
                align,
                label,
                FontId::proportional(size * scale),
                color,
            );
        };
        let center = Align2::CENTER_CENTER;
        text(400., 42., center, "Инструкция", 32., WHITE);
        let cards = [
            (
                Gesture::Pinch,
                "Рисовать",
                "Соедините большой и\nуказательный пальцы.",
            ),
            (
                Gesture::Wipe,
                "Стирать",
                "Выпрямите и сведите\nчетыре пальца.",
            ),
            (
                Gesture::Fist,
                "Очистить всё",
                "Сожмите кулак\nна 2 секунды.",
            ),
        ];
        for (i, (pose, title, caption)) in cards.into_iter().enumerate() {
            let x = 142. + i as f32 * 258.;
            let rect = Rect::from_center_size(at(x, 202.), vec2(246., 222.) * scale);
            p.rect_filled(rect, 16., DARK);
            if let Some(progress) = self.progress(pose, now) {
                p.rect_stroke(rect, 16., Stroke::new(2. * scale, GOLD), StrokeKind::Inside);
                let c = at(x + 95., 119.);
                if progress >= 1. {
                    p.circle_filled(c, 14. * scale, GOLD);
                    icon(p, c, 46. * scale, Icon::Tick, DARK);
                } else {
                    p.circle_stroke(
                        c,
                        11. * scale,
                        Stroke::new(3. * scale, Color32::from_gray(70)),
                    );
                    p.add(Shape::line(
                        (0..=48)
                            .map(|i| {
                                c + Vec2::angled(
                                    std::f32::consts::TAU * (i as f32 / 48. * progress - 0.25),
                                ) * 11.
                                    * scale
                            })
                            .collect(),
                        Stroke::new(3. * scale, GOLD),
                    ));
                }
            }
            hand(p, at(x, 157.), scale, pose);
            text(x, 229., center, title, 23., WHITE);
            for (line, label) in caption.lines().enumerate() {
                text(x, 264. + line as f32 * 23., center, label, 18., MUTED);
            }
        }

        let entries = [
            (Icon::Pen, "Меню"),
            (Icon::Color, "Цвет пера"),
            (Icon::Width, "Толщина"),
            (Icon::Laser, "Лазер"),
            (Icon::Screen, "Фон"),
            (Icon::Save, "Сохранить"),
        ];
        for (i, (glyph, title)) in entries.into_iter().enumerate() {
            let x = 74. + 258. * (i % 3) as f32;
            let y = 364. + 61. * (i / 3) as f32;
            let c = at(x, y);
            p.circle_filled(c, 19. * scale, DARK);
            if matches!(glyph, Icon::Color) {
                p.circle_filled(c, 9. * scale, GOLD);
            } else {
                icon(p, c, 49. * scale, glyph, GOLD);
            }
            text(x + 32., y, Align2::LEFT_CENTER, title, 21., WHITE);
        }
        let hover = self
            .pointers
            .iter()
            .filter_map(|p| p.position)
            .find(|&v| self.over_close(screen, layout, v));
        if let Some(button) = ok {
            let fill = if hover.is_some() { WHITE } else { GOLD };
            p.rect_filled(button, button.height() / 2., fill);
            p.text(
                button.center(),
                center,
                "OK",
                FontId::proportional(30. * scale),
                DARK,
            );
        } else {
            layout.help_button(p, true, hover);
        }
        for pos in self.pointers[..2].iter().filter_map(|p| p.position) {
            p.circle(pos, 6., GOLD, Stroke::new(2_f32, DARK));
        }
    }
}

// Each hand uses the same 100-unit coordinate system. Curves are drawn at
// the window's scale so the fingertips stay sharp on high-density screens.
fn hand(p: &Painter, origin: Pos2, scale: f32, pose: Gesture) {
    let at = |x, y| origin + vec2(x - 50., y - 50.) * scale;
    let stroke = Stroke::new(3.2 * scale, WHITE);
    let outline = |start: (f32, f32), curves: &[[f32; 6]]| {
        let mut points = vec![at(start.0, start.1)];
        for &[x1, y1, x2, y2, x, y] in curves {
            let curve = CubicBezierShape::from_points_stroke(
                [*points.last().unwrap(), at(x1, y1), at(x2, y2), at(x, y)],
                false,
                Color32::TRANSPARENT,
                stroke,
            );
            points.extend(curve.flatten(Some(0.2)).into_iter().skip(1));
        }
        p.add(Shape::line(points, stroke));
    };
    match pose {
        Gesture::Pinch => {
            outline(
                (48., 98.),
                &[
                    [46., 90., 32., 86., 24., 73.],
                    [20., 67., 14., 60., 14., 54.],
                    [14., 50., 18., 48., 22., 50.],
                    [27., 52., 30., 62., 36., 64.],
                    [42., 66., 44., 60., 41., 55.],
                    [39., 51., 35., 47., 31., 47.],
                    [27., 47., 24., 52., 19., 50.],
                    [13., 47., 17., 40., 23., 37.],
                    [33., 31., 39., 37., 46., 42.],
                    [48., 43., 49., 41., 48., 39.],
                    [44., 30., 37., 18., 36., 12.],
                    [34., 3., 46., 0., 49., 9.],
                    [53., 18., 57., 32., 60., 38.],
                    [61., 40., 64., 39., 64., 36.],
                    [64., 27., 59., 15., 58., 9.],
                    [57., 0., 70., -1., 72., 8.],
                    [75., 19., 77., 29., 77., 40.],
                    [77., 44., 80., 45., 82., 41.],
                    [85., 34., 87., 23., 89., 18.],
                    [92., 10., 103., 13., 101., 22.],
                    [100., 34., 95., 47., 93., 54.],
                    [90., 65., 94., 77., 85., 89.],
                    [83., 92., 83., 95., 83., 98.],
                ],
            );
            outline((36., 64.), &[[45., 67., 50., 73., 50., 80.]]);
        }
        Gesture::Wipe => {
            outline(
                (34., 97.),
                &[
                    [34., 78., 14., 77., 5., 48.],
                    [2., 39., 10., 37., 16., 43.],
                    [21., 48., 23., 54., 28., 56.],
                    [28., 46., 26., 25., 26., 16.],
                    [26., 7., 39., 7., 40., 16.],
                    [41., 24., 41., 34., 41., 43.],
                ],
            );
            outline(
                (40., 18.),
                &[
                    [40., 13., 40., 9., 41., 7.],
                    [43., 0., 54., 1., 55., 9.],
                    [56., 19., 56., 30., 56., 42.],
                ],
            );
            outline(
                (55., 17.),
                &[[55., 6., 69., 6., 70., 16.], [71., 24., 71., 35., 71., 45.]],
            );
            outline(
                (71., 30.),
                &[
                    [71., 20., 84., 20., 84., 30.],
                    [84., 42., 85., 56., 83., 66.],
                    [81., 81., 72., 80., 72., 97.],
                ],
            );
            outline((28., 56.), &[[36., 59., 41., 66., 41., 74.]]);
        }
        Gesture::Fist => {
            outline(
                (32., 97.),
                &[
                    [32., 81., 14., 79., 14., 53.],
                    [14., 38., 20., 33., 34., 33.],
                    [43., 33., 52., 34., 55., 38.],
                    [60., 46., 51., 52., 34., 51.],
                    [42., 55., 47., 62., 47., 70.],
                ],
            );
            outline(
                (22., 35.),
                &[
                    [22., 28., 21., 22., 25., 18.],
                    [31., 12., 40., 15., 40., 24.],
                    [40., 27., 40., 30., 40., 33.],
                ],
            );
            outline(
                (40., 22.),
                &[
                    [40., 7., 58., 7., 58., 21.],
                    [58., 34., 59., 46., 57., 53.],
                    [55., 61., 43., 61., 41., 51.],
                ],
            );
            outline(
                (58., 23.),
                &[
                    [58., 10., 75., 12., 75., 25.],
                    [75., 35., 76., 47., 74., 54.],
                    [72., 62., 60., 62., 57., 53.],
                ],
            );
            outline(
                (75., 31.),
                &[
                    [75., 19., 91., 20., 91., 32.],
                    [91., 37., 92., 49., 89., 55.],
                    [86., 62., 76., 61., 74., 54.],
                ],
            );
            outline((90., 51.), &[[91., 79., 73., 81., 73., 97.]]);
        }
        _ => {}
    }
}
