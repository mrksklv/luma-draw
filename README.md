# Luma

Draw over a mirrored webcam feed. MediaPipe tracks both hands locally.

## Run

Use Python 3.12 with Tk support and allow camera access when prompted.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python luma.py
```

Pass `--camera INDEX` to select a camera. The default index is `0`. To try another camera, run `.venv/bin/python luma.py --camera 1`.

## Reading the code

Start in [luma.py](luma.py). Use your editor’s symbol search to jump to `main`, then `run`, then `process_frame`. The first two set up the app. Tk calls `refresh` repeatedly, and each call processes one camera frame.

Follow a pinch through the app in this order.

1. **Find the hand.** In `track_hands`, MediaPipe sees the full mirrored frame. Each hand becomes an array of 21 rows, one per landmark. The columns hold x, y and scaled depth. Subtracting the crop offsets makes (0, 0) the top left of the visible preview.
2. **Recognize the pinch.** In [gestures.py](gestures.py), `gesture` compares the distance between thumb tip (4) and index tip (8) with palm size. This lets you move closer to the camera. The pinch can open slightly during a stroke without ending it.
3. **Decide who gets the hand.** In `route_input`, [ui.py](ui.py) gets the first chance to use the pinch. `Menu.update` returns the hands it captured. A pinch that clicked a button stays blocked until release so it cannot leave a dot on the board.
4. **Draw the line.** In [board.py](board.py), `Board.update` keeps a separate `Pen` for each hand. `draw` saves the first position as `pending`. The next reading lets `ink_sample` check for a tracking jump before committing the pending position to the ink layer.
5. **Show the result.** `render_preview` prepares the background and calls `Board.update`. The board overlays ink, the fading laser and gesture indicators. `Window.show` adds the toolbar and countdown in Tk.

To understand exports, compare `Board.paint` with `Board.render`. Only `paint` is needed to put permanent ink on a clean background. The laser and hand indicators are added later for display.

## Gestures

Use either hand or both at once.

- **Draw** — Pinch your thumb and index finger. Separate them to stop.
- **Wipe** — Hold four fingers straight and together for 0.2 seconds. The yellow outline follows your palm and shows exactly where ink is erased.
- **Clear** — Hold a closed fist for two seconds. Release early to cancel. A checkmark confirms the board is clear.

## Pen controls

Hover the midpoint between your thumb and index finger over the bottom toolbar to expand it.

- **Color** — Pinch the colored circle, release, then pinch a swatch.
- **Laser** — Pinch the dot inside a circle to toggle laser mode. Pinch on the canvas to point. The red trail fades over 1.5 seconds and never appears in exports. Toggle again to resume drawing with your pen.
- **Thickness** — Pinch the tapered line and release. Pinch the handle or anywhere on the slider, drag left for thinner strokes or right for thicker strokes, then release. The pen starts at 6 pixels and adjusts from 1 to 40 pixels.

Pinch the arrow to go back or move away to close the menu. Release before drawing again.

The toolbar shows a hollow circle when idle. If both hands perform different actions, the icon prioritizes clearing, then wiping, then drawing.

## Present

Pinch the monitor in the bottom toolbar, release, then pinch **Camera**, **Board**, or **Image**. Camera is the default. Board offers white and black backgrounds. Image opens a file picker and fits the picture without cropping. Both show a live camera inset at bottom right and a yellow pointer for aiming. Switching views keeps existing ink. If the pen matches a newly selected board color, it switches to the opposite color.

## Export

In Image view, the landscape icon replaces the camera. Pinch it to save the fitted image with your ink, without the camera inset.

Hover over the download arrow in the top right. Pinch the black or white circle to save the drawing on that background immediately. Pinch the camera for a two-second countdown, then pose for the photo with your drawing. Choose a name and location in Save As. The PNG excludes controls and gesture indicators.

Drag the title bar to move the window or drag an edge to resize it. The window follows the camera’s aspect ratio, such as 16:9 or 4:3. Press **C** to clear immediately. Close the window or press **Q**, **Esc**, or **⌘Q** on macOS to quit. Drawings last only for the current session.
