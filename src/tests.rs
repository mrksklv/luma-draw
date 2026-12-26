use super::*;
use crate::{board::Brush, gesture::Hand};
use egui::{Event, Modifiers, PointerButton, Pos2, pos2};

fn pinch(x: f32, gap: f32) -> Hand {
    let mut points = [pos2(x, 90.); 21];
    points[0] = pos2(x, 130.);
    points[5] = pos2(x - 30., 90.);
    points[17] = pos2(x + 30., 90.);
    points[4] = pos2(x - gap / 2., 40.);
    points[8] = pos2(x + gap / 2., 40.);
    Hand {
        points,
        depth: [0.; 21],
    }
}

fn ink(board: &Board, x: u32, y: u32) -> bool {
    board.ink.pixel(x, y).unwrap().alpha() > 0
}

#[test]
fn first_launch_is_per_user_and_manual_help_still_works() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("Пользователь").join("Luma");
    let ctx = Context::default();
    let mut first = Luma::new(&ctx, true);
    first.open_initial_guide(&dir);
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1088., 612.));
    let layout = Layout::new(rect);
    let ok = pos2(544., 555.);
    let x = pos2(58., 58.);
    let guide = first.guide.as_ref().unwrap();
    assert!(guide.over_close(rect, layout, ok));
    assert!(!guide.over_close(rect, layout, x));
    let mut input = egui::RawInput::default();
    input.events.push(Event::PointerButton {
        pos: ok,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input, |ctx| first.input(ctx, rect, false, 0.));
    assert!(first.guide.is_none());
    first.perform(Action::Guide, &ctx, &[Pointer::default(); 3]);
    let guide = first.guide.as_ref().unwrap();
    assert!(!guide.over_close(rect, layout, ok));
    assert!(guide.over_close(rect, layout, x));
    drop(first);

    let mut next = Luma::new(&ctx, true);
    next.open_initial_guide(&dir);
    assert!(next.guide.is_none());
    next.perform(Action::Guide, &ctx, &[Pointer::default(); 3]);
    assert!(next.guide.is_some());
    assert!(!first_launch(&dir)?);
    assert!(first_launch(&home.path().join("other"))?);
    Ok(())
}

#[test]
fn practicing_gestures_cannot_draw_or_clear_the_board() {
    let ctx = Context::default();
    let mut app = Luma::new(&ctx, true);
    let rect = Rect::from_min_size(Pos2::ZERO, app.size());
    app.board
        .mouse(Some(pos2(100., 100.)), false, Brush::default(), 0.);
    app.board.mouse(None, false, Brush::default(), 0.);
    let before = app.board.ink.clone();
    let mut fist = pinch(80., 10.);
    for i in [8, 12, 16, 20] {
        fist.points[i] = pos2(80., 125.);
    }
    fist.points[4] = fist.points[6];
    assert_eq!(fist.gesture(false), Gesture::Fist);
    app.perform(Action::Guide, &ctx, &[Pointer::default(); 3]);
    for (time, hand) in [
        (0., pinch(300., 2.)),
        (0.03, pinch(325., 2.)),
        (1., fist),
        (3.1, fist),
    ] {
        app.hands = [Some(hand), None];
        app.input(&ctx, rect, true, time);
    }
    assert!(app.guide.is_some());
    assert_eq!(app.board.ink.data(), before.data());
    assert_eq!(app.board.check_until, 0.);
    let mut input = egui::RawInput::default();
    input.events.push(Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input, |ctx| app.input(ctx, rect, false, 3.2));
    assert!(app.guide.is_none());
}

#[test]
fn pinch_hysteresis_and_depth() {
    assert_eq!(pinch(80., 28.).gesture(false), Gesture::Idle);
    assert_eq!(pinch(80., 28.).gesture(true), Gesture::Pinch);
    assert_eq!(pinch(80., 36.).gesture(true), Gesture::Uncertain);
    let mut hand = pinch(80., 3.);
    hand.depth[4] = 50.;
    assert_eq!(hand.gesture(false), Gesture::Idle);
}

#[test]
fn strokes_require_confirmation_and_do_not_bridge_long_gaps() {
    let mut board = Board::new(300, 160);
    let mut sample =
        |x, t| board.update([Some(pinch(x, 4.)), None], [false; 2], Brush::default(), t);
    for (x, t) in [
        (25., 0.),
        (40., 0.4),
        (65., 0.43),
        (95., 0.46),
        (190., 1.),
        (200., 1.04),
    ] {
        sample(x, t);
    }
    assert!(!ink(&board, 25, 40));
    assert!(ink(&board, 52, 40));
    assert!(!ink(&board, 130, 40));
    assert!(ink(&board, 190, 40));
}

#[test]
fn isolated_jump_and_toolbar_capture_leave_no_stray_line() {
    let mut b = Board::new(240, 160);
    for (i, x) in [70., 71., 185., 72., 73., 74.].into_iter().enumerate() {
        b.update(
            [Some(pinch(x, 1.)), None],
            [i == 5, false],
            Brush::default(),
            i as f64 / 30.,
        );
    }
    assert!(ink(&b, 71, 40));
    assert!(!ink(&b, 125, 40));
    assert!(!b.drawing(0, 0.18));
}

#[test]
fn wipe_is_delayed_and_matches_palm() {
    let mut b = Board::new(240, 160);
    let brush = Brush::default();
    b.mouse(Some(pos2(0., 90.)), false, brush, 0.);
    b.mouse(Some(pos2(230., 90.)), false, brush, 0.);
    b.mouse(None, false, brush, 0.);
    let mut hand = pinch(100., 100.);
    hand.points[4] = pos2(35., 80.);
    for (i, x) in [(8, 70.), (12, 90.), (16, 110.), (20, 130.)] {
        hand.points[i] = pos2(x, 30.);
    }
    assert_eq!(hand.gesture(false), Gesture::Wipe);
    b.update([Some(hand), None], [false; 2], brush, 0.);
    assert!(ink(&b, 100, 90));
    b.update([Some(hand), None], [false; 2], brush, 0.21);
    assert!(!ink(&b, 100, 90));
    assert!(ink(&b, 130, 90));
    b.history(false);
    assert!(ink(&b, 100, 90));
}

#[test]
fn fist_cancels_then_fires_once_and_clear_is_undoable() {
    let mut hand = pinch(80., 10.);
    for i in [8, 12, 16, 20] {
        hand.points[i] = pos2(80., 125.);
    }
    hand.points[4] = hand.points[6];
    assert_eq!(hand.gesture(false), Gesture::Fist);
    let mut b = Board::new(240, 160);
    b.mouse(Some(pos2(18., 18.)), false, Brush::default(), 0.);
    b.mouse(None, false, Brush::default(), 0.);
    for (time, h) in [
        (0., Some(hand)),
        (1.9, None),
        (2., Some(hand)),
        (3.9, Some(hand)),
    ] {
        b.update([h, None], [false; 2], Brush::default(), time);
    }
    assert!(ink(&b, 18, 18));
    b.update([Some(hand), None], [false; 2], Brush::default(), 4.01);
    assert!(!ink(&b, 18, 18));
    b.history(false);
    assert!(ink(&b, 18, 18));
    for t in [4.1, 6.2] {
        b.update([Some(hand), None], [false; 2], Brush::default(), t);
    }
    assert!(ink(&b, 18, 18));
}

#[test]
fn laser_never_enters_export() {
    let mut b = Board::new(100, 100);
    b.mouse(
        Some(pos2(50., 50.)),
        false,
        Brush {
            laser: true,
            ..Default::default()
        },
        0.,
    );
    assert_eq!(b.trail.len(), 1);
    let bg = RgbImage::from_pixel(100, 100, Rgb([255; 3]));
    assert_eq!(picture::composite(bg.clone(), &b.ink), bg);
}

#[test]
fn single_frame_drag_draws_full_path_and_undo_redo_work() {
    let mut app = Luma::new(&Context::default(), true);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let events = [
        button(pos2(100., 100.), true),
        Event::PointerMoved(pos2(200., 100.)),
        button(pos2(200., 200.), false),
    ];
    app.mouse_events(&events, Rect::from_min_size(Pos2::ZERO, app.size()), 0.);
    assert!(ink(&app.board, 150, 100) && ink(&app.board, 200, 150));
    assert!(!ink(&app.board, 150, 150));
    app.board.history(false);
    assert!(!ink(&app.board, 150, 100));
    app.board.history(true);
    assert!(ink(&app.board, 150, 100));
}

#[test]
fn menu_press_cannot_turn_into_stroke_until_release() {
    let mut menu = Menu::default();
    let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1000., 600.)));
    let route = |menu: &mut Menu, p, down, pressed| {
        let pointer = Pointer {
            position: Some(p),
            down,
            pressed,
        };
        menu.route(
            layout,
            [pointer, Pointer::default(), Pointer::default()],
            [false; 3],
            true,
        )
        .0[0]
    };
    assert!(!menu.hit(layout, pos2(383., 527.)));
    assert!(route(&mut menu, pos2(500., 527.), false, false));
    assert!(route(&mut menu, pos2(383., 527.), true, true));
    assert!(menu.brush.laser);
    assert!(route(&mut menu, pos2(300., 200.), true, false));
    assert!(!route(&mut menu, pos2(300., 200.), false, false));
    assert!(!menu.hit(layout, pos2(383., 527.)));
    menu.choose(View::Black);
    assert_eq!(menu.brush.color, Color32::WHITE);
}

#[test]
fn transparent_image_fits_and_png_round_trips() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("α.png");
    image::RgbaImage::from_pixel(12, 6, image::Rgba([255, 0, 0, 128])).save(&file)?;
    let bg = picture::load(&file, 100, 100)?;
    assert_eq!(bg.get_pixel(50, 5).0, [255; 3]);
    assert_eq!(bg.get_pixel(50, 50).0, [255, 127, 127]);
    let mut b = Board::new(100, 100);
    b.mouse(Some(pos2(50., 50.)), false, Brush::default(), 0.);
    picture::save_png(&file, &picture::composite(bg, &b.ink))?;
    assert_eq!(image::open(&file)?.into_rgb8().get_pixel(50, 50).0, [0; 3]);
    assert!(picture::save_png(&dir.path().join("α"), &RgbImage::new(1, 1)).is_err());
    assert_eq!(image::open(&file)?.into_rgb8().dimensions(), (100, 100));
    Ok(())
}

#[test]
fn erasing_blank_space_and_clearing_an_empty_board_preserve_redo() {
    let mut b = Board::new(240, 160);
    b.mouse(Some(pos2(40., 40.)), false, Brush::default(), 0.);
    b.mouse(None, false, Brush::default(), 0.);
    b.history(false);
    b.mouse(Some(pos2(80., 40.)), true, Brush::default(), 1.);
    b.clear(2.);
    b.history(true);
    assert!(ink(&b, 40, 40));
    b.dirty = None;
    b.mouse(Some(pos2(55., 60.)), false, Brush::default(), 3.);
    assert!(b.dirty.unwrap().width() < 20);
}

#[test]
fn a_missing_sample_cannot_release_a_held_toolbar_pinch() {
    let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1000., 600.)));
    let mut menu = Menu::default();
    let held = Pointer {
        position: Some(pos2(500., 527.)),
        down: true,
        pressed: true,
    };
    let absent = Pointer::default();
    menu.block(&[held, absent, absent]);
    menu.route(layout, [absent; 3], [false; 3], true);
    menu.route(layout, [held, absent, absent], [false; 3], true);
    assert!(!menu.brush.laser);
    let canvas = Pointer {
        position: Some(pos2(300., 200.)),
        ..held
    };
    assert!(
        menu.route(layout, [canvas, absent, absent], [false; 3], true)
            .0[0]
    );
    let released = Pointer {
        position: canvas.position,
        ..absent
    };
    assert!(
        !menu
            .route(layout, [released, absent, absent], [false; 3], true)
            .0[0]
    );
}

#[test]
fn a_distant_hand_cannot_finish_another_hands_clear() {
    let mut hand = pinch(80., 10.);
    for i in [8, 12, 16, 20] {
        hand.points[i] = pos2(80., 125.);
    }
    hand.points[4] = hand.points[6];
    let mut b = Board::new(500, 160);
    b.update([Some(hand), None], [false; 2], Brush::default(), 0.);
    b.update([Some(hand), None], [false; 2], Brush::default(), 1.96);
    for p in &mut hand.points {
        p.x += 300.;
    }
    b.update([Some(hand), None], [false; 2], Brush::default(), 2.03);
    assert_eq!(b.progress, Some(0.));
    assert_eq!(b.check_until, 0.);
}

#[test]
fn camera_crop_and_reconnect_keep_ink_and_cursor_aligned() {
    let frame = RgbImage::new(640, 480);
    let mut hand = pinch(320., 4.);
    for p in &mut hand.points {
        p.y += 200.;
    }
    let (image, hands) = camera::preview(&frame, [Some(hand), None], None);
    assert_eq!(image.dimensions(), (538, 404));
    assert_eq!(hands[0].unwrap().cursor(), pos2(269., 202.));
    let (image, hands) = camera::preview(&frame, [Some(hand), None], Some((1280, 720)));
    assert_eq!(image.dimensions(), (1280, 720));
    assert!(hands[0].unwrap().cursor().distance(pos2(640., 360.)) < 2.);
}

#[test]
fn two_hands_draw_independent_strokes() {
    let mut b = Board::new(400, 200);
    for i in 0..5 {
        let x = i as f32 * 12.;
        b.update(
            [Some(pinch(30. + x, 3.)), Some(pinch(365. - x, 4.))],
            [false; 2],
            Brush::default(),
            i as f64 / 30.,
        );
    }
    assert!(ink(&b, 45, 40) && ink(&b, 350, 40));
    assert!(!ink(&b, 180, 40));
}
