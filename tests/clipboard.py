"""Copy settings and Paste settings, in the built plugin's real windows (see window.py) and with the
display's real clipboard: from one instance to a new one, in the same host and in another process, the
parameters, the state and the sound are the same bit for bit, and the host gets a gesture for each
change. Settings from every older version there is a fixture of become what the same project does. And a
clipboard with anything else in it changes nothing.

It takes over the display's clipboard, and shows windows: run it in a display of its own, as window.py's
docs say. Needs xclip.

usage: python3 tests/clipboard.py target/bundled/Semla.clap [--pictures DIR]      (Linux, X11)
"""
import ctypes as C
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

# English, with no help tips, whatever this user has chosen (and their choice is left alone).
CONFIG = tempfile.mkdtemp(prefix="semla-test-")
os.environ["XDG_CONFIG_HOME"] = CONFIG

from state_compat import Get, InEvents, OutEvents, Push, Size, note_off, note_on, play_through, set_param, song, test_signal
from window import Session

COPY, PASTE = (262, 23), (355, 23)
HERE = Path(__file__).parent


def sound(session):
    notes = [(700, note_on(60, 0.5)), (9000, note_on(72, 0.9)), (15001, note_off(72)),
             (30000, note_on(48, 0.3)), (45000, note_off(60))]
    return play_through(session.plugin, test_signal(), notes, song=song())


def settings(session):
    """The parameters and the state (not the window's size)."""
    saved = session.save()
    return saved["params"], json.loads(saved["fields"]["state"])


def paste(session):
    """Click Paste settings; what the host gets."""
    for what in ("move", "press", "release"):
        session.pointer(what, *PASTE, held=what == "release")
    session.settle(0.7)
    return session.heard()


def host_sets(session, seed):
    """Every parameter somewhere in its range, as a host sets it."""
    rng = random.Random(seed)
    of = {"f32": rng.random, "bool": lambda: rng.randrange(2), "string": lambda: rng.randrange(2),
          "i32": lambda: rng.randrange(16)}
    now = session.save()["params"]
    events = [set_param(name, of[next(iter(value))]()) for name, value in now.items()]
    # (Something is heard.)
    events += [set_param("mix", 0.8), set_param("output", 0.5), set_param("low_cut", 0.1)]
    ins = InEvents(None, Size(lambda l: len(events)), Get(lambda l, i: C.addressof(events[i])))
    session.params.flush(session.plugin, C.byref(ins), C.byref(OutEvents(None, Push(lambda l, e: True))))


def leave(status):
    """At once, without the plugin library's own goodbyes."""
    shutil.rmtree(CONFIG, ignore_errors=True)
    sys.stdout.flush()
    os._exit(status)


def in_another_program(path):
    """(The other process.) Paste into a new instance, and print what it got."""
    session = Session(path)
    session.open()
    paste(session)
    print(json.dumps([settings(session), sound(session).hex()]))
    leave(0)


def main():
    path = os.path.abspath(sys.argv[1])
    if "--paste" in sys.argv:
        in_another_program(path)
    pictures = sys.argv[sys.argv.index("--pictures") + 1] if "--pictures" in sys.argv else None
    failures, owner = [], None

    def check(what, ok, more=""):
        print(f"{'ok' if ok else 'FAIL':4} {what}{'' if ok else f'  {str(more)[:600]}'}", flush=True)
        if not ok:
            failures.append(what)

    def clipboard(content, target="UTF8_STRING"):
        nonlocal owner
        old, owner = owner, subprocess.Popen(
            ["xclip", "-quiet", "-selection", "clipboard", "-t", target, "-i"],
            stdin=subprocess.PIPE, stderr=subprocess.DEVNULL)
        owner.stdin.write(content if isinstance(content, bytes) else content.encode())
        owner.stdin.close()
        first.settle(0.2)
        if old:
            old.terminate()
            old.wait()

    def in_clipboard():
        return subprocess.run(["xclip", "-selection", "clipboard", "-t", "UTF8_STRING", "-o"],
                              capture_output=True, timeout=10).stdout.decode()

    def picture(session, name):
        rows = session.picture()
        if pictures:
            with open(os.path.join(pictures, f"{name}.ppm"), "wb") as file:
                file.write(b"P6 %d %d 255\n" % (len(rows[0]), len(rows)))
                file.write(bytes(c for row in rows for pixel in row for c in pixel))
        return [row[455:695] for row in rows[14:32]]

    # From an instance with a pattern, a unit and an unfolded panel of its own, and every parameter set.
    project = json.loads((HERE / "fixtures/state-version12-ota-tone-24.json").read_text())
    field = json.loads(project["fields"]["state"])
    project["fields"]["state"] = json.dumps({**field, "seed": 4000000001, "sequencer_panel": True,
                                                "fine_drag": True})
    project["fields"]["editor-state"] = json.dumps({"size": [1296, 560]})
    first, second = Session(path), Session(path)
    first.load(project)
    host_sets(first, 1)
    copied = settings(first)
    first.open()
    first.heard()
    quiet = picture(first, "before")
    first.click(*COPY)
    check("Copy settings says so", picture(first, "copied") != quiet)
    check("and changes nothing", first.heard() == [] and settings(first) == copied)
    text = in_clipboard()
    check("the clipboard has them, under their heading", text.startswith("SEMLA-SETTINGS state-version 15\n"), text)

    second.open()
    second.heard()
    new = settings(second)
    changed = [name for name in new[0] if new[0][name] != copied[0][name]]
    events = paste(second)
    check(f"pasted in a new instance: every parameter ({len(changed)} changed) and the state are the same",
          settings(second) == copied and len(changed) > 25, settings(second))
    check("the host gets begin, value, end for each one changed",
          [e[0] for e in events] == ["begin", "value", "end"] * len(changed)
          and len({e[1] for e in events}) == len(changed)
          and all(len({e[1] for e in events[i:i + 3]}) == 1 for i in range(0, len(events), 3)), events)
    check("and the window is unfolded", second.asked == [(1296, 560)]
          and second.geometry(second.inner())[1] == second.size() == (1296, 560), second.asked)
    picture(second, "pasted")
    check("pasted again: nothing to change", paste(second) == [] and settings(second) == copied)

    other = subprocess.run([sys.executable, __file__, path, "--paste"], capture_output=True, timeout=60)
    there = json.loads(other.stdout.splitlines()[-1]) if other.stdout else [None, ""]
    check("pasted in another program: the same", there[0] == json.loads(json.dumps(copied)),
          other.stderr.decode()[-600:])
    sounds = [sound(first), sound(second), bytes.fromhex(there[1])]
    check(f"and all three sound the same, bit for bit ({len(sounds[0]) // 8} frames)",
          sounds[0] == sounds[1] == sounds[2] and any(sounds[0]))

    # Anything else in the clipboard, over settings unlike those in it.
    host_sets(second, 2)
    second.heard()
    before = settings(second)
    body = text.split("\n", 1)[1]
    for what, content in [
        ("empty", ""), ("some text", "Hej då, å ä ö 🎛"), ("settings without the heading", body),
        ("half of them", text[:len(text) // 2]), ("a broken value", text.replace('"mix":{"f32":', '"mix":{"f32":å')),
        ("a value out of the range", text.replace('"mix":{"f32":', '"mix":{"f32":99')),
        ("a newer version", text.replace("state-version 15", "state-version 16")),
        ("5 MB of text", "å" * 2_500_000), ("5 MB after the heading", text + "x" * 5_000_000),
        ("1 MB of brackets", "SEMLA-SETTINGS state-version 15\n" + "[{" * 500_000),
        ("no UTF-8", b"SEMLA-SETTINGS \xff\xfe\x00\xc3"),
    ]:
        clipboard(content)
        events = paste(second)
        check(f"{what}: nothing is changed", events == [] and settings(second) == before, events)
        said = picture(second, what.replace(" ", "-"))
        check(f"{what}: and the window says so", len({p for row in said for p in row}) > 5)
    clipboard(b"\x89PNG\r\n", "image/png")
    check("a picture: nothing is changed", paste(second) == [] and settings(second) == before)
    clipboard(text)
    paste(second)
    check("and then settings again: they are pasted", settings(second) == copied)
    second.close()
    first.close()

    # Settings from older versions: as the same project, opened.
    close = lambda a, b: a == b or (a.keys() == b.keys() == {"f32"} and
                                    abs(a["f32"] - b["f32"]) <= 2e-7 * abs(b["f32"]))
    opened, pasted = Session(path), Session(path)
    pasted.open()
    for name in ["version1", "version2-bandpass", "version6-ota", "version9-ota-low-glide", "version10-clean-1x-seq",
                 "version12-audio-old-keytrack-4x", "version13-ota-ladder", "version14-ota-ladder"]:
        json_text = (HERE / f"fixtures/state-{name}.json").read_text()
        old = json.loads(json_text)
        version = json.loads(old["fields"]["state"]).get("version", 1)
        opened.load(old)
        clipboard(f"SEMLA-SETTINGS state-version {version}\n{json_text}")
        paste(pasted)
        (want, state), (got, got_state) = settings(opened), settings(pasted)
        wrong = {key: (got[key], want[key]) for key in want if not close(got[key], want[key])}
        check(f"settings from {name}: as the project", not wrong and state == got_state, (wrong, got_state))
    pasted.close()
    if owner:
        owner.terminate()
        owner.wait()
    leave(1 if failures else 0)


if __name__ == "__main__":
    main()
