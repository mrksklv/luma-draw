#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod board;
mod camera;
mod gesture;
mod guide;
mod menu;
mod picture;
mod render;
#[cfg(test)]
mod tests;
mod tracker;

use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use eframe::egui::{self, Color32, Context, Key, Rect, Vec2, ViewportCommand, vec2};
use image::{Rgb, RgbImage};
use rfd::{FileDialog, MessageDialog, MessageLevel};

use board::{Board, HOLD};
use camera::Feed;
use gesture::Gesture;
use menu::{Action, Layout, Menu, Pointer, View};
use render::Textures;
use tracker::Hands;

fn state_dir() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::home_dir().map(|home| home.join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = std::env::home_dir().map(|home| home.join(".local/state"));
    base.filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("Luma"))
}

fn first_launch(dir: &std::path::Path) -> std::io::Result<bool> {
    std::fs::create_dir_all(dir)?;
    // Atomic even if two copies of the app start at the same time.
    match std::fs::File::create_new(dir.join("guide-seen")) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

fn main() -> eframe::Result {
    let board_only = std::env::args_os().any(|arg| arg == "--board");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1088., 612.])
            .with_min_inner_size([440., 300.])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/luma.png"))
                    .expect("embedded Luma icon"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Luma",
        options,
        Box::new(move |cc| {
            let mut app = Luma::new(&cc.egui_ctx, board_only);
            if let Some(dir) = state_dir() {
                app.open_initial_guide(&dir);
            }
            Ok(Box::new(app))
        }),
    )
}

struct Luma {
    feed: Option<Feed>,
    waiting: bool,
    error: Option<String>,
    camera: Option<RgbImage>,
    picture: Option<RgbImage>,
    board: Board,
    menu: Menu,
    guide: Option<guide::Guide>,
    textures: Textures,
    hands: Hands,
    pinches: [bool; 2],
    erasing: bool,
    photo: Option<Instant>,
    last_frame: Option<Instant>,
    resume: Instant,
    start: Instant,
}

impl Luma {
    fn new(ctx: &Context, board_only: bool) -> Self {
        let start = Instant::now();
        let mut menu = Menu::default();
        if board_only {
            menu.choose(View::White);
        }
        Self {
            feed: (!board_only).then(|| Feed::start(ctx.clone(), None)),
            waiting: !board_only,
            error: None,
            camera: None,
            picture: None,
            board: Board::new(1280, 720),
            menu,
            guide: None,
            textures: Textures::default(),
            hands: [None; 2],
            pinches: [false; 2],
            erasing: false,
            photo: None,
            last_frame: None,
            resume: start,
            start,
        }
    }

    fn open_initial_guide(&mut self, dir: &std::path::Path) {
        match first_launch(dir) {
            Ok(true) => self.guide = Some(guide::Guide::default()),
            Ok(false) => {}
            Err(e) => eprintln!("Could not save guide state: {e}"),
        }
    }

    fn size(&self) -> Vec2 {
        vec2(
            self.board.ink.width() as f32,
            self.board.ink.height() as f32,
        )
    }

    fn receive(&mut self, ctx: &Context) -> bool {
        let Some(result) = self.feed.as_ref().and_then(Feed::take) else {
            return false;
        };
        let frame = match result {
            Ok(f) if f.captured >= self.resume => f,
            Ok(_) => return false,
            Err(e) => {
                self.error = Some(
                    match e.downcast_ref::<cameras::Error>() {
                        Some(cameras::Error::PermissionDenied) => {
                            "Allow camera access in privacy settings"
                        }
                        Some(cameras::Error::DeviceInUse) => "Close other apps using your camera",
                        Some(cameras::Error::StreamEnded | cameras::Error::Timeout) => {
                            "Camera disconnected"
                        }
                        _ => "Camera unavailable",
                    }
                    .to_owned(),
                );
                eprintln!("Camera stopped: {e:#}");
                self.feed = None;
                self.camera = None;
                self.textures.camera = None;
                self.hands = [None; 2];
                self.photo = None;
                self.waiting = false;
                self.board.reset_input();
                if self.menu.view == View::Camera {
                    self.menu.choose(View::White);
                }
                return false;
            }
        };
        let (w, h) = frame.image.dimensions();
        if self.waiting {
            self.board = Board::new(w, h);
            self.waiting = false;
        }
        if self
            .last_frame
            .is_some_and(|last| frame.captured.duration_since(last) > Duration::from_millis(250))
        {
            self.board.reset_input();
        }
        self.last_frame = Some(frame.captured);
        self.hands = frame.hands;
        self.textures.set_camera(ctx, &frame.image);
        self.camera = Some(frame.image);
        true
    }

    fn export(&self, view: View) -> Result<()> {
        let Some(path) = FileDialog::new()
            .set_title("Export drawing")
            .add_filter("PNG", &["png"])
            .set_file_name("Luma.png")
            .save_file()
        else {
            return Ok(());
        };
        let background = match view {
            View::Camera => self.camera.clone().context("Camera unavailable")?,
            View::Image => self.picture.clone().context("Open an image first")?,
            View::Black | View::White => {
                let v = if view == View::White { 255 } else { 0 };
                RgbImage::from_pixel(self.board.ink.width(), self.board.ink.height(), Rgb([v; 3]))
            }
        };
        picture::save_png(&path, &picture::composite(background, &self.board.ink))
    }

    fn import(&mut self, ctx: &Context) -> Result<()> {
        let Some(path) = FileDialog::new()
            .set_title("Present image")
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"],
            )
            .pick_file()
        else {
            return Ok(());
        };
        let image = picture::load(&path, self.board.ink.width(), self.board.ink.height())?;
        self.textures.set_picture(ctx, &image);
        self.picture = Some(image);
        self.menu.choose(View::Image);
        Ok(())
    }

    fn perform(&mut self, action: Action, ctx: &Context, pointers: &[Pointer; 3]) {
        self.board.reset_input();
        self.menu.block(pointers);
        let result = match action {
            Action::Guide => {
                self.guide = Some(guide::Guide::default());
                ctx.request_repaint();
                return;
            }
            Action::Retry => {
                if self.feed.is_none() {
                    let size = (self.board.ink.width(), self.board.ink.height());
                    self.feed = Some(Feed::start(ctx.clone(), Some(size)));
                    self.error = None;
                }
                self.menu.choose(View::Camera);
                return;
            }
            Action::Import => self.import(ctx).context("Could not open image"),
            Action::Export(View::Camera) if self.photo.is_none() && self.camera.is_some() => {
                self.photo = Some(Instant::now());
                return;
            }
            Action::Export(view) => self.export(view).context("Could not save PNG"),
        };
        if let Err(e) = result {
            MessageDialog::new()
                .set_level(MessageLevel::Error)
                .set_title("Luma")
                .set_description(format!("{e:#}"))
                .show();
        }
        self.photo = None;
        self.resume = Instant::now();
        self.hands = [None; 2];
        ctx.request_repaint();
    }

    fn mouse_events(&mut self, events: &[egui::Event], rect: Rect, now: f64) {
        use egui::{Event, PointerButton};
        let scale = self.size().x / rect.width();
        let project = |p: egui::Pos2| ((p - rect.min) * scale).to_pos2();
        let brush = self.menu.brush;
        // A whole drag can arrive between two repaints. Preserve intermediate
        // positions, and only start strokes on a press inside the canvas.
        for event in events {
            match *event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    ..
                } if matches!(button, PointerButton::Primary | PointerButton::Secondary)
                    && rect.contains(pos)
                    && !self.menu.hit(Layout::new(rect), pos) =>
                {
                    self.erasing = button == PointerButton::Secondary;
                    self.board
                        .mouse(Some(project(pos)), self.erasing, brush, now);
                }
                Event::PointerMoved(pos) if self.board.mouse_active() => {
                    self.board.mouse(
                        rect.contains(pos).then(|| project(pos)),
                        self.erasing,
                        brush,
                        now,
                    );
                }
                Event::PointerButton {
                    pos,
                    pressed: false,
                    ..
                } if self.board.mouse_active() => {
                    self.board
                        .mouse(Some(project(rect.clamp(pos))), self.erasing, brush, now);
                    self.board.mouse(None, false, brush, now);
                }
                Event::PointerGone | Event::WindowFocused(false) => {
                    self.board.mouse(None, false, brush, now)
                }
                _ => {}
            }
        }
    }

    fn input(&mut self, ctx: &Context, rect: Rect, fresh: bool, now: f64) {
        let scale = rect.width() / self.size().x;
        let mut pointers = [Pointer::default(); 3];
        for (i, hand) in self.hands.iter().enumerate() {
            if let Some(h) = hand {
                let down = h.gesture(self.pinches[i]) == Gesture::Pinch;
                pointers[i] = Pointer {
                    position: Some(rect.min + h.cursor().to_vec2() * scale),
                    down,
                    pressed: fresh && down && !self.pinches[i],
                };
                self.pinches[i] = down;
            }
        }
        pointers[2] = ctx.input(|i| {
            let pressed = i.pointer.primary_pressed();
            let position = if pressed || i.pointer.secondary_pressed() {
                i.events.iter().find_map(|e| match e {
                    egui::Event::PointerButton {
                        pos, pressed: true, ..
                    } => Some(*pos),
                    _ => None,
                })
            } else {
                i.pointer.hover_pos()
            };
            Pointer {
                position,
                down: i.pointer.primary_down(),
                pressed,
            }
        });
        if let Some(start) = self.photo {
            self.menu.block(&pointers);
            if fresh
                && self
                    .last_frame
                    .is_some_and(|time| time.saturating_duration_since(start).as_secs_f64() >= HOLD)
            {
                self.perform(Action::Export(View::Camera), ctx, &pointers);
            }
            return;
        }
        let layout = Layout::new(rect);
        let help_key = ctx.input(|i| i.key_pressed(Key::F1));
        if let Some(guide) = &mut self.guide {
            let close = pointers
                .iter()
                .any(|p| p.pressed && p.position.is_some_and(|v| layout.over_help(v)));
            if help_key || close || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.guide = None;
                self.menu.block(&pointers);
                self.board.reset_input();
                ctx.request_repaint();
            } else {
                guide.update(self.hands, pointers, now);
            }
            return;
        }
        if help_key {
            self.perform(Action::Guide, ctx, &pointers);
            return;
        }
        let drawing = [
            self.board.drawing(0, now),
            self.board.drawing(1, now),
            self.board.mouse_active(),
        ];
        let old_laser = self.menu.brush.laser;
        let (mut captured, mut action) =
            self.menu
                .route(layout, pointers, drawing, self.camera.is_some());
        if old_laser != self.menu.brush.laser {
            self.board.reset_input();
        }
        let command = |key| ctx.input(|i| i.modifiers.command && i.key_pressed(key));
        if command(Key::O) {
            action = Some(Action::Import);
        }
        if command(Key::S) {
            action = Some(Action::Export(self.menu.view));
        }
        if let Some(action) = action {
            self.perform(action, ctx, &pointers);
            return;
        }
        if command(Key::Z) || command(Key::Y) {
            self.board
                .history(command(Key::Y) || ctx.input(|i| i.modifiers.shift));
            self.menu.block(&pointers);
            return;
        }
        if ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::C)) {
            self.board.clear(now);
            self.menu.block(&pointers);
            return;
        }
        if !captured[2] || drawing[2] {
            ctx.input(|i| self.mouse_events(&i.events, rect, now));
        }
        if fresh {
            for i in 0..2 {
                if let Some(hand) = self.hands[i]
                    && !drawing[i]
                    && !pointers[i].down
                {
                    captured[i] |= self
                        .menu
                        .covers_palm(layout, rect.min + hand.center().to_vec2() * scale);
                }
            }
            self.board
                .update(self.hands, [captured[0], captured[1]], self.menu.brush, now);
        }
    }
}

impl eframe::App for Luma {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| {
            i.key_pressed(Key::Q)
                || (self.guide.is_none() && i.key_pressed(Key::Escape))
                || (i.modifiers.command && i.key_pressed(Key::W))
        }) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let fresh = self.receive(ctx);
        let now = self.start.elapsed().as_secs_f64();
        let screen = ctx.content_rect();
        let scale = (screen.size() / self.size()).min_elem();
        let rect = Rect::from_center_size(screen.center(), self.size() * scale);
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(screen, 0., Color32::from_rgb(19, 18, 21));
        if self.waiting && self.guide.is_none() {
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Starting camera…   Press B to use the board",
                egui::FontId::proportional(18.),
                Color32::WHITE,
            );
            if ctx.input(|i| i.key_pressed(Key::B)) {
                self.waiting = false;
                self.feed = None;
                self.menu.choose(View::White);
                ctx.request_repaint();
            }
            return;
        }
        self.input(ctx, rect, fresh, now);
        if let Some(guide) = &self.guide {
            let area = Rect::from_center_size(rect.center(), vec2(rect.width(), screen.height()));
            guide.paint(&painter, area, Layout::new(rect), now);
        } else {
            self.paint(&painter.with_clip_rect(rect), rect, now);
        }
    }
}
