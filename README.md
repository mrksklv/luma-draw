# Luma

Draw and erase with your hands over a mirrored camera feed, a blank board or a lesson image. Luma tracks up to two hands locally. Both [hand models](models/README.md) are embedded in the executable. No Python environment, external model directory or runtime download is needed.

## Build

Install stable Rust with [rustup](https://rustup.rs/). Use a release build for real-time tracking.

**Windows 10/11 x64** · Install Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. Use the default MSVC Rust toolchain.

```powershell
cargo build --release --locked
.\target\release\luma.exe
```

The executable runs on its own. It uses Media Foundation and the computer's OpenGL graphics driver. Windows N editions may need the Media Feature Pack.

**macOS 14 or newer** · Install the Xcode command line tools. To make a local, ad-hoc signed application for this Mac, run

```sh
sh package-macos.sh
open target/release/Luma.app
```

The app is built for the host architecture. For development, `cargo run --release --locked` works on either system.

## Use

The illustrated Russian guide opens automatically on first launch. Click or pinch **OK** to continue. Reopen it with **?** or **F1** and close it with **×**. **Esc** and **F1** dismiss either version. With the camera connected, try the gestures and watch the matching hand light up. Practice leaves your drawing untouched.

Luma remembers the first launch with an empty file at `~/Library/Application Support/Luma/guide-seen` on macOS or `%LOCALAPPDATA%\Luma\guide-seen` on Windows. Delete that file to show the guide automatically again.

Allow camera access on first launch. Luma uses the first camera the system lists. If the camera is unavailable, you can still draw with the mouse. Start with `--board` to skip camera access entirely, or press **B** while connecting. Choose the screen icon and then the camera with a plus sign to retry. Check camera privacy settings and close other camera apps if needed.

- **Draw** by pinching your thumb and index finger. Separate them to stop. With a mouse, drag the left button.
- **Erase** by holding four fingers straight and together for a moment. The yellow outline follows your palm. With a mouse, drag the right button.
- **Clear** by holding a fist for two seconds. Open your hand early to cancel. Press **C** for an immediate clear.
- **Undo** with **Ctrl/⌘ Z**. Redo with **Ctrl/⌘ Shift Z**. History is limited by canvas size and holds up to 32 edits.

The bottom dock shows the Luma logo and current action. Aim the midpoint of your thumb and index finger at it or hover with a mouse to reveal the tools. Pinch or click to choose a tool. Release between selections.

- **Laser** toggles a red trail that fades over two seconds. Choosing a color also returns to ink.
- **Color** opens eight swatches. The tapered line opens **Width**. The slider runs from 1 to 100 and scales linearly from 1 to 40 canvas pixels.
- **Present** switches between camera, white or black board, and a fitted picture. Use **Ctrl/⌘ O** to open a PNG, JPEG, WebP, BMP or TIFF. Switching views keeps the ink. Board and image views show a small live preview when connected.

Hover over the download arrow at top right. Choose white or black for an immediate export, the camera for a two-second photo countdown, or the landscape icon for the annotated picture in Image view. **Ctrl/⌘ S** exports the current view. Save As writes a PNG with permanent ink only. Controls, the inset, gesture markers and laser are excluded.

The canvas keeps its aspect ratio when resized. Press **Q** or **Esc** to quit. Unsaved drawings last only for this session.

## Checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release
```

For optional tracking tests, download the MediaPipe test photos [victory](https://storage.googleapis.com/mediapipe-assets/victory.jpg), [pointing_up](https://storage.googleapis.com/mediapipe-assets/pointing_up.jpg), [fist](https://storage.googleapis.com/mediapipe-assets/fist.jpg), [left_hands](https://storage.googleapis.com/mediapipe-assets/left_hands.jpg) and [right_hands](https://storage.googleapis.com/mediapipe-assets/right_hands.jpg) into one directory with their original filenames. Set `LUMA_FIXTURES` to that directory, then run `cargo test --release -- --include-ignored --nocapture`. These tests check hand count, stability, simulated motion and recovery after occlusion. Test live gestures separately in the lighting and on the hardware you plan to use.
