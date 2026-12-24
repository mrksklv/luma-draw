"""Tk window, toolbar interaction and drawing helpers."""

import math
import tkinter as tk
from pathlib import Path
from time import monotonic
from tkinter import filedialog, messagebox

import cv2
import numpy as np
from board import HOLD
from gestures import BASES, pinch_center

DARK, YELLOW = "#201f21", "#ffd54a"
TOOLBAR_OFFSET = 66
COLORS = (
    "#000000",
    "#ffffff",
    "#ff5252",
    "#ff913d",
    '#ffd54a',
    "#41ce82",
    "#428aff",
    "#ad78ff",
)
VIEWS = {"present": ("Camera", "Board", "Image"), "Board": ("White", "Black")}


class Menu:
    def __init__(self):
        self.color = COLORS[0]
        self.thickness = 6
        self.page = "main"
        self.view = "Camera"
        self.laser = False
        self.import_requested = False
        self.dragging = False
        self.pointer = None
        self.owner = None
        self.pinches = set()
        self.blocked = set()
        self.target = None
        self.unit = 100
        self.expansion = 0
        self.export_open = False
        self.export_amount = 0
        self.export_request = None
        self.last_frame = monotonic()

    @property
    def exports(self):
        return ("image" if self.view == "Image" else "photo", "white", "black")

    def update(self, hands, pinches, drawing, shape, size):
        """
        Return hands the board ignores, including pinches held after a click
        """
        pointers, exports, captured = self.find_pointers(
            hands, pinches, drawing, shape, size
        )
        self.blocked = (self.blocked | captured) & pinches
        clicked = pinches - self.pinches
        self.pinches = pinches
        self.handle_pointer(pointers, exports, clicked)
        self.animate()
        return captured | self.blocked

    def find_pointers(self, hands, pinches, drawing, shape, size):
        w, h = size
        scale = min(w / shape[1], h / shape[0])
        feed_width = shape[1] * scale
        self.export_step = min(86, feed_width / 4, shape[0] * scale / 4)
        self.export_x = feed_width / 2 - 54
        self.export_y = TOOLBAR_OFFSET - shape[0] * scale + 54
        self.unit = max(1, min(100, (feed_width - 24) / 5.8))
        self.step = max(1, min(96, (feed_width - 32) / 9))
        half = max(2.9 * self.unit, 4.5 * self.step) if self.pointer else 83

        # Coordinates relative to the resting toolbar center.
        def project(point):
            x, y = point[:2]
            return (x - shape[1] / 2) * scale, (
                y - shape[0]
            ) * scale + TOOLBAR_OFFSET

        def inside(point):
            top = -self.unit - 24 if self.pointer else -60
            return abs(point[0]) <= half + 20 and top <= point[1] <= 60

        pointers = {}
        exports = {}
        captured = set()
        for side, points in hands.items():
            if side in drawing:
                continue
            cursor = project(pinch_center(points))
            palm = project(points[BASES].mean(axis=0))
            dx = self.export_x - cursor[0]
            dy = cursor[1] - self.export_y
            span = (
                (len(self.exports) - 1) * self.export_step
                if self.export_open
                else 0
            )
            if self.dragging and side == self.owner and side in pinches:
                pointers[side] = cursor
            elif -48 <= dx <= span + 48 and abs(dy) <= 48:
                exports[side] = round(dx / self.export_step)
                pointers[side] = cursor
            elif inside(cursor):
                pointers[side] = cursor
            if side in pointers or (side not in pinches and inside(palm)):
                captured.add(side)

        return pointers, exports, captured

    def handle_pointer(self, pointers, exports, clicked):
        # Keep control with the same hand while it stays over the menu.
        if self.owner not in pointers:
            self.owner = next(iter(pointers), None)
            self.dragging = False
        self.pointer = pointers.get(self.owner)
        self.target = None
        self.export_open = self.owner in exports
        if self.export_open:
            self.page = "main"
            self.dragging = False
            i = exports[self.owner]
            if self.export_amount >= 0.85 and 0 <= i < len(self.exports):
                self.target = self.exports[i]
                if self.owner in clicked:
                    self.export_request = self.target
        elif self.pointer is None:
            self.page = "main"
        else:
            self.select(self.pointer[0], self.owner in clicked)

    def animate(self):
        now = monotonic()
        delta = (now - self.last_frame) / 0.18
        self.last_frame = now
        bottom = self.pointer and not self.export_open
        self.expansion = min(
            1, max(0, self.expansion + (delta if bottom else -delta))
        )
        self.export_amount = min(
            1,
            max(
                0, self.export_amount + (delta if self.export_open else -delta)
            ),
        )

    def select(self, x, clicked):
        if self.page == "main":
            if -1.95 * self.unit <= x < -0.95 * self.unit:
                self.target = "laser"
            elif -0.95 * self.unit <= x < 0.05 * self.unit:
                self.target = "color"
            elif 0.05 * self.unit <= x < 1.05 * self.unit:
                self.target = "size"
            elif 1.05 * self.unit <= x <= 2.05 * self.unit:
                self.target = "present"
            if clicked and self.target:
                if self.target == "laser":
                    self.laser = not self.laser
                else:
                    self.page = self.target
                self.target = None
            return

        pos = x / self.step
        if self.page in VIEWS:
            if pos < -3.5:
                self.target = "back"
                if clicked:
                    self.page = "present" if self.page == "Board" else "main"
            else:
                for name, center in self.choices():
                    if abs(pos - center) <= 1.15:
                        self.target = name
                        if clicked:
                            self.choose_view(name)
                        break
            return
        self.dragging = self.dragging and self.owner in self.pinches
        if pos < -3.5 and not self.dragging:
            self.target = "back"
            if clicked:
                self.page = "main"
                self.target = None
        elif self.page == "color":
            self.target = max(0, min(len(COLORS) - 1, round(pos) + 3))
            if clicked:
                self.color = COLORS[self.target]
        else:
            self.dragging = self.dragging or clicked
            if self.dragging:
                fraction = min(1, max(0, (pos + 2.8) / 6.4))
                self.thickness = 1 + round(fraction * 39)

    def choose_view(self, name):
        if name == "Board":
            self.page = "Board"
            return
        self.page = "main"
        if name == "Image":
            # The file picker sets the view only after a successful load.
            self.import_requested = True
            return
        self.view = name
        if name == "Black" and self.color == "#000000":
            self.color = "#ffffff"
        elif name == "White" and self.color == "#ffffff":
            self.color = "#000000"

    def choices(self):
        names = VIEWS[self.page]
        for i, name in enumerate(names):
            yield name, 0.5 + 2.5 * (i - (len(names) - 1) / 2)

    def draw(self, canvas, x, y, mode):
        t = self.expansion
        ease = t * t * (3 - 2 * t)
        cy = y - (self.unit / 2 - 22) * ease
        if self.page == "main":
            toolbar(canvas, x, cy, mode, self, ease)
        else:
            step = self.step
            radius = min(56, step * 0.68)
            span = 4.5 * step - radius
            canvas.create_line(
                x - span,
                cy,
                x + span,
                cy,
                fill=DARK,
                width=2 * radius,
                capstyle="round",
            )
            back = x - 4 * step
            if self.target == "back":
                circle(canvas, back, cy, step * 0.38, "#49484b")
            icon(
                canvas,
                back,
                cy,
                "back",
                scale=step / 40,
                color=YELLOW if self.target == "back" else "white",
            )
            self.draw_options(canvas, x, cy)
        self.draw_export(canvas, x + self.export_x, y + self.export_y)
        if self.pointer:
            dx, dy = self.pointer
            circle(canvas, x + dx, y + dy, 7, YELLOW, DARK)

    def draw_options(self, canvas, x, cy):
        step = self.step
        if self.page in VIEWS:
            for name, center in self.choices():
                cx = x + center * step
                active = self.target == name
                if self.page == "Board":
                    if active:
                        circle(canvas, cx, cy, step * 0.52, YELLOW)
                    circle(
                        canvas, cx, cy, step * 0.44, name.lower(), "#89888c"
                    )
                    continue
                selected = self.view == name or (
                    name == "Board" and self.view in VIEWS["Board"]
                )
                canvas.create_line(
                    cx - 0.72 * step,
                    cy,
                    cx + 0.72 * step,
                    cy,
                    capstyle="round",
                    width=0.85 * step,
                    fill=YELLOW if active else "#403f42",
                )
                canvas.create_text(
                    cx,
                    cy,
                    text=name,
                    font=("Helvetica", round(step * 0.32), "bold"),
                    fill=DARK if active else YELLOW if selected else "white",
                )
        elif self.page == "color":
            for i, color in enumerate(COLORS):
                cx = x + (i - 3) * step
                if self.target == i:
                    circle(canvas, cx, cy, step * 0.42, YELLOW)
                    circle(canvas, cx, cy, step * 0.38, DARK)
                circle(canvas, cx, cy, step * 0.33, color, "#646366")
                if color == self.color:
                    icon(
                        canvas,
                        cx,
                        cy,
                        "tick",
                        step / 45,
                        "white" if i == 0 else DARK,
                    )
        else:
            start, end = x - 2.8 * step, x + 3.6 * step
            taper(canvas, start, end, cy, step * 0.16, "#e1dfe3")
            knob = start + (end - start) * (self.thickness - 1) / 39
            circle(canvas, knob, cy, step * 0.42, DARK)
            circle(
                canvas,
                knob,
                cy,
                step * 0.38,
                YELLOW if self.dragging else "white",
            )
            circle(
                canvas, knob, cy, step * (0.045 + self.thickness / 240), DARK
            )

    def draw_export(self, canvas, x, y):
        t = self.export_amount
        ease = t * t * (3 - 2 * t)
        step = self.export_step * ease
        radius = 26 + (self.export_step * 0.55 - 26) * ease
        circle(canvas, x, y, radius, DARK)
        if step:
            left = x - (len(self.exports) - 1) * step
            canvas.create_line(
                left, y, x, y, width=2 * radius, fill=DARK, capstyle="round"
            )
            for i, name in enumerate(self.exports[1:], 1):
                active = self.target == name
                circle(
                    canvas,
                    x - i * step,
                    y,
                    step * 0.34,
                    name,
                    YELLOW if active else "#89888c",
                )
        if ease < 0.5:
            icon(canvas, x, y, "export", 1.3, "white")
        else:
            active = self.target == self.exports[0]
            circle(canvas, x, y, radius * 0.7, YELLOW if active else "#403f42")
            icon(
                canvas,
                x,
                y,
                self.exports[0],
                radius / 24,
                DARK if active else "white",
            )


def load_background(path, size):
    data = Path(path).read_bytes()
    encoded = np.frombuffer(data, dtype=np.uint8)
    if not encoded.size:
        raise ValueError("The image file is empty.")

    # The color decoder applies EXIF orientation to camera JPEGs.
    flags = cv2.IMREAD_COLOR if data.startswith(b"\xff\xd8") else cv2.IMREAD_UNCHANGED
    picture = cv2.imdecode(encoded, flags)
    if picture is None:
        raise ValueError("The image is corrupt or uses an unsupported format.")

    if picture.dtype == np.uint16:
        picture = (picture >> 8).astype(np.uint8)
    elif picture.dtype != np.uint8:
        picture = np.clip(picture, 0, 255).astype(np.uint8)

    if picture.ndim == 2:
        picture = cv2.cvtColor(picture, cv2.COLOR_GRAY2BGR)
    elif picture.shape[2] == 4:
        # Composite over white before resizing so transparent edges blend in.
        colors = picture[:, :, :3].astype(np.uint16)
        alpha = picture[:, :, 3:]
        picture = (255 - ((255 - colors) * alpha + 127) // 255).astype(np.uint8)

    width, height = size
    source_height, source_width = picture.shape[:2]
    scale = min(width / source_width, height / source_height)
    fitted_width = max(1, round(source_width * scale))
    fitted_height = max(1, round(source_height * scale))
    interpolation = cv2.INTER_AREA if scale < 1 else cv2.INTER_LANCZOS4
    fitted = cv2.resize(
        picture, (fitted_width, fitted_height), interpolation=interpolation
    )
    background = np.full((height, width, 3), 255, dtype=np.uint8)
    x, y = (width - fitted_width) // 2, (height - fitted_height) // 2
    background[y : y + fitted_height, x : x + fitted_width] = fitted
    return background


class Window(tk.Tk):
    def __init__(self, width, height, clear):
        super().__init__()
        self.title("Luma")
        self.menu = Menu()
        self.background = None
        self.aspect(width, height, width, height)
        minimum = max(360 / width, 300 / height)
        self.minsize(round(width * minimum), round(height * minimum))
        scale = min(
            1,
            0.85 * self.winfo_screenwidth() / width,
            0.85 * self.winfo_screenheight() / height,
        )
        self.geometry(f"{round(width * scale)}x{round(height * scale)}")
        self.view = tk.Canvas(self, bg=DARK, highlightthickness=0)
        self.view.pack(fill="both", expand=True)
        self.protocol("WM_DELETE_WINDOW", self.quit)
        for key in ("q", "<Escape>", "<Command-q>", "<Command-w>"):
            self.bind(key, lambda event: self.quit())
        self.bind("c", lambda event: clear())
        if self.tk.call("tk", "windowingsystem") == "aqua":
            self.createcommand("tk::mac::Quit", self.quit)

    def open_image(self, size):
        path = filedialog.askopenfilename(
            parent=self,
            title="Present image",
            filetypes=[("Images", "*.png *.jpg *.jpeg *.webp *.bmp *.tiff")],
        )
        if not path:
            return
        try:
            self.background = load_background(path, size)
            self.menu.view = "Image"
        except (OSError, ValueError, cv2.error) as error:
            messagebox.showerror(
                "Could not open image", str(error), parent=self
            )

    def save_image(self, frame):
        path = filedialog.asksaveasfilename(
            parent=self,
            title="Export drawing",
            initialfile="Luma.png",
            defaultextension=".png",
            filetypes=[("PNG image", "*.png")],
        )
        if path:
            try:
                ok, png = cv2.imencode(".png", frame)
                if not ok:
                    raise OSError("Could not encode the drawing as PNG.")
                Path(path).write_bytes(png.tobytes())
            except (OSError, cv2.error) as error:
                messagebox.showerror(
                    "Could not save drawing", str(error), parent=self
                )

    def show(self, frame, mode, progress):
        canvas = self.view
        w, h = canvas.winfo_width(), canvas.winfo_height()
        if min(w, h) < 2:
            return
        scale = min(w / frame.shape[1], h / frame.shape[0])
        if scale != 1:
            frame = cv2.resize(frame, None, fx=scale, fy=scale)
        height, width = frame.shape[:2]
        header = f"P6\n{width} {height}\n255\n".encode("ascii")
        rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
        self.photo = tk.PhotoImage(data=header + rgb.tobytes(), format="PPM")
        x, y = w // 2, h // 2
        canvas.delete("all")
        canvas.create_image(x, y, image=self.photo)
        feed_bottom = y + frame.shape[0] - frame.shape[0] // 2
        self.menu.draw(canvas, x, feed_bottom - TOOLBAR_OFFSET, mode)
        if progress is not None:
            ring = (x - 65, y - 65, x + 65, y + 65)
            if progress == 1:
                canvas.create_oval(*ring, outline=YELLOW, width=12)
                icon(canvas, x, y + 2, "tick", scale=3)
                icon(canvas, x, y, "tick", scale=3, color=YELLOW)
                return
            canvas.create_oval(*ring, outline=DARK, width=12)
            canvas.create_arc(
                *ring,
                start=90,
                extent=-360 * progress,
                style="arc",
                outline=YELLOW,
                width=12,
            )
            seconds = math.ceil(HOLD * (1 - progress))
            for offset, color in [(2, DARK), (0, YELLOW)]:
                canvas.create_text(
                    x,
                    y + offset,
                    text=f"{seconds}s",
                    fill=color,
                    font=("Helvetica", 36, "bold"),
                )


def circle(canvas, x, y, r, fill, outline=""):
    canvas.create_oval(
        x - r, y - r, x + r, y + r, fill=fill, outline=outline, width=2
    )


def taper(canvas, start, end, y, radius, color):
    canvas.create_polygon(
        start,
        y - 1,
        end,
        y - radius,
        end,
        y + radius,
        start,
        y + 1,
        fill=color,
    )
    circle(canvas, end, y, radius, color)


def toolbar(canvas, x, y, mode, menu, ease):
    unit = menu.unit

    def blend(rest, expanded):
        return rest + (expanded - rest) * ease

    radius = blend(26, unit * 0.55)
    span = blend(83, 2.9 * unit) - radius
    canvas.create_line(
        x - span, y, x + span, y, width=2 * radius, fill=DARK, capstyle="round"
    )
    logo = x + blend(-55, -2.5 * unit)
    scale = blend(1, unit / 78)
    for angle in range(0, 180, 45):
        dx = 10 * scale * math.cos(math.radians(angle))
        dy = 10 * scale * math.sin(math.radians(angle))
        canvas.create_line(
            logo - dx,
            y - dy,
            logo + dx,
            y + dy,
            width=5 * scale,
            fill=YELLOW,
            capstyle="round",
        )
    if ease <= 0.1:
        canvas.create_text(
            logo + 46 * scale,
            y - 1,
            text="luma",
            fill="white",
            font=("Helvetica", round(23 * scale), "bold"),
        )
    status = x + blend(53, 2.43 * unit)
    fill = "#ff4040" if menu.laser else YELLOW if mode != "idle" else "#403f42"
    circle(canvas, status, y, blend(18, 0.35 * unit), fill)
    icon(canvas, status, y, mode, blend(1, unit / 50))

    if ease > 0.1:
        r = 0.43 * unit * ease
        for name, offset in (
            ("laser", -1.45),
            ("color", -0.45),
            ("size", 0.55),
            ("present", 1.55),
        ):
            cx = x + blend(22, offset * unit)
            active = menu.target == name
            circle(canvas, cx, y, r, YELLOW if active else "#403f42")
            if name == "laser":
                if menu.laser:
                    circle(canvas, cx, y, r * 0.88, "#c62536")
                color = "white" if menu.laser else "#ff414d"
                radius = 0.52 * r
                canvas.create_oval(
                    cx - radius,
                    y - radius,
                    cx + radius,
                    y + radius,
                    outline=color,
                    width=max(1, 0.14 * r),
                )
                circle(canvas, cx, y, 0.13 * r, color)
            elif name == "color":
                circle(canvas, cx, y, r * 0.65, menu.color, "#89888c")
            elif name == "present":
                icon(canvas, cx, y, name, r / 15, DARK if active else "white")
            else:
                taper(
                    canvas,
                    cx - r * 0.6,
                    cx + r * 0.42,
                    y,
                    r * 0.23,
                    DARK if active else "white",
                )


def icon(canvas, x, y, mode, scale=1, color=DARK):
    def line(*points):
        canvas.create_line(
            [(x + a * scale, y + b * scale) for a, b in points],
            fill=color,
            width=2 * scale,
            capstyle="round",
            joinstyle="round",
        )

    if mode == "present":
        line((-9, -7), (9, -7), (9, 5), (-9, 5), (-9, -7))
        line((0, 5), (0, 9))
        line((-5, 9), (5, 9))
    elif mode == "export":
        line((0, -9), (0, 3))
        line((-5, -2), (0, 3), (5, -2))
        line((-8, 3), (-8, 8), (8, 8), (8, 3))
    elif mode == "image":
        line((-10, -8), (10, -8), (10, 8), (-10, 8), (-10, -8))
        line((-10, 5), (-4, -1), (0, 3), (4, -2), (10, 5))
        circle(canvas, x - 4 * scale, y - 4 * scale, 1.5 * scale, color)
    elif mode == "photo":
        line(
            (-9, -5),
            (-4, -5),
            (-2, -8),
            (2, -8),
            (4, -5),
            (9, -5),
            (9, 7),
            (-9, 7),
            (-9, -5),
        )
        circle(canvas, x, y + scale, 3.5 * scale, "", color)
    elif mode == "tick":
        line((-7, 0), (-2, 5), (7, -5))
    elif mode == "back":
        line((-8, 0), (8, 0))
        line((-1, -7), (-8, 0), (-1, 7))
    elif mode == "idle":
        circle(canvas, x, y, 4 * scale, "", "#cfced1")
    elif mode == "draw":
        line((-8, 8), (-7, 3), (4, -8), (8, -4), (-3, 7), (-8, 8))
        line((1, -5), (5, -1))
    elif mode == "wipe":
        line((-5, 7), (-9, 3), (2, -8), (9, -1), (1, 7), (-5, 7), (9, 7))
        line((-5, -1), (2, 6))
    elif mode == "clear":
        line((-8, -5), (8, -5))
        line((-3, -8), (3, -8))
        line((-6, -5), (-5, 8), (5, 8), (6, -5))
        for dx in (-2, 2):
            line((dx, -1), (dx, 4))
