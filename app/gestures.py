"""Interpret MediaPipe landmarks in cropped preview coordinates."""

import numpy as np

WRIST = 0
THUMB_TIP = 4
INDEX_TIP = 8
BASES = [5, 9, 13, 17]
TIPS = [8, 12, 16, 20]


def pinch_center(points):
    return (points[THUMB_TIP, :2] + points[INDEX_TIP, :2]) / 2


def palm_size(points):
    """Estimate hand scale in pixels, even when the palm turns sideways"""
    return max(
        1.0,
        np.linalg.norm(points[5] - points[17]),
        0.75 * np.linalg.norm(points[0] - points[9]),
    )


def gesture(points, drawing=False):
    def distance(a, b):
        return np.linalg.norm(points[a] - points[b])

    palm = palm_size(points)
    # every fingertip is closer to the wrist than the base
    folded = all(distance(WRIST, i) < distance(WRIST, i - 2) for i in TIPS)
    pinch = distance(THUMB_TIP, INDEX_TIP)
    knuckle = distance(THUMB_TIP, 6)

    # the fist is folded and the thumb tip is close to the index's middle joint
    if folded and knuckle < 0.55 * palm and knuckle < pinch:
        return "clear"

    # when pinching, . bigger threshold for when it is already drawing.
    if pinch < (0.56 if drawing else 0.41) * palm:
        return "draw"

    # index tip close to the wrist and all tips are closer to the wrist than their bases
    if distance(INDEX_TIP, 20) < 1.25 * palm \
    and all(
        distance(WRIST, i) > distance(WRIST, i - 2) + 0.35 * palm
        for i in TIPS # can be done with numpy
    ):
        return "wipe"

    # pinch is too small to be a draw gesture but like idk lol
    if drawing and pinch < 0.70 * palm:
        return "uncertain"
    return "idle"
