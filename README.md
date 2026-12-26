# Luma

## Product

Luma is a gesture-controlled annotation tool for teachers and tutors. During a lesson, open a diagram, map or any other material, pinch your thumb and index finger to draw over it, and wipe away marks with an open hand. You can also use the laser pointer to highlight a detail temporarily. Save the annotated diagram as a PNG to share with students after the lesson.

It is also simply fun to draw with!

## Run

Use Python 3.12 with Tk support and allow camera access when prompted.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python app/luma.py
```
## Gestures

Use either hand or both at once (although this is not recommended).

- **Draw**: Pinch your thumb and index finger. Separate them to stop
- **Wipe**: Hold four fingers straight and together. The yellow outline follows your palm and shows exactly where ink is erased
- **Clear**: Hold a closed fist for two seconds. Release early to cancel. A checkmark confirms the board is clear

## Pen controls

Hover the midpoint between your thumb and index finger over the bottom toolbar to expand it.

- **Color**: Pinch the colored circle, release, then pinch a swatch
- **Laser**: Pinch the dot inside a circle to toggle laser mode. Pinch on the canvas to point. The red trail fades over a few seconds. Toggle again to resume drawing with your pen.
- **Thickness**: Pinch the tapered line and release. Pinch the handle or anywhere on the slider, drag left for thinner strokes or right for thicker strokes, then release

## Present

Pinch the monitor in the bottom toolbar, release, then pinch **Camera**, **Board**, or **Image**. Camera is the default. Board offers white and black backgrounds. Image opens a file picker and fits the picture. Both show a live camera inset at bottom right and a yellow pointer for aiming. Switching views keeps existing ink. If the pen matches a newly selected board color, it switches to the opposite color.

## Export

In Image view, the landscape icon replaces the camera. Pinch it to save the image with your ink, without the camera inset.

Hover over the download arrow in the top right. Pinch the black or white circle to save the drawing on that background immediately. Pinch the camera for a two-second countdown, then pose for the photo with your drawing. Choose a name and location in Save As. The PNG excludes controls and gesture indicators.

Drag the title bar to move the window or drag an edge to resize it. The window follows the camera’s aspect ratio, such as 16:9 or 4:3. Press **C** to clear immediately. Close the window or press **Q**, **Esc**, or **⌘Q** on macOS to quit. Drawings last only for the current session.
