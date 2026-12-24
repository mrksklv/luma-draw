"""Persistent ink, temporary laser trails and per-hand gesture state."""

from dataclasses import dataclass
from time import monotonic

import cv2
import numpy as np
from gestures import BASES, TIPS, gesture, palm_size, pinch_center

HOLD = 2
WIPE_DELAY = 0.2
YELLOW = (74, 213, 255)
EMPTY = (
    1,
    1,
    1,
)  # Reserve near-black for transparency so black ink is visible
PEN_GAP = 0.15

LASER_RADIUS = 8
LASER_DURATION = 2


def stroke(ink, start, end, color, thickness):
    """Draw a line of ink from start to end with the given color and thickness."""
    # shift=4 gives OpenCV four fractional bits for subpixel positioning.
    a, b = np.rint(np.array([start, end]) * 16).astype(np.int32)
    bgr = tuple(bytes.fromhex(color[1:])[::-1])
    cv2.line(ink, a, b, bgr, thickness, shift=4)


def wipe(mask, points):
    """Erase ink along the given points by drawing a line from the center to the tips."""
    points = points[:, :2]
    center = points[BASES].mean(axis=0)
    # Give the two middle fingers more influence over eraser direction.
    fingers = points[TIPS] - points[BASES]
    direction = np.average(fingers, axis=0, weights=[1, 2, 2, 1])
    length = 0.34 * np.linalg.norm(points[9] - points[0])
    axis = length * direction / max(1, np.linalg.norm(direction))
    width = max(1, round(0.78 * np.linalg.norm(points[5] - points[17])))
    start, end = np.int32([center - axis, center + axis])
    cv2.line(mask, start, end, 255, width)


@dataclass
class Pen:
    pending: np.ndarray  # waits for the next reading
    seen: float
    point: np.ndarray | None = None  # last confirmed position
    unsure: bool = False


class Board:
    def __init__(self, frame):
        self.ink = np.full_like(frame, EMPTY)
        self.laser = False
        self.trail = []
        self.color = "#000000"
        self.thickness = 6
        self.pens = {}
        self.fists = {}
        self.wipes = {}
        self.confirm_until = 0
        self.cleared = False

    def clear(self):
        self.ink[:] = EMPTY
        self.trail.clear()
        self.pens.clear()
        self.confirm_until = monotonic() + 0.75

    def paint(self, frame):
        visible = cv2.bitwise_not(cv2.inRange(self.ink, EMPTY, EMPTY))
        cv2.copyTo(self.ink, visible, frame)

    def show_trail(self, frame, now):
        self.trail = [s for s in self.trail if now - s[0] < LASER_DURATION]
        if not self.trail:
            return
        alpha = np.zeros(frame.shape[:2], np.uint8)
        for timestamp, start, end in self.trail:
            strength = round(255 * (1 - (now - timestamp) / LASER_DURATION))
            cv2.line(
                alpha, start, end, strength, 2 * LASER_RADIUS, cv2.LINE_AA
            )
        x, y, w, h = cv2.boundingRect(alpha)
        alpha = alpha[y : y + h, x : x + w]
        frame = frame[y : y + h, x : x + w]
        pixels = alpha > 0
        weight = alpha[pixels, None].astype(np.float32) / 255
        frame[pixels] = frame[pixels] * (1 - weight) + weight * (0, 0, 255)

    def ink_sample(self, pen, following, palm):
        start = pen.point
        sample = pen.pending
        if start is None:
            start = sample
        else:
            travel = np.linalg.norm(sample - start)
            backtrack = np.linalg.norm(sample - following)
            # A large excursion that returns in one sample is a tracking jump
            excursion = min(travel, backtrack)
            if (
                excursion > 0.85 * palm
                and np.linalg.norm(following - start) < 0.45 * excursion
            ):
                return
            gain = min(1.0, max(0.3, travel / (0.18 * palm)))
            sample = start + gain * (sample - start)
        stroke(self.ink, start, sample, self.color, self.thickness)
        pen.point = sample

    def draw(self, previous, points, point, now):
        if self.laser:
            start = previous.pending if previous is not None else point
            self.trail.append(
                (now, tuple(start.astype(int)), tuple(point.astype(int)))
            )
            return Pen(point, now, point=point)
        elif previous is None:
            return Pen(point, now)
        else:
            # Confirm the pinch and use the newer sample to check pending one
            self.ink_sample(previous, point, palm_size(points))
            previous.pending = point
            previous.seen = now
            previous.unsure = False
            return previous

    def update(self, frame, hands):
        now = monotonic()
        # Keep a stroke alive across brief tracking gaps hands, renew visible hands below
        pens = {
            side: pen
            for side, pen in self.pens.items()
            if now - pen.seen < PEN_GAP
        }
        fists, wipes = {}, {}
        mask = np.zeros(frame.shape[:2], np.uint8)
        mode = "idle"
        for side, points in hands.items():
            previous = pens.pop(side, None)
            action = gesture(
                points, previous is not None and previous.point is not None
            )
            point = pinch_center(points)
            if action == "clear":
                fists[side] = self.fists.get(side, now)
            elif action == "wipe":
                wipes[side] = self.wipes.get(side, now)
                if now >= wipes[side] + WIPE_DELAY:
                    wipe(mask, points)
                    mode = "wipe"
            elif action == "draw":
                pens[side] = self.draw(previous, points, point, now)
                if mode == "idle":
                    mode = "draw"
            elif (
                action == "uncertain"
                and previous is not None
                and not previous.unsure
            ):
                # Preserve the stroke through one borderline pinch reading.
                previous.unsure = True
                pens[side] = previous
                if mode == "idle":
                    mode = "draw"
            if (
                not self.laser
                and side not in pens
                and previous is not None
                and previous.point is not None
            ):
                self.ink_sample(previous, point, palm_size(points))

        self.pens = pens
        self.fists = fists
        self.wipes = wipes
        progress = self.update_clear(now)
        if fists:
            mode = "clear"
        self.render(frame, hands, mask, now)
        return mode, 1.0 if now < self.confirm_until else progress

    def update_clear(self, now):
        """Fire once per hold. Releasing both fists arms the next clear."""
        if not self.fists:
            self.cleared = False
            return None
        if self.cleared:
            return None
        elapsed = now - min(self.fists.values())
        if elapsed < HOLD:
            return elapsed / HOLD
        self.clear()
        self.cleared = True
        return None

    def render(self, frame, hands, mask, now):
        self.ink[mask != 0] = EMPTY
        self.paint(frame)
        self.show_trail(frame, now)
        contours, _ = cv2.findContours(
            mask, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE
        )
        cv2.drawContours(frame, contours, -1, YELLOW, 3, cv2.LINE_AA)
        for side in self.pens.keys() & hands.keys():
            if self.laser:
                continue
            pen = self.pens[side]
            point = pen.point if pen.point is not None else pen.pending
            cv2.circle(
                frame,
                tuple(point.astype(int)),
                6 + self.thickness // 2,
                YELLOW,
                2,
                cv2.LINE_AA,
            )
