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
    poses: [(Gesture, f64); 2],
    pointers: [Pointer; 3],
}

impl Guide {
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

    pub fn paint(&self, p: &Painter, screen: Rect, layout: Layout, camera: bool, now: f64) {
        let scale = (screen.size() / vec2(800., 480.)).min_elem().min(1.35);
        let at = |x, y| screen.center() + vec2(x - 400., y - 240.) * scale;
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
        text(400., 29., center, "Как рисовать", 30., WHITE);
        let hint = if camera {
            "Повторите жест. Он подсветится, а рисунок не изменится."
        } else {
            "Для жестов выберите значок экрана, затем камеру."
        };
        text(400., 64., center, hint, 19., MUTED);
        let cards = [
            (
                Gesture::Pinch,
                "Рисовать",
                "Соедините большой и\nуказательный пальцы.",
            ),
            (
                Gesture::Wipe,
                "Стирать",
                "Четыре прямых пальца\nвместе. Ведите ладонью.",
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

        let rows = [
            (
                Icon::Pen,
                "Наведите курсор между пальцами на панель внизу. Выбор — щипком.",
            ),
            (Icon::Width, "Меняйте толщину, двигая ползунок щипком."),
            (
                Icon::Laser,
                "Лазер гаснет за 2 с. Выберите цвет для возврата к перу.",
            ),
            (
                Icon::Screen,
                "Меняйте фон без потери рисунка — камера, доска или картинка.",
            ),
            (
                Icon::Save,
                "Сохранить без лазера — стрелка вверху. Снимок с камеры через 2 с.",
            ),
        ];
        for (i, (glyph, label)) in rows.into_iter().enumerate() {
            let y = 334. + i as f32 * 26.;
            icon(p, at(41., y), 43. * scale, glyph, GOLD);
            text(66., y, Align2::LEFT_CENTER, label, 18., WHITE);
        }
        let keys = if cfg!(target_os = "macos") {
            "Левая кнопка рисует   ·   Правая стирает   ·   Cmd + Z отменяет   ·   Esc закрывает"
        } else {
            "Левая кнопка рисует   ·   Правая стирает   ·   Ctrl + Z отменяет   ·   Esc закрывает"
        };
        text(400., 465., center, keys, 17., MUTED);
        let hover = self
            .pointers
            .iter()
            .filter_map(|p| p.position)
            .find(|&v| layout.over_help(v));
        layout.help_button(p, true, hover);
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
    let accent = Stroke::new(3.5 * scale, GOLD);
    match pose {
        Gesture::Pinch => {
            outline(
                (34., 97.),
                &[
                    [34., 76., 7., 76., 7., 51.],
                    [7., 44., 11., 40., 18., 41.],
                    [25., 42., 31., 53., 40., 51.],
                    [47., 49., 41., 35., 34., 32.],
                    [28., 30., 22., 42., 16., 41.],
                    [8., 40., 11., 31., 16., 27.],
                    [25., 18., 34., 13., 45., 24.],
                    [48., 27., 50., 32., 51., 36.],
                    [50., 27., 47., 14., 48., 8.],
                    [49., 0., 59., 0., 61., 8.],
                    [63., 17., 63., 30., 64., 37.],
                    [66., 28., 67., 16., 69., 11.],
                    [72., 4., 82., 7., 81., 15.],
                    [80., 24., 78., 37., 77., 43.],
                    [81., 37., 84., 29., 87., 26.],
                    [92., 21., 100., 26., 97., 34.],
                    [91., 51., 89., 59., 85., 70.],
                    [82., 80., 71., 84., 71., 97.],
                ],
            );
            outline((40., 51.), &[[48., 51., 55., 56., 56., 64.]]);
            p.circle_stroke(at(16., 41.), 10. * scale, accent);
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
            for side in [-1., 1.] {
                let x = 55. + side * 38.;
                let tip = at(x, 24.);
                p.line_segment([tip, at(x + side * 13., 24.)], accent);
                p.add(Shape::line(
                    vec![at(x + side * 6., 18.), tip, at(x + side * 6., 30.)],
                    accent,
                ));
            }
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
            p.add(Shape::line(
                vec![at(21., 35.), at(28., 33.), at(40., 33.), at(50., 35.)],
                accent,
            ));
        }
        _ => {}
    }
}
