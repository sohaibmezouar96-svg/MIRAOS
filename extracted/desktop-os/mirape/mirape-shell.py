#!/usr/bin/env python3
"""Mirape: MIRAOS's lightweight, custom desktop shell."""
from __future__ import annotations

import datetime as _dt
import json
import locale
import os
import pathlib
import re
import shlex
import shutil
import socket
import subprocess
import sys
import threading
import tkinter as tk
from tkinter import messagebox

try:
    import arabic_reshaper
    from bidi.algorithm import get_display
except ImportError:
    arabic_reshaper = None
    get_display = None

BG = "#0b1222"
PANEL = "#111b2e"
PANEL2 = "#18263e"
TEXT = "#eff5ff"
MUTED = "#a8b7ce"
ACCENT = "#5ce1d0"
ACCENT2 = "#78a8ff"
RUNTIME = pathlib.Path(os.environ.get("XDG_RUNTIME_DIR", f"/tmp/mirape-{os.getuid()}"))
SOCKET = RUNTIME / "mirape-shell.sock"
LANGUAGES = {"en": "English", "fr": "Français", "ar": "العربية"}
LOCALE_TAGS = {"en": "en_US", "fr": "fr_FR", "ar": "ar_DZ"}
LOCALE_NAMES = {"en": "en_US.UTF-8", "fr": "fr_FR.UTF-8", "ar": "ar_DZ.UTF-8"}


def _load_catalogs() -> dict[str, dict[str, str]]:
    paths = [
        pathlib.Path("/usr/share/miraos/mirape-translations.json"),
        pathlib.Path(__file__).resolve().parents[1] / "assets/mirape/translations.json",
    ]
    for path in paths:
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            continue
        if isinstance(data, dict):
            return {
                language: {key: value for key, value in entries.items()
                           if isinstance(key, str) and isinstance(value, str)}
                for language, entries in data.items()
                if language in LANGUAGES and isinstance(entries, dict)
            }
    return {}


CATALOGS = _load_catalogs()


def _normalize_language(value: str) -> str | None:
    tag = value.split(":", 1)[0].split(".", 1)[0].split("@", 1)[0].replace("-", "_").lower()
    for language in LANGUAGES:
        if tag == language or tag.startswith(language + "_"):
            return language
    return None


def _translate(language: str, message: str) -> str:
    return CATALOGS.get(language, {}).get(message, message)


def _display_text(language: str, message: str) -> str:
    translated = _translate(language, message)
    if language == "ar" and arabic_reshaper is not None and get_display is not None:
        return get_display(arabic_reshaper.reshape(translated))
    return translated

APPS = [
    {"id": "files", "name": "Files", "subtitle": "Browse your folders", "icon": "▣", "color": "#4c8fe8", "cmd": ["pcmanfm"]},
    {"id": "browser", "name": "MIRA Browser", "subtitle": "Explore the web", "icon": "◎", "color": "#22b8a5", "cmd": ["mira-browser"]},
    {"id": "store", "name": "MIRA Store", "subtitle": "Discover applications", "icon": "◇", "color": "#9b83f5", "cmd": ["mira-store-gui"]},
    {"id": "ai", "name": "MIRA AI", "subtitle": "Optional local assistant", "icon": "✦", "color": "#d78be8", "cmd": ["xterm", "-T", "MIRA AI", "-e", "mira-ai", "chat"]},
    {"id": "terminal", "name": "Terminal", "subtitle": "Command line", "icon": ">_", "color": "#72849f", "cmd": ["xterm", "-T", "Terminal"]},
    {"id": "settings", "name": "Settings", "subtitle": "Personalize Mirape", "icon": "⚙", "color": "#e0a75d", "cmd": None},
]


def _available(command: list[str] | None) -> bool:
    return bool(command and shutil.which(command[0]))


class MirapeShell:
    def __init__(self) -> None:
        self.root = tk.Tk(className="Mirape")
        self.root.title("Mirape Desktop")
        self.root.configure(bg=BG)
        self.root.overrideredirect(True)
        self.sw = self.root.winfo_screenwidth()
        self.sh = self.root.winfo_screenheight()
        config_home = pathlib.Path(os.environ.get("XDG_CONFIG_HOME", str(pathlib.Path.home() / ".config")))
        self.language_path = config_home / "mirape" / "language.conf"
        self._apply_language(self._load_language())
        self.panel_h = 66
        self.accent_path = config_home / "mirape" / "accent.conf"
        self.accent = self._load_accent()
        self.launcher: tk.Toplevel | None = None
        self.settings: tk.Toplevel | None = None
        self.search_var: tk.StringVar | None = None
        self.dynamic_apps: dict[str, dict] = {}
        self._server: socket.socket | None = None
        self._socket_path = SOCKET
        self.canvas = tk.Canvas(self.root, bg=BG, highlightthickness=0, bd=0)
        self.canvas.pack(fill="both", expand=True)
        self.canvas.bind("<Button-1>", self._desktop_click)
        self.canvas.bind("<Button-3>", lambda _e: self.open_launcher())
        self.root.bind("<Escape>", lambda _e: self.close_popups())
        self.root.geometry(f"{self.sw}x{self.sh}+0+0")
        self.root.after(120, self.root.lower)
        self._draw_desktop()
        self._build_panel()
        self.root.after(300, self._start_ipc)
        self.root.after(1000, self._tick)

    def _load_language(self) -> str:
        candidates = []
        try:
            candidates.append(self.language_path.read_text(encoding="utf-8").strip())
        except OSError:
            pass
        candidates.extend([os.environ.get("LANGUAGE", ""), os.environ.get("LANG", "")])
        return next((language for value in candidates
                     if (language := _normalize_language(value)) is not None), "en")

    def _apply_language(self, language: str) -> None:
        self.language = language if language in LANGUAGES else "en"
        self.locale_tag = LOCALE_TAGS[self.language]
        self.rtl = self.language == "ar"
        try:
            locale.setlocale(locale.LC_TIME, LOCALE_NAMES[self.language])
        except locale.Error:
            pass
        if hasattr(self, "root"):
            anchor = "e" if self.rtl else "w"
            self.root.option_add("*Entry.justify", "right" if self.rtl else "left")
            self.root.option_add("*Label.anchor", anchor)

    def _text(self, message: str) -> str:
        return _display_text(self.language, message)

    def _message(self, template: str, **values: str) -> str:
        translated = _translate(self.language, template).format(**values)
        if self.language == "ar" and arabic_reshaper is not None and get_display is not None:
            return get_display(arabic_reshaper.reshape(translated))
        return translated

    def _canvas_text(self, canvas: tk.Canvas, x: int, y: int, message: str, **options) -> None:
        anchor = options.get("anchor")
        if self.rtl:
            if anchor is not None:
                options["anchor"] = {"nw": "ne", "w": "e", "sw": "se",
                                     "ne": "nw", "e": "w", "se": "sw"}.get(anchor, anchor)
        canvas.create_text(x, y, text=self._text(message), **options)

    def _round(self, canvas: tk.Canvas, x1: int, y1: int, x2: int, y2: int,
               radius: int, fill: str, outline: str = "") -> None:
        r = max(1, min(radius, (x2-x1)//2, (y2-y1)//2))
        points = [x1+r,y1, x2-r,y1, x2,y1, x2,y1+r, x2,y2-r, x2,y2,
                  x2-r,y2, x1+r,y2, x1,y2, x1,y2-r, x1,y1+r, x1,y1]
        canvas.create_polygon(points, smooth=True, splinesteps=18, fill=fill,
                              outline=outline, width=1)

    def _draw_desktop(self) -> None:
        c = self.canvas
        c.delete("all")
        h = self.sh - self.panel_h
        # A light-weight painted gradient, not a video or animated wallpaper.
        top = (11, 18, 34)
        bottom = (19, 43, 65)
        for y in range(0, h, 3):
            t = y / max(1, h)
            rgb = tuple(int(top[i] * (1-t) + bottom[i] * t) for i in range(3))
            c.create_rectangle(0, y, self.sw, y+3, fill="#%02x%02x%02x" % rgb, outline="")
        # Soft geometric glow on the right.
        cx, cy = int(self.sw*.78), int(h*.48)
        for r, col in [(245, "#102c42"), (190, "#123247"), (125, "#153a50"), (70, "#19465a")]:
            c.create_oval(cx-r, cy-r, cx+r, cy+r, fill=col, outline="")
        c.create_oval(cx-52, cy-52, cx+52, cy+52, fill="#1c5262", outline="#337b83", width=2)
        self._canvas_text(c, cx, cy, "M", fill="#b9fff2", font=("DejaVu Sans", 42, "bold"))
        text_x = self.sw - 42 if self.rtl else 42
        text_anchor = "ne" if self.rtl else "nw"
        self._canvas_text(c, text_x, 38, "Mirape", anchor=text_anchor, fill=self.accent,
                  font=("DejaVu Sans", 23, "bold"))
        text_x = self.sw - 44 if self.rtl else 44
        self._canvas_text(c, text_x, 72, "A calmer place to get things done.", anchor=text_anchor,
                  fill=MUTED, font=("DejaVu Sans", 10))
        now = _dt.datetime.now()
        self._canvas_text(c, text_x, 133, now.strftime("%A, %d %B"), anchor=text_anchor,
                  fill="#dceaff", font=("DejaVu Sans", 12, "bold"))
        self._canvas_text(c, text_x, 160, "Your desktop is ready.", anchor=text_anchor,
                  fill=MUTED, font=("DejaVu Sans", 10))
        self._canvas_text(c, text_x, 218, "PINNED", anchor=text_anchor, fill="#8096b6",
                  font=("DejaVu Sans", 9, "bold"))
        # App shortcuts arranged in a responsive grid.
        cols = 3 if self.sw >= 980 else 2
        card_w, card_h = 190, 116
        gap_x, gap_y = 16, 14
        start_x, start_y = 38, 248
        for i, app in enumerate(APPS):
            row, col = divmod(i, cols)
            x = start_x + col * (card_w + gap_x)
            y = start_y + row * (card_h + gap_y)
            if self.rtl:
                x = self.sw - x - card_w
            if (not self.rtl and x + card_w > self.sw * .62) or (self.rtl and x < self.sw * .38):
                continue
            tag = f"app:{app['id']}"
            first_item = len(c.find_all())
            self._round(c, x, y, x+card_w, y+card_h, 17, "#14243a", "#263d58")
            icon_x = x + (card_w - 57 if self.rtl else 15)
            self._round(c, icon_x, y+17, icon_x+42, y+59, 12, app["color"])
            self._canvas_text(c, icon_x+21, y+38, app["icon"], fill="#ffffff",
                              font=("DejaVu Sans", 15, "bold"))
            label_x = x + (card_w - 15 if self.rtl else 15)
            self._canvas_text(c, label_x, y+73, app["name"], anchor=text_anchor, fill=TEXT,
                              font=("DejaVu Sans", 10, "bold"))
            self._canvas_text(c, label_x, y+94, app["subtitle"], anchor=text_anchor, fill=MUTED,
                              font=("DejaVu Sans", 8))
            # Tag only this card's items; slicing the last N items used to
            # accidentally tag the previous card's subtitle as well.
            for item in c.find_all()[first_item:]:
                c.addtag_withtag(tag, item)
        # Right-side information card.
        box_w = min(320, max(240, int(self.sw*.24)))
        bx = 44 if self.rtl else self.sw - box_w - 44
        by = max(190, int(h*.67)-70)
        if bx > self.sw*.52:
            self._round(c, bx, by, bx+box_w, by+142, 18, "#152b40", "#2a465c")
            info_x = bx + (box_w - 20 if self.rtl else 20)
            self._canvas_text(c, info_x, by+20, "MIRAOS", anchor=text_anchor, fill=self.accent,
                              font=("DejaVu Sans", 9, "bold"))
            self._canvas_text(c, info_x, by+48, "Built around Mirape", anchor=text_anchor, fill=TEXT,
                              font=("DejaVu Sans", 13, "bold"))
            self._canvas_text(c, info_x, by+80, "Your apps. Your space. Your control.",
                              anchor=text_anchor, fill=MUTED, font=("DejaVu Sans", 9))
            self._canvas_text(c, info_x, by+111, "Open the app launcher to begin  →",
                              anchor=text_anchor, fill=ACCENT2, font=("DejaVu Sans", 9))

    def _build_panel(self) -> None:
        self.panel = tk.Toplevel(self.root)
        self.panel.overrideredirect(True)
        self.panel.attributes("-topmost", True)
        self.panel.configure(bg=PANEL)
        self.panel.geometry(f"{self.sw}x{self.panel_h}+0+{self.sh-self.panel_h}")
        outer = tk.Frame(self.panel, bg=PANEL, highlightthickness=1,
                         highlightbackground="#273951")
        outer.pack(fill="both", expand=True)
        left = tk.Frame(outer, bg=PANEL)
        left.pack(side="right" if self.rtl else "left", padx=(16, 12), fill="y")
        self.brand_button = self._button(left, f"◈  {self._text('Mirape')}", self.toggle_launcher, "#0b2430", self.accent, 12)
        self.brand_button.pack(side="left", pady=10)
        for text, command in [("▣", lambda: self.launch("files")), ("◎", lambda: self.launch("browser")),
                              ("◇", lambda: self.launch("store")), ("⚙", self.open_settings)]:
            self._button(left, text, command, TEXT, PANEL2, 16, width=3).pack(side="left", padx=3, pady=10)
        center = tk.Frame(outer, bg=PANEL)
        center.pack(side="left", fill="both", expand=True)
        self.status = tk.Label(center, text=self._text("MIRAOS  •  Ready"), bg=PANEL, fg=MUTED,
                               font=("DejaVu Sans", 9))
        self.status.pack(side="left", padx=14)
        right = tk.Frame(outer, bg=PANEL)
        right.pack(side="left" if self.rtl else "right", padx=20, fill="y")
        self.net_label = tk.Label(right, text=self._text("● Network"), bg=PANEL, fg="#8fe0c8",
                                  font=("DejaVu Sans", 9))
        self.net_label.pack(side="left", padx=(0, 15), pady=12)
        self.clock = tk.Label(right, text="--:--", bg=PANEL, fg=TEXT,
                              font=("DejaVu Sans", 11, "bold"))
        self.clock.pack(side="right", pady=12)
        self._button(right, "⏻", self.open_power_menu, TEXT, PANEL2, 12, width=3).pack(side="right", padx=(12, 0), pady=9)

    def _button(self, parent: tk.Widget, label: str, action, fg: str = TEXT,
                bg: str = PANEL2, size: int = 10, width: int | None = None) -> tk.Button:
        return tk.Button(parent, text=label, command=action, fg=fg, bg=bg,
                         activeforeground="#ffffff", activebackground="#2a4563",
                         relief="flat", bd=0, cursor="hand2", padx=12, pady=8,
                         font=("DejaVu Sans", size, "bold"), width=width,
                         highlightthickness=0)

    def _desktop_click(self, event: tk.Event) -> None:
        current = self.canvas.find_withtag("current")
        if not current:
            return
        tags = self.canvas.gettags(current[-1])
        for tag in tags:
            if tag.startswith("app:"):
                self.launch(tag.split(":", 1)[1])
                return

    def launch(self, app_id: str) -> None:
        app = next((a for a in APPS if a["id"] == app_id), None)
        if app_id == "settings":
            self.open_settings()
            return
        if app is None:
            app = self.dynamic_apps.get(app_id)
        if app is None:
            return
        command = app.get("cmd")
        if not _available(command):
            messagebox.showwarning(self._text("Mirape"), self._message(
                "{name} is not installed or its launcher is unavailable.", name=app["name"]), parent=self.root)
            return
        try:
            options = {"start_new_session": True, "stdout": subprocess.DEVNULL,
                       "stderr": subprocess.DEVNULL}
            if app.get("cwd"):
                options["cwd"] = app["cwd"]
            subprocess.Popen(command, **options)
        except OSError as exc:
            messagebox.showerror(self._text("Mirape"), self._message(
                "Could not start {name}: {error}", name=app["name"], error=str(exc)), parent=self.root)

    def open_launcher(self) -> None:
        if self.launcher and self.launcher.winfo_exists():
            self.launcher.destroy()
        win = tk.Toplevel(self.root)
        self.launcher = win
        win.overrideredirect(True)
        win.attributes("-topmost", True)
        win.configure(bg="#111d31", highlightthickness=1, highlightbackground="#3a5875")
        width, height = min(570, self.sw-30), min(510, self.sh-self.panel_h-30)
        x, y = (self.sw - width - 18 if self.rtl else 18), self.sh-self.panel_h-height-12
        win.geometry(f"{width}x{height}+{x}+{y}")
        head = tk.Frame(win, bg="#111d31")
        head.pack(fill="x", padx=20, pady=(18, 10))
        tk.Label(head, text=self._text("Applications"), bg="#111d31", fg=TEXT,
                 font=("DejaVu Sans", 18, "bold")).pack(anchor="w")
        tk.Label(head, text=self._text("Search and open an app"), bg="#111d31", fg=MUTED,
                 font=("DejaVu Sans", 9)).pack(anchor="w", pady=(3, 12))
        search = tk.Entry(win, bg="#1d2c44", fg=TEXT, insertbackground=TEXT,
                          relief="flat", font=("DejaVu Sans", 11))
        search.pack(fill="x", padx=20, ipady=10)
        listing = tk.Frame(win, bg="#111d31")
        listing.pack(fill="both", expand=True, padx=16, pady=14)
        scroll = tk.Scrollbar(listing, orient="vertical")
        canvas = tk.Canvas(listing, bg="#111d31", highlightthickness=0,
                           yscrollcommand=scroll.set, bd=0)
        scroll.configure(command=canvas.yview)
        scroll.pack(side="right", fill="y")
        canvas.pack(side="left", fill="both", expand=True)
        body = tk.Frame(canvas, bg="#111d31")
        body_window = canvas.create_window((0, 0), window=body, anchor="nw")
        body.bind("<Configure>", lambda _e: canvas.configure(scrollregion=canvas.bbox("all")))
        canvas.bind("<Configure>", lambda e: canvas.itemconfigure(body_window, width=e.width))
        self.dynamic_apps = {a["id"]: a for a in self._discover_desktop_apps()}
        app_list = [
            {**app, "name": _translate(self.language, app["name"]),
             "subtitle": _translate(self.language, app["subtitle"])}
            for app in APPS
        ] + list(self.dynamic_apps.values())
        def populate(*_args) -> None:
            for child in body.winfo_children():
                child.destroy()
            query = search.get().strip().casefold()
            matches = [a for a in app_list if query in a["name"].casefold() or query in a["subtitle"].casefold()]
            if not matches:
                tk.Label(body, text=self._text("No apps found. Try another search."),
                         bg="#111d31", fg=MUTED,
                         font=("DejaVu Sans", 10)).grid(
                             row=0, column=0, columnspan=2, sticky="ew", pady=28)
            for i, app in enumerate(matches):
                row, col = divmod(i, 2)
                if self.rtl:
                    col = 1 - col
                tile = tk.Frame(body, bg="#192942", highlightthickness=1, highlightbackground="#263d59")
                tile.grid(row=row, column=col, sticky="nsew", padx=5, pady=5, ipady=4)
                tk.Label(tile, text=app["icon"], bg=app["color"], fg="#ffffff",
                         width=3, font=("DejaVu Sans", 14, "bold")).pack(side="left", padx=10, pady=10)
                labels = tk.Frame(tile, bg="#192942")
                labels.pack(side="left", fill="both", expand=True, pady=8)
                tk.Label(labels, text=_display_text(self.language, app["name"]), bg="#192942", fg=TEXT,
                         font=("DejaVu Sans", 9, "bold")).pack(anchor="w")
                tk.Label(labels, text=_display_text(self.language, app["subtitle"]), bg="#192942", fg=MUTED,
                         font=("DejaVu Sans", 8)).pack(anchor="w")
                for widget in (tile, *tile.winfo_children(), *labels.winfo_children()):
                    widget.bind("<Button-1>", lambda _e, app_key=app["id"]: (win.destroy(), self.launch(app_key)))
            for col in range(2):
                body.grid_columnconfigure(col, weight=1)
            canvas.yview_moveto(0)
        search.bind("<KeyRelease>", populate)
        search.bind("<Escape>", lambda _e: win.destroy())
        search.bind("<Return>", lambda _e: self.launch(APPS[0]["id"]) if not search.get() else self._launch_first_match(search.get(), win))
        populate()
        search.focus_set()

    def _discover_desktop_apps(self) -> list[dict]:
        """Read installed XDG launchers, including Flatpak-exported applications."""
        home = pathlib.Path.home()
        xdg_data_home = pathlib.Path(os.environ.get("XDG_DATA_HOME", str(home / ".local/share")))
        candidates = [xdg_data_home / "applications",
                      xdg_data_home / "flatpak/exports/share/applications",
                      pathlib.Path("/var/lib/flatpak/exports/share/applications"),
                      pathlib.Path("/usr/local/share/applications")]
        data_dirs = os.environ.get("XDG_DATA_DIRS", "/usr/local/share:/usr/share").split(":")
        candidates.extend(pathlib.Path(d) / "applications" for d in data_dirs if d)
        seen_files: set[str] = set()
        seen_names = {
            name.casefold()
            for app in APPS
            for name in (app["name"], _translate(self.language, app["name"]))
        }
        found: list[dict] = []
        palette = ["#4d94e8", "#27b6a3", "#a088e9", "#d28bdf", "#d99b57", "#5d9dba"]
        for directory in candidates:
            if not directory.is_dir():
                continue
            try:
                entries = sorted(directory.glob("*.desktop"), key=lambda p: p.name.casefold())
            except OSError:
                continue
            for path in entries:
                if path.name in seen_files:
                    continue
                seen_files.add(path.name)
                try:
                    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
                except OSError:
                    continue
                fields: dict[str, str] = {}
                in_desktop_entry = False
                for line in lines:
                    line = line.strip()
                    if line == "[Desktop Entry]":
                        in_desktop_entry = True
                        continue
                    if line.startswith("[") and line.endswith("]") and line != "[Desktop Entry]":
                        if in_desktop_entry:
                            break
                        continue
                    if in_desktop_entry and "=" in line and not line.startswith("#"):
                        key, value = line.split("=", 1)
                        fields[key] = value.strip()
                if fields.get("Type", "Application") != "Application":
                    continue
                if fields.get("NoDisplay", "false").lower() == "true" or fields.get("Hidden", "false").lower() == "true":
                    continue
                def localized_field(key: str) -> str:
                    for tag in (self.locale_tag, self.language):
                        value = fields.get(f"{key}[{tag}]", "").strip()
                        if value:
                            return value
                    return fields.get(key, "").strip()

                name = localized_field("Name")
                if not name or name.casefold() in seen_names:
                    continue
                raw_exec = fields.get("Exec", "").strip()
                if not raw_exec:
                    continue
                try:
                    command = shlex.split(raw_exec)
                except ValueError:
                    continue
                cleaned: list[str] = []
                for token in command:
                    if token in {"%f", "%F", "%u", "%U", "%i", "%c", "%k"}:
                        continue
                    token = re.sub(r"%(?:[fFuUdDnNickvm%])", "", token)
                    if token:
                        cleaned.append(token)
                if not cleaned:
                    continue
                try_exec = fields.get("TryExec", "").strip()
                if try_exec and not shutil.which(try_exec):
                    continue
                if not shutil.which(cleaned[0]):
                    continue
                if fields.get("Terminal", "false").lower() == "true":
                    cleaned = ["xterm", "-T", name, "-e", *cleaned]
                    if not shutil.which("xterm"):
                        continue
                generic = localized_field("GenericName") or localized_field("Comment")
                subtitle = generic if generic else "Installed application"
                cwd = fields.get("Path", "").strip()
                found.append({"id": f"desktop:{path.name}", "name": name,
                              "subtitle": subtitle[:54], "icon": name[:1].upper(),
                              "color": palette[len(found) % len(palette)],
                              "cmd": cleaned, "cwd": cwd if cwd and pathlib.Path(cwd).is_dir() else None})
                seen_names.add(name.casefold())
        return found

    def _launch_first_match(self, query: str, win: tk.Toplevel) -> None:
        for app in [*APPS, *self.dynamic_apps.values()]:
            name = _translate(self.language, app["name"])
            subtitle = _translate(self.language, app["subtitle"])
            if query.casefold() in name.casefold() or query.casefold() in subtitle.casefold():
                win.destroy()
                self.launch(app["id"])
                return

    def toggle_launcher(self) -> None:
        if self.launcher and self.launcher.winfo_exists():
            self.launcher.destroy()
            self.launcher = None
        else:
            self.open_launcher()

    def close_popups(self) -> None:
        for win in (self.launcher, self.settings):
            if win and win.winfo_exists():
                win.destroy()
        self.launcher = self.settings = None

    def open_settings(self) -> None:
        if self.settings and self.settings.winfo_exists():
            self.settings.lift()
            return
        win = tk.Toplevel(self.root)
        self.settings = win
        win.title(self._text("Mirape Settings"))
        win.configure(bg="#111d31")
        win.geometry("510x490")
        win.minsize(470, 460)
        win.transient(self.root)
        win.attributes("-topmost", True)
        tk.Label(win, text=self._text("Settings"), bg="#111d31", fg=TEXT,
                 font=("DejaVu Sans", 20, "bold")).pack(anchor="w", padx=24, pady=(22, 3))
        tk.Label(win, text=self._text("Make Mirape feel like your own."), bg="#111d31", fg=MUTED,
                 font=("DejaVu Sans", 9)).pack(anchor="w", padx=25, pady=(0, 18))
        section = tk.Frame(win, bg="#192942")
        section.pack(fill="x", padx=22, pady=5)
        tk.Label(section, text=self._text("Appearance"), bg="#192942", fg=TEXT,
                 font=("DejaVu Sans", 10, "bold")).pack(anchor="w", padx=14, pady=(12, 4))
        choices = tk.Frame(section, bg="#192942")
        choices.pack(anchor="w", padx=10, pady=(3, 12))
        for color, label in [(ACCENT, "Mint"), (ACCENT2, "Blue"), ("#d7a2ff", "Violet"), ("#f3b76b", "Amber")]:
            b = tk.Button(choices, text=self._text(label), bg=color, fg="#102033", relief="flat", bd=0,
                          padx=12, pady=7, command=lambda c=color: self._set_accent(c))
            b.pack(side="left", padx=4)
        section2 = tk.Frame(win, bg="#192942")
        section2.pack(fill="x", padx=22, pady=8)
        tk.Label(section2, text=self._text("System"), bg="#192942", fg=TEXT,
                 font=("DejaVu Sans", 10, "bold")).pack(anchor="w", padx=14, pady=(12, 7))
        actions = [("Display", ["arandr"]), ("Network", ["nm-connection-editor"]),
                   ("Sound", ["pavucontrol"]), ("System monitor", ["top"])]
        for title, cmd in actions:
            if title == "System monitor":
                cmd = ["xterm", "-T", self._text("System monitor"), "-e", "top"]
            self._button(section2, self._text(title), lambda c=cmd: self._run_tool(c), TEXT, "#243956", 9).pack(side="left", padx=5, pady=(0, 12))
        language_frame = tk.Frame(win, bg="#192942")
        language_frame.pack(fill="x", padx=22, pady=5)
        tk.Label(language_frame, text=self._text("Language"), bg="#192942", fg=TEXT,
                 font=("DejaVu Sans", 10, "bold")).pack(side="left", padx=14, pady=10)
        language_labels = {code: _display_text(code, name) for code, name in LANGUAGES.items()}
        language_choice = tk.StringVar(value=language_labels[self.language])
        tk.OptionMenu(language_frame, language_choice, *language_labels.values(),
                      command=lambda label: self._select_language(label)).pack(side="right", padx=12)
        self._button(win, self._text("Close"), win.destroy, TEXT, "#253c59", 9).pack(anchor="e", padx=24, pady=12)

    def open_power_menu(self) -> None:
        menu = tk.Toplevel(self.root)
        menu.overrideredirect(True)
        menu.attributes("-topmost", True)
        menu.configure(bg="#111d31", highlightthickness=1, highlightbackground="#3a5875")
        menu_x = 8 if self.rtl else max(8, self.sw-238)
        menu.geometry(f"220x170+{menu_x}+{self.sh-self.panel_h-178}")
        tk.Label(menu, text=self._text("Power"), bg="#111d31", fg=TEXT,
                 font=("DejaVu Sans", 13, "bold")).pack(anchor="w", padx=15, pady=(12, 7))
        self._button(menu, self._text("Log out"), lambda: (menu.destroy(), self.root.destroy()),
                     TEXT, "#20334e", 9).pack(fill="x", padx=10, pady=3)
        self._button(menu, self._text("Restart"), lambda: self._power_action("reboot", menu),
                     TEXT, "#20334e", 9).pack(fill="x", padx=10, pady=3)
        self._button(menu, self._text("Shut down"), lambda: self._power_action("poweroff", menu),
                     TEXT, "#20334e", 9).pack(fill="x", padx=10, pady=3)

    def _power_action(self, action: str, menu: tk.Toplevel) -> None:
        prompt = "Do you want to restart this computer?" if action == "reboot" else "Do you want to shut down this computer?"
        if not messagebox.askyesno("MIRAOS", self._text(prompt), parent=menu):
            return
        try:
            subprocess.Popen(["systemctl", action], start_new_session=True,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as exc:
            error = "Could not restart: {error}" if action == "reboot" else "Could not shut down: {error}"
            messagebox.showerror("MIRAOS", self._message(error, error=str(exc)), parent=menu)

    def _load_accent(self) -> str:
        try:
            value = self.accent_path.read_text(encoding="utf-8").strip()
        except OSError:
            return ACCENT
        return value if re.fullmatch(r"#[0-9a-fA-F]{6}", value) else ACCENT

    def _select_language(self, label: str) -> None:
        language = next((code for code, name in LANGUAGES.items()
                         if _display_text(code, name) == label), None)
        if language is not None:
            self._set_language(language)

    def _set_language(self, language: str) -> None:
        if language not in LANGUAGES or language == self.language:
            return
        try:
            self.language_path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
            self.language_path.write_text(language + "\n", encoding="utf-8")
        except OSError as exc:
            messagebox.showwarning(
                self._text("Mirape Settings"),
                self._message("Could not save language preference: {error}", error=str(exc)),
                parent=self.settings,
            )
            return
        environment = os.environ.copy()
        environment["LANG"] = LOCALE_NAMES[language]
        environment["LANGUAGE"] = f"{LOCALE_TAGS[language]}:{language}"
        os.execvpe(sys.executable, [sys.executable, *sys.argv], environment)

    def _set_accent(self, color: str) -> None:
        if not re.fullmatch(r"#[0-9a-fA-F]{6}", color):
            return
        self.accent = color
        try:
            self.accent_path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
            self.accent_path.write_text(color + "\n", encoding="utf-8")
        except OSError as exc:
            messagebox.showwarning(self._text("Mirape Settings"), self._message(
                "Theme changed for this session, but could not be saved: {error}", error=str(exc)),
                parent=self.settings)
        self.status.configure(fg=color)
        self.brand_button.configure(bg=color)
        self._draw_desktop()

    def _run_tool(self, command: list[str]) -> None:
        if not shutil.which(command[0]):
            messagebox.showinfo(self._text("Mirape Settings"), self._message(
                "{name} is not installed in this build.", name=command[0]), parent=self.settings)
            return
        try:
            subprocess.Popen(command, start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as exc:
            messagebox.showerror(self._text("Mirape Settings"), self._message(
                "Could not start {name}: {error}", name=command[0], error=str(exc)), parent=self.settings)

    def _start_ipc(self) -> None:
        try:
            RUNTIME.mkdir(mode=0o700, parents=True, exist_ok=True)
            try:
                SOCKET.unlink()
            except FileNotFoundError:
                pass
            server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            server.bind(str(SOCKET))
            os.chmod(SOCKET, 0o600)
            server.listen(4)
            server.settimeout(1.0)
            self._server = server
            threading.Thread(target=self._ipc_loop, daemon=True).start()
        except OSError:
            pass

    def _ipc_loop(self) -> None:
        while self._server:
            try:
                conn, _ = self._server.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            with conn:
                try:
                    msg = conn.recv(64).decode("utf-8", "replace").strip()
                    if msg == "toggle-launcher":
                        self.root.after(0, self.toggle_launcher)
                except OSError:
                    pass

    def _tick(self) -> None:
        now = _dt.datetime.now()
        self.clock.configure(text=now.strftime("%H:%M"))
        try:
            state = subprocess.run(["nmcli", "-t", "-f", "STATE", "general"],
                                   capture_output=True, text=True, timeout=1).stdout.strip()
            status = "● Online" if state.startswith("connected") else "○ Offline"
            self.net_label.configure(text=self._text(status),
                                     fg="#8fe0c8" if state.startswith("connected") else "#d8ad76")
        except (OSError, subprocess.TimeoutExpired):
            pass
        self.root.after(5000, self._tick)

    def run(self) -> None:
        try:
            self.root.mainloop()
        finally:
            if self._server:
                self._server.close()
            try:
                SOCKET.unlink()
            except OSError:
                pass


def toggle_from_cli() -> int:
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
            client.settimeout(1.0)
            client.connect(str(SOCKET))
            client.sendall(b"toggle-launcher")
        return 0
    except OSError as exc:
        print(f"Mirape launcher is not running: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    if "--toggle-launcher" in sys.argv:
        raise SystemExit(toggle_from_cli())
    MirapeShell().run()
