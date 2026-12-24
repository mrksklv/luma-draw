"""Interpret MediaPipe landmarks in cropped preview coordinates."""

import numpy as np

WRIST = 0
THUMB_TIP = 4
INDEX_TIP = 8
BASES = [5, 9, 13, 17]
TIPS = [8, 12, 16, 20]
MIDDLE_JOINTS = [6, 10, 14, 18]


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
    tip_distances = np.linalg.norm(points[TIPS] - points[WRIST], axis=1)
    joint_distances = np.linalg.norm(points[MIDDLE_JOINTS] - points[WRIST], axis=1)
    folded = np.all(tip_distances < joint_distances)
    pinch = distance(THUMB_TIP, INDEX_TIP)
    knuckle = distance(THUMB_TIP, 6)

    # the fist is folded and the thumb tip is close to the index's middle joint
    if folded and knuckle < 0.55 * palm and knuckle < pinch:
        return "clear"

    # when pinching, . bigger threshold for when it is already drawing.
    if pinch < (0.56 if drawing else 0.41) * palm:
        return "draw"

    if distance(INDEX_TIP, 20) < 1.25 * palm and np.all(
        tip_distances > joint_distances + 0.35 * palm
    ):
        return "wipe"

    # pinch is too small to be a draw gesture but like idk lol
    if drawing and pinch < 0.70 * palm:
        return "uncertain"
    return "idle"
