"""Start Luma and coordinate one mirrored camera frame at a time."""

from argparse import ArgumentParser
from time import monotonic

import cv2
import mediapipe as mp
import numpy as np

from board import HOLD, PEN_GAP, YELLOW, Board
from gestures import gesture, pinch_center
from ui import Window

PREVIEW_MARGIN = 0.08


def render_preview(frame, window, board, hands):
    view = window.menu.view
    if view == "Camera":
        return board.update(frame, hands)

    h, w = frame.shape[:2]
    margin = max(1, min(w, h) // 40)
    inset = cv2.resize(frame, (w // 5, h // 5), interpolation=cv2.INTER_AREA)
    if view == "Image":
        frame[:] = window.background
    else:
        frame[:] = 255 if view == "White" else 0
    x, y = w - margin - w // 5, h - margin - h // 5
    frame[y : h - margin, x : w - margin] = inset
    cv2.rectangle(
        frame, (x, y), (w - margin - 1, h - margin - 1), (100, 100, 100), 2
    )
    result = board.update(frame, hands)
    for side, points in hands.items():
        if (
            side not in board.pens
            and side not in board.wipes
            and side not in board.fists
        ):
            center = tuple(pinch_center(points).astype(int))
            cv2.circle(frame, center, 8, (32, 32, 32), -1, cv2.LINE_AA)
            cv2.circle(frame, center, 6, YELLOW, -1, cv2.LINE_AA)
    return result


def read_frame(camera):
    ok, frame = camera.read()
    if not ok:
        raise SystemExit(
            "Cannot read the camera. Check camera access and try again."
        )
    return cv2.flip(frame, 1)


def track_hands(tracker, frame, left, top):
    """Track on the full frame, then shift the origin to the cropped preview."""
    height, width = frame.shape[:2]
    result = tracker.process(cv2.cvtColor(frame, cv2.COLOR_BGR2RGB))
    hands = {}
    for label, hand in zip(
        result.multi_handedness or [], result.multi_hand_landmarks or []
    ):
        # Use depth for the gesture, with less weight than the image coordinates.
        points = np.array([(p.x, p.y, 0.65 * p.z) for p in hand.landmark])
        side = label.classification[0].label
        if side in hands:
            side = "Left" if side == "Right" else "Right"
        hands[side] = points * (width, height, width) - (left, top, 0)
    return hands


def route_input(window, board, hands, preview):
    """Let the toolbar claim hands before the board sees them."""
    now = monotonic()
    drawing = {
        side for side, pen in board.pens.items() if now - pen.seen < PEN_GAP
    }
    pinches = {
        side
        for side, points in hands.items()
        if gesture(points, side in window.menu.pinches) == "draw"
    }
    size = window.view.winfo_width(), window.view.winfo_height()
    captured = window.menu.update(hands, pinches, drawing, preview.shape, size)
    for side in captured:
        hands.pop(side, None)
        board.pens.pop(side, None)
    return pinches


def export_drawing(request, window, board, preview):
    if request == "image":
        image = window.background.copy()
    else:
        image = np.full_like(preview, 255 if request == "white" else 0)
    board.paint(image)
    window.save_image(image)


def show_countdown(window, board, preview, pinches, elapsed):
    """Freeze ink and keep held pinches blocked until release."""
    board.pens.clear()
    window.menu.blocked.update(pinches)
    board.fists.clear()
    board.wipes.clear()
    board.paint(preview)
    progress = max(0, elapsed / HOLD)
    if progress >= 1:
        window.save_image(preview)
        window.show(preview, "idle", None)
        return True
    window.show(preview, "idle", progress)
    return False


def run(camera, tracker):
    first = read_frame(camera)
    height, width = first.shape[:2]
    top = round(height * PREVIEW_MARGIN)
    left = round(width * PREVIEW_MARGIN)
    preview_region = np.s_[top : height - top, left : width - left]
    preview = first[preview_region]
    board = Board(preview)
    window = Window(preview.shape[1], preview.shape[0], board.clear)
    photo_started = None

    def refresh():
        process_frame()
        window.after(1, refresh)

    def process_frame():
        nonlocal photo_started
        frame_time = monotonic()
        frame = read_frame(camera)
        hands = track_hands(tracker, frame, left, top)
        preview = frame[preview_region]
        pinches = route_input(window, board, hands, preview)
        menu = window.menu

        if menu.import_requested:
            menu.import_requested = False
            if photo_started is None:
                window.open_image(preview.shape[1::-1])
                return

        if board.laser != menu.laser:
            board.pens.clear()
            board.laser = menu.laser
        board.color = menu.color
        board.thickness = menu.thickness

        request = menu.export_request
        menu.export_request = None
        if request and photo_started is None:
            if request == "photo":
                photo_started = monotonic()
            else:
                export_drawing(request, window, board, preview)
                return

        if photo_started is None:
            mode, progress = render_preview(preview, window, board, hands)
            window.show(preview, mode, progress)
        elif show_countdown(
            window, board, preview, pinches, frame_time - photo_started
        ):
            photo_started = None

    window.after(0, refresh)
    try:
        window.mainloop()
    finally:
        window.destroy()


def main():
    parser = ArgumentParser(description="Draw over a mirrored webcam feed.")
    parser.add_argument(
        "--camera",
        type=int,
        default=0,
        metavar="INDEX",
        help="camera device index (default: %(default)s)",
    )
    args = parser.parse_args()
    if args.camera < 0:
        parser.error("--camera requires a non-negative device index")

    camera = cv2.VideoCapture(args.camera)
    try:
        if not camera.isOpened():
            raise SystemExit(
                f"Cannot open camera {args.camera}. Check the device index and camera access."
            )
        with mp.solutions.hands.Hands(
            max_num_hands=2, min_detection_confidence=0.3
        ) as tracker:
            run(camera, tracker)
    finally:
        camera.release()


if __name__ == "__main__":
    main()
