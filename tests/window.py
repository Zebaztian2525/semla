"""The window in a host: the built plugin's real window, in an X11 window of a small CLAP host, with the
sequencer panel unfolded and folded in. Checks the sizes the host is asked for, that the window inside
gets them, and that the panel is drawn inside it. And that the button for an old project's Keytrack
changes that in its saved state, and nothing else; and that the buttons for Tone's model do. And typing
a knob's value in, after an Alt+click on it or a double-click on its value: which gestures the host gets,
and with which keys of the display's own keyboard layout (`setxkbmap se` before it: the Swedish one). And
dragging knobs, with the switch Fine under Cutoff and with Shift.

The clicks are sent to the plugin's window alone: the pointer isn't moved. The test shows a window for
some seconds; to keep it off the screen, run it in a display of its own, for example

    LIBGL_ALWAYS_SOFTWARE=1 XWAYLAND_NO_GLAMOR=1 kwin_wayland --virtual --xwayland \\
        --width 2200 --height 1200 --exit-with-session \\
        "python3 tests/window.py target/bundled/Semla.clap"

usage: python3 tests/window.py target/bundled/Semla.clap [--pictures DIR]      (Linux, X11)
"""
import ctypes as C
import json
import os
import struct
import sys
import time

from state_compat import (
    Entry, Factory, Get, GetExt, Host, InEvents, IStream, OStream, OutEvents, PLUGIN_ID, PP, Push, Read,
    Req, Size, Version, Write,
)

X = C.CDLL("libX11.so.6")
X.XOpenDisplay.restype = X.XDefaultRootWindow.restype = C.c_void_p
X.XGetImage.restype = C.c_void_p
X.XkbKeycodeToKeysym.restype = C.c_ulong
SHIFT, ALT = 1 << 0, 1 << 3
WINDOW = C.c_ulong


class Image(C.Structure):
    _fields_ = [("width", C.c_int), ("height", C.c_int), ("xoffset", C.c_int), ("format", C.c_int),
                ("data", C.POINTER(C.c_ubyte)), ("byte_order", C.c_int), ("unit", C.c_int),
                ("bit_order", C.c_int), ("pad", C.c_int), ("depth", C.c_int),
                ("bytes_per_line", C.c_int), ("bits_per_pixel", C.c_int)]


class PointerEvent(C.Structure):
    """XButtonEvent, and XMotionEvent (whose last fields are smaller)."""
    _fields_ = [("type", C.c_int), ("serial", C.c_ulong), ("sent", C.c_int), ("display", C.c_void_p),
                ("window", WINDOW), ("root", WINDOW), ("subwindow", WINDOW), ("time", C.c_ulong),
                ("x", C.c_int), ("y", C.c_int), ("x_root", C.c_int), ("y_root", C.c_int),
                ("state", C.c_uint), ("button", C.c_uint), ("same_screen", C.c_int),
                ("padding", C.c_long * 24)]


class ParamEvent(C.Structure):
    """clap_event_param_value; a gesture's begins with the same fields, up to the parameter's id."""
    _fields_ = [("size", C.c_uint32), ("time", C.c_uint32), ("space", C.c_uint16), ("type", C.c_uint16),
                ("flags", C.c_uint32), ("param", C.c_uint32), ("cookie", C.c_void_p),
                ("note", C.c_int32), ("port", C.c_int16), ("channel", C.c_int16), ("key", C.c_int16),
                ("value", C.c_double)]


class ClapWindow(C.Structure):
    _fields_ = [("api", C.c_char_p), ("x11", C.c_ulong)]


U32 = C.POINTER(C.c_uint32)
Simple = C.CFUNCTYPE(C.c_bool, PP)


class Gui(C.Structure):
    _fields_ = [
        ("is_api_supported", C.CFUNCTYPE(C.c_bool, PP, C.c_char_p, C.c_bool)),
        ("get_preferred_api", C.c_void_p),
        ("create", C.CFUNCTYPE(C.c_bool, PP, C.c_char_p, C.c_bool)),
        ("destroy", C.CFUNCTYPE(None, PP)),
        ("set_scale", C.CFUNCTYPE(C.c_bool, PP, C.c_double)),
        ("get_size", C.CFUNCTYPE(C.c_bool, PP, U32, U32)),
        ("can_resize", Simple), ("get_resize_hints", C.c_void_p), ("adjust_size", C.c_void_p),
        ("set_size", C.CFUNCTYPE(C.c_bool, PP, C.c_uint32, C.c_uint32)),
        ("set_parent", C.CFUNCTYPE(C.c_bool, PP, C.POINTER(ClapWindow))),
        ("set_transient", C.c_void_p), ("suggest_title", C.c_void_p),
        ("show", Simple), ("hide", Simple),
    ]


HostP = C.POINTER(Host)


class HostGui(C.Structure):
    _fields_ = [("resize_hints_changed", Req),
                ("request_resize", C.CFUNCTYPE(C.c_bool, HostP, C.c_uint32, C.c_uint32)),
                ("request_show", C.CFUNCTYPE(C.c_bool, HostP)),
                ("request_hide", C.CFUNCTYPE(C.c_bool, HostP)),
                ("closed", C.CFUNCTYPE(None, HostP, C.c_bool))]


class State(C.Structure):
    _fields_ = [("save", C.CFUNCTYPE(C.c_bool, PP, C.POINTER(OStream))),
                ("load", C.CFUNCTYPE(C.c_bool, PP, C.POINTER(IStream)))]


class Params(C.Structure):
    _fields_ = [(name, C.c_void_p) for name in
                ("count", "get_info", "get_value", "value_to_text", "text_to_value")] + [
        ("flush", C.CFUNCTYPE(None, PP, C.POINTER(InEvents), C.POINTER(OutEvents)))]


class Session:
    """The plugin in a host with one window. `says_yes`: to every new size."""

    def __init__(self, path):
        self.display = C.c_void_p(X.XOpenDisplay(None))
        assert self.display, "no X11 display"
        self.root = WINDOW(X.XDefaultRootWindow(self.display))
        self.parent, self.asked, self.says_yes = None, [], True
        self.gui_calls = HostGui(
            Req(lambda h: None), HostGui._fields_[1][1](self.request_resize),
            HostGui._fields_[2][1](lambda h: True), HostGui._fields_[3][1](lambda h: True),
            HostGui._fields_[4][1](lambda h, d: None))
        self.get_ext = GetExt(
            lambda h, name: C.addressof(self.gui_calls) if name == b"clap.gui" else None)
        none = Req(lambda h: None)
        self.host = Host(Version(1, 2, 2), None, b"window test", b"", b"", b"1", self.get_ext, none,
                         none, none)
        self.library = C.CDLL(path)
        entry = Entry.in_dll(self.library, "clap_entry")
        entry.init(path.encode())
        self.factory = C.cast(entry.get_factory(b"clap.plugin-factory"), C.POINTER(Factory))
        self.plugin = self.factory.contents.create(self.factory, C.byref(self.host), PLUGIN_ID)
        assert self.plugin and self.plugin.contents.init(self.plugin)
        extension = lambda name, kind: C.cast(
            self.plugin.contents.get_extension(self.plugin, name), C.POINTER(kind)).contents
        self.gui, self.state = extension(b"clap.gui", Gui), extension(b"clap.state", State)
        self.params = extension(b"clap.params", Params)

    def request_resize(self, _host, width, height):
        # (On the window's own thread, as it comes; hosts look at the plugin's size then too.)
        self.asked.append((width, height))
        if not self.says_yes:
            return False
        assert self.size() == (width, height), "get_size while the host is asked"
        X.XResizeWindow(self.display, self.parent, width, height)
        X.XFlush(self.display)
        return self.gui.set_size(self.plugin, width, height)

    def size(self):
        width, height = C.c_uint32(), C.c_uint32()
        assert self.gui.get_size(self.plugin, C.byref(width), C.byref(height))
        return width.value, height.value

    def open(self, scale=None):
        self.asked.clear()
        assert self.gui.create(self.plugin, b"x11", False)
        if scale:
            assert self.gui.set_scale(self.plugin, scale)
        size = self.size()
        self.parent = WINDOW(X.XCreateSimpleWindow(self.display, self.root, 0, 0, *size, 0, 0, 0xff00ff))
        X.XMapWindow(self.display, self.parent)
        X.XSync(self.display, False)
        assert self.gui.set_parent(self.plugin, C.byref(ClapWindow(b"x11", self.parent.value)))
        self.gui.show(self.plugin)
        # (The display's own pointer may be over the window: out of the way, so no help tip shows.)
        self.settle()
        self.pointer("move", 2, 2)
        self.settle()

    def close(self):
        self.gui.destroy(self.plugin)
        self.settle(0.5)
        X.XDestroyWindow(self.display, self.parent)
        X.XSync(self.display, False)

    def settle(self, seconds=1.2):
        time.sleep(seconds)

    def inner(self):
        """The plugin's window in the host's."""
        root, parent, children, count = WINDOW(), WINDOW(), C.POINTER(WINDOW)(), C.c_uint()
        X.XQueryTree(self.display, self.parent, C.byref(root), C.byref(parent), C.byref(children),
                     C.byref(count))
        assert count.value == 1, f"{count.value} windows"
        return WINDOW(children[0])

    def geometry(self, window):
        root, x, y = WINDOW(), C.c_int(), C.c_int()
        width, height, border, depth = C.c_uint(), C.c_uint(), C.c_uint(), C.c_uint()
        X.XGetGeometry(self.display, window, *map(C.byref, (root, x, y, width, height, border, depth)))
        return (x.value, y.value), (width.value, height.value)

    def pointer(self, kind, x, y, held=False, keys=0):
        types = {"press": (4, 1 << 2), "release": (5, 1 << 3), "move": (6, 1 << 6)}
        number, mask = types[kind]
        event = PointerEvent(type=number, display=self.display, window=self.inner(), root=self.root,
                             x=x, y=y, state=(1 << 8 if held else 0) | keys, same_screen=1,
                             button=0 if kind == "move" else 1)
        X.XSendEvent(self.display, self.inner(), False, C.c_long(mask), C.byref(event))
        X.XSync(self.display, False)
        time.sleep(0.06)

    def click(self, x, y):
        self.pointer("move", x, y)
        self.pointer("press", x, y)
        self.pointer("release", x, y, held=True)
        self.settle()

    def key(self, name):
        """One key: a character as the display's layout has it, or "Return" or "Escape"."""
        wanted = {"Return": 0xff0d, "Escape": 0xff1b}.get(name) or ord(name)
        level, code = next((level, code) for level in (0, 1) for code in range(9, 120)
                           if X.XkbKeycodeToKeysym(self.display, code, 0, level) == wanted)
        for number, mask in ((2, 1 << 0), (3, 1 << 1)):
            event = PointerEvent(type=number, display=self.display, window=self.inner(), root=self.root,
                                 state=SHIFT if level else 0, button=code, same_screen=1)
            X.XSendEvent(self.display, self.inner(), False, C.c_long(mask), C.byref(event))
            X.XSync(self.display, False)
            time.sleep(0.04)

    def type(self, text, end=None):
        for character in text:
            self.key(character)
        if end:
            self.key(end)
        self.settle(0.3)

    def alt_click(self, x, y):
        self.pointer("move", x, y, keys=ALT)
        self.pointer("press", x, y, keys=ALT)
        self.pointer("release", x, y, held=True, keys=ALT)
        self.settle(0.6)

    def drag(self, x, y, up, keys=0):
        """From (x, y) up by `up` pixels, 10 at a time."""
        self.pointer("move", x, y, keys=keys)
        self.pointer("press", x, y, keys=keys)
        for step in range(1, abs(up) // 10 + 1):
            self.pointer("move", x, y - step * 10 * (1 if up > 0 else -1), held=True, keys=keys)
        self.pointer("release", x, y - up, held=True, keys=keys)
        self.settle(0.6)

    def double_click(self, x, y):
        self.pointer("move", x, y)
        for _ in range(2):
            self.pointer("press", x, y)
            self.pointer("release", x, y, held=True)
        self.settle(0.6)

    def heard(self):
        """What the host gets with a flush: ("begin" / "value" / "end", the parameter's id, the value)."""
        events = []

        def push(_list, header):
            event = C.cast(header, C.POINTER(ParamEvent)).contents
            kind = {5: "value", 7: "begin", 8: "end"}.get(event.type, event.type)
            events.append((kind, event.param, event.value if kind == "value" else None))
            return True

        none = InEvents(None, Size(lambda l: 0), Get(lambda l, i: None))
        self.params.flush(self.plugin, C.byref(none), C.byref(OutEvents(None, Push(push))))
        self.settle(0.3)
        return events

    def set_by_clicks(self, *places):
        """The parameters after clicks, which a host that isn't processing takes with a flush."""
        for place in places:
            self.click(*place)
        none = InEvents(None, Size(lambda l: 0), Get(lambda l, i: None))
        sink = OutEvents(None, Push(lambda l, e: True))
        self.params.flush(self.plugin, C.byref(none), C.byref(sink))
        self.settle()
        return self.save()["params"]

    def picture(self):
        """What is in the host's window: rows of (r, g, b)."""
        _, (width, height) = self.geometry(self.parent)
        pointer = X.XGetImage(self.display, self.parent, 0, 0, width, height, C.c_ulong(-1), 2)
        image = C.cast(C.c_void_p(pointer), C.POINTER(Image)).contents
        data = C.string_at(image.data, image.bytes_per_line * height)
        step = image.bits_per_pixel // 8
        rows = []
        for y in range(height):
            row = data[y * image.bytes_per_line:][:width * step]
            rows.append([(row[i + 2], row[i + 1], row[i]) for i in range(0, width * step, step)])
        return rows

    def save(self):
        out = bytearray()
        write = Write(lambda s, b, n: (out.extend(C.string_at(b, n)), n)[1])
        assert self.state.save(self.plugin, C.byref(OStream(None, write)))
        # (nih-plug puts the length first.)
        return json.loads(out[8:8 + struct.unpack("<Q", out[:8])[0]])

    def load(self, state):
        data, at = json.dumps(state).encode(), [0]
        data = struct.pack("<Q", len(data)) + data

        def read(_stream, buffer, count):
            part = data[at[0]:at[0] + count]
            C.memmove(buffer, part, len(part))
            at[0] += len(part)
            return len(part)

        assert self.state.load(self.plugin, C.byref(IStream(None, Read(read))))


def main():
    session = Session(os.path.abspath(sys.argv[1]))
    pictures = sys.argv[sys.argv.index("--pictures") + 1] if "--pictures" in sys.argv else None
    failures = []

    def check(what, ok, more=""):
        print(f"{'ok' if ok else 'FAIL':4} {what}{'' if ok else f'  {more}'}", flush=True)
        if not ok:
            failures.append(what)

    BACKGROUND_OF_THE_HOST = (0xff, 0, 0xff)

    def is_shown(what, size, sequencer):
        inner = session.geometry(session.inner())
        outer = session.geometry(session.parent)[1]
        saved = json.loads(session.save()["fields"]["state"])["sequencer_panel"]
        check(f"{what}: the window is {size[0]} × {size[1]}, inside and outside",
              inner == ((0, 0), size) and outer == session.size() == size and saved == sequencer,
              f"{inner} {outer} {session.size()} {saved}")
        rows = session.picture()
        if pictures:
            name = what.replace(" ", "-").replace(",", "")
            with open(os.path.join(pictures, f"{name}.ppm"), "wb") as file:
                file.write(b"P6 %d %d 255\n" % (len(rows[0]), len(rows)))
                file.write(bytes(c for row in rows for pixel in row for c in pixel))
        # Drawn all over, with the margin's one colour along every edge, and something to the right.
        edge = rows[3][3]
        sides = [rows[3], rows[-3]] + [[row[x] for row in rows] for x in (3, -3)]
        corner = 26  # (The resize corner, at scale 1.5 too.)
        clean = all(p == edge for side in sides for p in side[:-corner])
        host = any(BACKGROUND_OF_THE_HOST in row for row in rows)
        check(f"{what}: all of it is drawn, and nothing over its edges",
              clean and not host and edge != (0, 0, 0), f"{edge} {clean} {host}")

    button = lambda scale: (round((860 - 12 - 31) * scale), round((12 + 11) * scale))
    old = session.save()
    fields = json.loads(old["fields"]["state"])
    del fields["sequencer_panel"], fields["keytrack_note_only"], fields["fine_drag"]
    old["fields"]["state"] = json.dumps({**fields, "version": 9})

    session.load(old)
    session.open()
    is_shown("an old project", (860, 560), False)
    session.click(*button(1.0))
    check("the host is asked once, for the new size", session.asked == [(1296, 560)], session.asked)
    is_shown("unfolded", (1296, 560), True)
    unfolded = session.save()
    session.close()
    session.open()
    is_shown("opened unfolded", (1296, 560), True)
    check("and the host isn't asked for anything", session.asked == [], session.asked)
    session.click(*button(1.0))
    check("folded in: the host is asked once", session.asked == [(860, 560)], session.asked)
    is_shown("folded in", (860, 560), False)

    # Another instance's preset, while the window is open.
    session.load(unfolded)
    session.settle()
    is_shown("a preset with it unfolded", (1296, 560), True)
    session.load(old)
    session.settle()
    is_shown("a preset with it folded in", (860, 560), False)

    # An old project, whose Keytrack needs the trigger Note, until its button is clicked.
    field = lambda saved: json.loads(saved["fields"]["state"])
    before = session.save()
    check("an old project has Keytrack with the trigger Note only", field(before)["keytrack_note_only"])
    with_button = session.picture()
    session.click(581, 427)
    after = session.save()
    check("the button changes that, and nothing else",
          after["params"] == before["params"]
          and field(after) == {**field(before), "keytrack_note_only": False}, field(after))
    session.pointer("move", 2, 2)
    session.settle()
    is_shown("after the button", (860, 560), False)
    strip = lambda rows: [row[500:660] for row in rows[420:435]]
    check("and it is gone", strip(session.picture()) != strip(with_button)
          and len({pixel for row in strip(session.picture()) for pixel in row}) == 1)
    session.load(after)
    session.settle()
    check("also when the project is opened again", not field(session.save())["keytrack_note_only"])
    session.load(old)
    session.settle()

    # Tone's model: Ladder, with the slope's buttons off, and back.
    before = session.save()["params"]
    ladder = session.set_by_clicks((296, 174))
    check("the button Ladder changes Tone's model, and nothing else",
          ladder == {**before, "tone_model": {"string": "ladder"}}, ladder)
    is_shown("with Ladder", (860, 560), False)
    check("and the slope's buttons are off", session.set_by_clicks((383, 174)) == ladder)
    check("back to Clean", session.set_by_clicks((248, 174)) == before)
    check("where they are on again",
          session.set_by_clicks((383, 174)) == {**before, "slope": {"string": "24"}})
    session.load(old)
    session.settle()

    # Typing values in: Cutoff's knob and the value under it, and Output's.
    cutoff, cutoff_value, output = (47, 114), (47, 154), (370, 274)
    session.heard()
    before = session.save()["params"]

    def typed(what, name, value, tolerance):
        events = session.heard()
        after = session.save()["params"]
        got = after[name]["f32"]
        check(f"{what}: {name} is {value}, and nothing else changes",
              abs(got - value) <= tolerance and {**after, name: None} == {**before, name: None}, got)
        check(f"{what}: the host gets begin, value, end, once, for one parameter",
              [event[0] for event in events] == ["begin", "value", "end"]
              and len({event[1] for event in events}) == 1, events)
        before.update(after)

    def nothing(what):
        events = session.heard()
        check(f"{what}: nothing is changed", events == [] and session.save()["params"] == before, events)

    untouched = session.picture()
    session.alt_click(*cutoff)
    check("Alt+click opens a field over the value", session.picture() != untouched)
    if pictures:
        is_shown("typing", (860, 560), False)
    session.type("250 Hz", "Return")
    typed("Alt+click, 250 Hz, Enter", "cutoff", 250, 0.05)
    session.double_click(*cutoff_value)
    session.type("1,2k", "Return")
    typed("double-click on the value, 1,2k, Enter", "cutoff", 1200, 0.2)
    session.alt_click(*output)
    session.type("-3 dB")
    session.click(430, 5)
    typed("Alt+click, -3 dB, a click elsewhere", "output", -3, 0.001)
    cutoff_fine = (102, 194)
    for text, cents in (("25", 25), ("-10 c", -10), ("0", 0), ("+25 cent", 25)):
        session.alt_click(*cutoff_fine)
        session.type(text, "Return")
        typed(f"Alt+click, {text}, Enter", "cutoff_fine", cents, 0.001)
    session.alt_click(*cutoff_fine)
    session.type("25 Hz", "Return")
    nothing("Hz for Cutoff Fine")
    session.type("", "Escape")
    session.double_click(*cutoff_fine)
    typed("a double-click on Cutoff Fine resets it", "cutoff_fine", 0, 0)
    session.alt_click(*cutoff)
    session.type("99999", "Return")
    typed("over the range", "cutoff", 20000, 1)
    session.alt_click(*cutoff)
    session.type("300", "Escape")
    nothing("Esc")
    session.alt_click(*cutoff)
    session.type("abc", "Return")
    nothing("a text that is no value")
    session.type("440", "Return")
    typed("and typed again", "cutoff", 440, 0.1)
    session.double_click(*cutoff)
    typed("a double-click on the knob resets it", "cutoff", 1000, 0.1)
    session.load(old)
    session.settle()

    # Dragging, with Fine and with Shift: how far 40 pixels take a knob, as a part of its range.
    session.pointer("move", 2, 2)
    session.settle(0.5)
    fine, resonance = (47, 174), (101, 114)
    field_before = field(session.save())
    check("an old project has Fine off", field_before["fine_drag"] is False)
    session.heard()

    def dragged(what, name, place, part, keys=0):
        start = session.save()["params"]
        where = {"cutoff": lambda p: ((p["cutoff"]["f32"] - 20) / 19980) ** 0.25,  # (cutoff_param's skew)
                 "cutoff_fine": lambda p: (p["cutoff_fine"]["f32"] + 100) / 200,
                 "resonance": lambda p: p["resonance"]["f32"]}[name]
        up = 40 if where(start) < 0.5 else -40
        session.drag(*place, up, keys)
        events = session.heard()
        after = session.save()["params"]
        moved = (where(after) - where(start)) * (1 if up > 0 else -1)
        check(f"{what}: 40 pixels are {part:.0%} of {name}'s range, and nothing else changes",
              abs(moved - part) < 0.0011 and {**after, name: None} == {**start, name: None}, moved)
        kinds = [event[0] for event in events]
        check(f"{what}: the host gets begin, values, end, once, for one parameter",
              kinds[0] == "begin" and kinds[-1] == "end" and set(kinds[1:-1]) == {"value"}
              and len({event[1] for event in events}) == 1, events)

    dragged("a drag", "cutoff", cutoff, 0.2)
    dragged("Shift", "cutoff", cutoff, 0.02, SHIFT)
    dragged("Shift on another knob", "resonance", resonance, 0.02, SHIFT)
    dragged("a drag", "cutoff_fine", cutoff_fine, 0.2)
    dragged("Shift", "cutoff_fine", cutoff_fine, 0.02, SHIFT)
    without = session.picture()
    params_now = session.save()["params"]
    session.click(*fine)
    session.pointer("move", 2, 2)
    session.settle(0.5)
    check("the button Fine turns it on, and changes no parameter and nothing else",
          field(session.save()) == {**field_before, "fine_drag": True}
          and session.save()["params"] == params_now and session.heard() == [], field(session.save()))
    lit = lambda rows: rows[168][32]
    check("and is lit", lit(session.picture()) != lit(without), lit(without))
    is_shown("with Fine", (860, 560), False)
    dragged("Fine", "cutoff", cutoff, 0.02)
    dragged("Fine and Shift", "cutoff", cutoff, 0.02, SHIFT)
    dragged("Fine", "cutoff_fine", cutoff_fine, 0.02)
    dragged("Fine, another knob", "resonance", resonance, 0.2)
    saved = session.save()
    session.close()
    session.load(old)
    session.load(saved)
    session.open()
    check("Fine is saved with the project", field(session.save())["fine_drag"] is True)
    dragged("Fine, opened again", "cutoff", cutoff, 0.02)
    session.click(*fine)
    check("and off again", field(session.save())["fine_drag"] is False)
    session.heard()
    dragged("Fine off", "cutoff", cutoff, 0.2)
    session.load(old)
    session.settle()

    # Dragged smaller by the corner, then unfolded: at the same scale.
    session.pointer("move", 855, 555)
    session.pointer("press", 855, 555)
    for step in range(1, 11):
        session.pointer("move", 855 - 14 * step, 555 - 9 * step, held=True)
    session.pointer("release", 855 - 140, 555 - 90, held=True)
    session.settle()
    small = session.size()
    check("the corner makes it smaller", 700 < small[0] < 740 and 450 < small[1] < 480, small)
    is_shown("smaller", small, False)
    scale = min(small[0] / 860, small[1] / 560)
    session.click(*button(scale))
    is_shown("smaller, unfolded", (round(small[0] + 436 * scale), small[1]), True)
    session.click(*button(scale))
    is_shown("smaller, folded in", small, False)

    # A host that says no: drawn smaller, inside the same window; and folded in again.
    session.load(old)
    session.settle()
    session.says_yes = False
    session.click(*button(1.0))
    is_shown("a host that says no", (860, 560), True)
    session.click(*button(860 / 1296))
    is_shown("a host that says no, folded in", (860, 560), False)
    session.close()

    # A screen with a scale of its own: the host counts in its pixels.
    session.says_yes = True
    session.load(old)
    session.open(scale=1.5)
    is_shown("at scale 1.5", (1290, 840), False)
    session.click(*button(1.5))
    is_shown("at scale 1.5, unfolded", (1944, 840), True)
    session.click(*button(1.5))
    is_shown("at scale 1.5, folded in", (1290, 840), False)
    session.close()
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
