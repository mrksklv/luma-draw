use eframe::egui::{Pos2, Vec2};

pub const BASES: [usize; 4] = [5, 9, 13, 17];
const TIPS: [usize; 4] = [8, 12, 16, 20];

#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub points: [Pos2; 21],
    pub depth: [f32; 21],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gesture {
    #[default]
    Idle,
    Pinch,
    Uncertain,
    Wipe,
    Fist,
}

#[derive(Clone, Copy, Debug)]
pub struct Capsule {
    pub a: Pos2,
    pub b: Pos2,
    pub width: f32,
}

impl Hand {
    pub fn cursor(&self) -> Pos2 {
        self.points[4].lerp(self.points[8], 0.5)
    }

    pub fn center(&self) -> Pos2 {
        (BASES
            .iter()
            .fold(Vec2::ZERO, |v, &i| v + self.points[i].to_vec2())
            / 4.)
            .to_pos2()
    }

    fn distance(&self, a: usize, b: usize) -> f32 {
        self.points[a]
            .distance(self.points[b])
            .hypot(self.depth[a] - self.depth[b])
    }

    pub fn scale(&self) -> f32 {
        self.distance(5, 17).max(0.75 * self.distance(0, 9)).max(1.)
    }

    pub fn gesture(&self, drawing: bool) -> Gesture {
        let scale = self.scale();
        let pinch = self.distance(4, 8);
        let thumb = self.distance(4, 6);
        let extension = |i| self.distance(0, i) - self.distance(0, i - 2);
        if thumb < 0.55 * scale && thumb < pinch && TIPS.iter().all(|&i| extension(i) < 0.) {
            Gesture::Fist
        } else if pinch < scale * if drawing { 0.56 } else { 0.41 } {
            Gesture::Pinch
        } else if self.distance(8, 20) < 1.25 * scale
            && TIPS.iter().all(|&i| extension(i) > 0.35 * scale)
        {
            Gesture::Wipe
        } else if drawing && pinch < 0.70 * scale {
            Gesture::Uncertain
        } else {
            Gesture::Idle
        }
    }

    pub fn eraser(&self) -> Capsule {
        let p = &self.points;
        let direction =
            (p[8] - p[5]) + 2. * (p[12] - p[9]) + 2. * (p[16] - p[13]) + (p[20] - p[17]);
        let axis = direction.normalized() * (0.34 * p[9].distance(p[0]));
        Capsule {
            a: self.center() - axis,
            b: self.center() + axis,
            width: (0.78 * p[5].distance(p[17])).max(1.),
        }
    }
}
