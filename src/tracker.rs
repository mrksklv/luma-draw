//! Detect palms on the full frame, then follow each hand in a rotated square.
//! The slots stay attached to hands across frames, even if handedness flips.
use crate::gesture::Hand;
use anyhow::Result;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use image::RgbImage;
use rten::Model;
use rten_tensor::{NdTensor, TensorView};

pub type Hands = [Option<Hand>; 2];

pub struct Tracker {
    palms: Model,
    landmarks: Model,
    previous: Hands,
    scan_in: u8,
}

#[derive(Clone, Copy)]
struct Region {
    center: Pos2,
    down: Vec2,
    side: f32,
}

impl Region {
    fn project(&self, offset: Vec2) -> Pos2 {
        self.center + self.down * offset.y + vec2(self.down.y, -self.down.x) * offset.x
    }

    fn follow(hand: &Hand) -> Self {
        let p = &hand.points;
        let down = (p[0] - p[9].lerp(p[5].lerp(p[13], 0.5), 0.5)).normalized();
        let right = vec2(down.y, -down.x);
        let mut bounds = Rect::NOTHING;
        for point in p {
            let v = point.to_vec2();
            bounds.extend_with(pos2(v.dot(right), v.dot(down)));
        }
        let center = bounds.center();
        Self {
            center: (right * center.x + down * (center.y - 0.1 * bounds.height())).to_pos2(),
            down,
            side: 1.65 * bounds.size().max_elem(),
        }
    }

    // Sample in the camera coordinate system with black padding at the edges.
    fn tensor(&self, frame: &RgbImage, size: usize) -> NdTensor<f32, 4> {
        let step = self.side / size as f32;
        let mut data = vec![0.; size * size * 3];
        let (w, h) = frame.dimensions();
        for (i, dst) in data.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let uv = vec2((i % size) as f32, (i / size) as f32) + Vec2::splat(0.5);
            let p = self.project(uv * step - Vec2::splat(self.side * 0.5)) - Vec2::splat(0.5);
            if p.x < 0. || p.y < 0. || p.x >= (w - 1) as f32 || p.y >= (h - 1) as f32 {
                continue;
            }
            let (x, y) = (p.x as u32, p.y as u32);
            let (dx, dy) = (p.x - x as f32, p.y - y as f32);
            let row = |r, c: usize| {
                frame.get_pixel(x, r)[c] as f32 * (1. - dx)
                    + frame.get_pixel(x + 1, r)[c] as f32 * dx
            };
            for (c, value) in dst.iter_mut().enumerate() {
                *value = (row(y, c) * (1. - dy) + row(y + 1, c) * dy) / 255.;
            }
        }
        NdTensor::from_data([1, size, size, 3], data)
    }
}

impl Tracker {
    pub fn new() -> Result<Self> {
        Ok(Self {
            palms: Model::load_static_slice(include_bytes!(
                "../models/palm_detection_mediapipe_2023feb.onnx"
            ))?,
            landmarks: Model::load_static_slice(include_bytes!(
                "../models/handpose_estimation_mediapipe_2023feb.onnx"
            ))?,
            previous: [None; 2],
            scan_in: 0,
        })
    }

    fn detect(&self, frame: &RgbImage) -> Result<Vec<Region>> {
        let (w, h) = frame.dimensions();
        let full = Region {
            center: pos2(w as f32 / 2., h as f32 / 2.),
            side: w.max(h) as f32,
            down: Vec2::Y,
        };
        let input = full.tensor(frame, 192);
        let model = &self.palms;
        let outputs = model.run(
            vec![(model.input_ids()[0], input.into())],
            model.output_ids(),
            None,
        )?;
        let boxes = TensorView::<f32>::try_from(&outputs[0])?;
        let scores = TensorView::<f32>::try_from(&outputs[1])?;
        let mut candidates = Vec::new();
        let scale = full.side / 192.;
        for (i, &score) in scores.data().unwrap().iter().enumerate() {
            if score < -0.62 {
                continue;
            } // sigmoid(score) < 0.35
            // Two anchors per 8px cell, then six per 16px cell.
            let (cell, stride) = if i < 1152 {
                (i / 2, 8)
            } else {
                ((i - 1152) / 6, 16)
            };
            let cols = 192 / stride;
            let anchor = (vec2((cell % cols) as f32, (cell / cols) as f32) + Vec2::splat(0.5))
                * stride as f32
                - Vec2::splat(96.);
            let b = &boxes.data().unwrap()[i * 18..][..18];
            let at = |j: usize| full.project((anchor + vec2(b[j], b[j + 1])) * scale);
            let down = (at(4) - at(8)).normalized();
            let size = b[2].max(b[3]) * scale;
            let center = at(0);
            let roi = Region {
                center: center - down * (0.5 * size),
                down,
                side: size * 2.6,
            };
            candidates.push((
                score,
                Rect::from_center_size(center, Vec2::splat(size)),
                roi,
            ));
        }
        candidates.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let mut seen: Vec<Rect> = Vec::new();
        let mut regions = Vec::new();
        for (_, rect, roi) in candidates {
            if seen.iter().any(|other| {
                let overlap = other.intersect(rect).size().max(Vec2::ZERO);
                let area = overlap.x * overlap.y;
                area > 0.3 * (other.area() + rect.area() - area)
            }) {
                continue;
            }
            seen.push(rect);
            regions.push(roi);
            if regions.len() == 4 {
                break;
            }
        }
        Ok(regions)
    }

    fn locate(&self, frame: &RgbImage, roi: Region) -> Result<Option<Hand>> {
        let model = &self.landmarks;
        let input = roi.tensor(frame, 224);
        let outputs = model.run(
            vec![(model.input_ids()[0], input.into())],
            &model.output_ids()[..2],
            None,
        )?;
        let confidence = TensorView::<f32>::try_from(&outputs[1])?.data().unwrap()[0];
        if confidence < 0.55 {
            return Ok(None);
        }
        let coords = TensorView::<f32>::try_from(&outputs[0])?;
        let xyz = coords.data().unwrap();
        let scale = roi.side / 224.;
        let hand = Hand {
            points: std::array::from_fn(|i| {
                roi.project(vec2(xyz[3 * i] - 112., xyz[3 * i + 1] - 112.) * scale)
            }),
            depth: std::array::from_fn(|i| xyz[3 * i + 2] * scale * 0.65),
        };
        Ok((hand.scale() > 5.).then_some(hand))
    }

    pub fn track(&mut self, frame: &RgbImage) -> Result<Hands> {
        let mut hands: Hands = [None; 2];
        for (i, old) in self.previous.iter().enumerate() {
            if let Some(old) = old {
                hands[i] = self.locate(frame, Region::follow(old))?;
                if hands[i].is_none() {
                    self.scan_in = 0;
                }
            }
        }
        if let [Some(a), Some(b)] = hands
            && a.center().distance(b.center()) < 0.65 * a.scale().min(b.scale())
        {
            // Overlapping crops can lock onto the same visible hand. Keep the
            // track with less displacement and search for the missing palm.
            let movement = |i: usize, h: Hand| {
                self.previous[i].map_or(f32::INFINITY, |old| old.center().distance(h.center()))
            };
            let duplicate = if movement(0, a) > movement(1, b) {
                0
            } else {
                1
            };
            hands[duplicate] = None;
            self.scan_in = 0;
        }
        if hands.iter().any(Option::is_none) && self.scan_in == 0 {
            for region in self.detect(frame)? {
                if hands
                    .iter()
                    .flatten()
                    .any(|h| h.center().distance(region.center) < 0.32 * region.side)
                {
                    continue;
                }
                let Some(hand) = self.locate(frame, region)? else {
                    continue;
                };
                if hands
                    .iter()
                    .flatten()
                    .any(|h| h.center().distance(hand.center()) < 0.7 * h.scale())
                {
                    continue;
                }
                let slot = (0..2)
                    .filter(|&i| hands[i].is_none())
                    .min_by(|&a, &b| {
                        let distance = |i: usize| {
                            self.previous[i]
                                .map_or(f32::INFINITY, |h| h.center().distance(hand.center()))
                        };
                        distance(a).total_cmp(&distance(b))
                    })
                    .unwrap();
                hands[slot] = Some(hand);
                if hands.iter().all(Option::is_some) {
                    break;
                }
            }
            self.scan_in = if hands.iter().any(Option::is_some) {
                5
            } else {
                0
            };
        } else {
            self.scan_in = self.scan_in.saturating_sub(1);
        }
        self.previous = hands;
        Ok(hands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blank_frame_has_no_hands() {
        let mut tracker = Tracker::new().unwrap();
        let frame = RgbImage::new(640, 480);
        assert!(tracker.track(&frame).unwrap().iter().all(Option::is_none));
    }

    #[test]
    #[ignore = "requires MediaPipe test photos in LUMA_FIXTURES"]
    fn moving_hand_recovers_after_occlusion() -> Result<()> {
        let dir = std::path::PathBuf::from(std::env::var("LUMA_FIXTURES")?);
        let photo = image::open(dir.join("victory.jpg"))?.into_rgb8();
        let mut tracker = Tracker::new()?;
        let empty = RgbImage::new(960, 540);
        for i in 0..28 {
            if (12..15).contains(&i) {
                assert!(tracker.track(&empty)?.iter().all(Option::is_none));
                continue;
            }
            let mut frame = empty.clone();
            let offset = 40 + i * 19;
            image::imageops::replace(&mut frame, &photo, offset, 80);
            let hands = tracker.track(&frame)?;
            assert_eq!(hands.iter().flatten().count(), 1, "frame {i}");
            let hand = hands.into_iter().flatten().next().unwrap();
            assert!(
                (hand.center().x - offset as f32 - 151.).abs() < 25.,
                "frame {i}"
            );
            if i == 4 {
                // Force two crops onto the same palm as can happen when hands cross.
                tracker.previous = [Some(hand); 2];
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires MediaPipe test photos in LUMA_FIXTURES"]
    fn photos() -> Result<()> {
        let dir = std::path::PathBuf::from(std::env::var("LUMA_FIXTURES")?);
        for (name, count) in [
            ("victory", 1),
            ("fist", 1),
            ("pointing_up", 1),
            ("left_hands", 2),
            ("right_hands", 2),
        ] {
            let mut tracker = Tracker::new()?;
            let frame = image::open(dir.join(format!("{name}.jpg")))?.into_rgb8();
            let start = std::time::Instant::now();
            let mut first = [None; 2];
            for i in 0..30 {
                let hands = tracker.track(&frame)?;
                if i == 0 {
                    first = hands;
                }
                for (hand, original) in hands
                    .iter()
                    .zip(first)
                    .filter_map(|(h, o)| h.as_ref().zip(o))
                {
                    assert!(
                        (0.8..1.2).contains(&(hand.scale() / original.scale())),
                        "{name} drift at {i}"
                    );
                    assert!(hand.center().distance(original.center()) < original.scale() * 0.2);
                    if name == "fist" {
                        assert_eq!(hand.gesture(false), crate::gesture::Gesture::Fist);
                    }
                }
                if i == 0 || i == 29 {
                    println!(
                        "{name} {i} {:?}",
                        hands.map(|h| h.map(|h| (h.center(), h.scale(), h.gesture(false))))
                    );
                }
                assert_eq!(hands.iter().flatten().count(), count, "{name} frame {i}");
            }
            println!("{name} mean {:?}", start.elapsed() / 30);
        }
        Ok(())
    }
}
