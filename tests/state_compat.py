"""State compatibility test: load every saved state in tests/fixtures into the built plugin through
CLAP (clap.state), save it again and check that the parameters survived and that the plugin's own
state field is what `state-NAME.expected.json` says (and, if there is one, that the parameters
in `state-NAME.expected-params.json` have those values: ones an older state didn't have).

A parameter `null` in `.expected-params.json` must be gone (one the migration replaced).

With `--compare OLD.clap` (a build of the version that saved the fixtures of one version) it
also plays the same signal through both plugins, each with the fixture loaded, and checks that
the new one sounds bit for bit as the old one did; except where the fixture's
`.expected-params.json` changes a value on purpose (`"sounds": "different"` in it, with why).

With `--play` too, the host plays (at 120 BPM, with the song position): for that a project without
the sequencer sounds as it did, too.

With `--notes` too, the signal is played through both with notes on the way (for an OLD that takes
notes, 0.5.0 or later).

usage: python3 tests/state_compat.py target/bundled/Semla.clap [--compare OLD.clap [--only PREFIX]
                                                                [--notes] [--play]]
(on macOS: .../Semla.clap/Contents/MacOS/Semla)
"""
import ctypes as C
import json
import struct
import sys
from pathlib import Path

# The plugin's CLAP_ID (src/lib.rs).
PLUGIN_ID = b"se.janne.semla"


class Version(C.Structure):
    _fields_ = [("major", C.c_uint32), ("minor", C.c_uint32), ("revision", C.c_uint32)]

class Host(C.Structure):
    pass

GetExt = C.CFUNCTYPE(C.c_void_p, C.POINTER(Host), C.c_char_p)
Req = C.CFUNCTYPE(None, C.POINTER(Host))
Host._fields_ = [
    ("version", Version), ("host_data", C.c_void_p),
    ("name", C.c_char_p), ("vendor", C.c_char_p), ("url", C.c_char_p), ("ver", C.c_char_p),
    ("get_extension", GetExt), ("request_restart", Req), ("request_process", Req),
    ("request_callback", Req),
]

class Plugin(C.Structure):
    pass

PP = C.POINTER(Plugin)
Plugin._fields_ = [
    ("desc", C.c_void_p), ("plugin_data", C.c_void_p),
    ("init", C.CFUNCTYPE(C.c_bool, PP)), ("destroy", C.CFUNCTYPE(None, PP)),
    ("activate", C.c_void_p), ("deactivate", C.c_void_p), ("start_processing", C.c_void_p),
    ("stop_processing", C.c_void_p), ("reset", C.c_void_p), ("process", C.c_void_p),
    ("get_extension", C.CFUNCTYPE(C.c_void_p, PP, C.c_char_p)), ("on_main_thread", C.c_void_p),
]

class Factory(C.Structure):
    pass

Factory._fields_ = [
    ("count", C.c_void_p), ("desc", C.c_void_p),
    ("create", C.CFUNCTYPE(PP, C.POINTER(Factory), C.POINTER(Host), C.c_char_p)),
]

class Entry(C.Structure):
    _fields_ = [
        ("version", Version), ("init", C.CFUNCTYPE(C.c_bool, C.c_char_p)),
        ("deinit", C.CFUNCTYPE(None)), ("get_factory", C.CFUNCTYPE(C.c_void_p, C.c_char_p)),
    ]

class IStream(C.Structure):
    pass

class OStream(C.Structure):
    pass

Read = C.CFUNCTYPE(C.c_int64, C.POINTER(IStream), C.c_void_p, C.c_uint64)
Write = C.CFUNCTYPE(C.c_int64, C.POINTER(OStream), C.c_void_p, C.c_uint64)
IStream._fields_ = [("ctx", C.c_void_p), ("read", Read)]
OStream._fields_ = [("ctx", C.c_void_p), ("write", Write)]

class AudioBuffer(C.Structure):
    _fields_ = [
        ("data32", C.POINTER(C.POINTER(C.c_float))), ("data64", C.c_void_p),
        ("channel_count", C.c_uint32), ("latency", C.c_uint32), ("constant_mask", C.c_uint64),
    ]

class InEvents(C.Structure):
    pass

class OutEvents(C.Structure):
    pass

Size = C.CFUNCTYPE(C.c_uint32, C.POINTER(InEvents))
Get = C.CFUNCTYPE(C.c_void_p, C.POINTER(InEvents), C.c_uint32)
Push = C.CFUNCTYPE(C.c_bool, C.POINTER(OutEvents), C.c_void_p)
InEvents._fields_ = [("ctx", C.c_void_p), ("size", Size), ("get", Get)]
OutEvents._fields_ = [("ctx", C.c_void_p), ("try_push", Push)]

class Process(C.Structure):
    _fields_ = [
        ("steady_time", C.c_int64), ("frames_count", C.c_uint32), ("transport", C.c_void_p),
        ("audio_inputs", C.POINTER(AudioBuffer)), ("audio_outputs", C.POINTER(AudioBuffer)),
        ("audio_inputs_count", C.c_uint32), ("audio_outputs_count", C.c_uint32),
        ("in_events", C.POINTER(InEvents)), ("out_events", C.POINTER(OutEvents)),
    ]

Activate = C.CFUNCTYPE(C.c_bool, PP, C.c_double, C.c_uint32, C.c_uint32)
Simple = C.CFUNCTYPE(C.c_bool, PP)
Deactivate = C.CFUNCTYPE(None, PP)
ProcessFn = C.CFUNCTYPE(C.c_int32, PP, C.POINTER(Process))

class State(C.Structure):
    _fields_ = [
        ("save", C.CFUNCTYPE(C.c_bool, PP, C.POINTER(OStream))),
        ("load", C.CFUNCTYPE(C.c_bool, PP, C.POINTER(IStream))),
    ]



def load_and_save(plugin_path, state_json, play=None, events=(), stop_at=None, song=None):
    """Load `state_json` into a fresh plugin instance through clap.state and return what it saves
    (and, with `play` a list of (left, right) blocks, the plugin's output for them as bytes;
    `events`, `stop_at` and `song`: what happens on the way, see `play_through`)."""
    lib = C.CDLL(plugin_path)
    entry = Entry.in_dll(lib, "clap_entry")
    assert entry.init(plugin_path.encode())
    factory = C.cast(entry.get_factory(b"clap.plugin-factory"), C.POINTER(Factory))
    no_ext = GetExt(lambda h, i: None)
    noop = Req(lambda h: None)
    host = Host(Version(1, 2, 2), None, b"state-test", b"", b"", b"0", no_ext, noop, noop, noop)
    plugin = factory.contents.create(factory, C.byref(host), PLUGIN_ID)
    assert plugin and plugin.contents.init(plugin)
    state = C.cast(plugin.contents.get_extension(plugin, b"clap.state"), C.POINTER(State))

    # nih-plug prefixes its JSON with the length as u64 LE. Hand it over in small chunks, like a
    # host streaming from disk might.
    blob = struct.pack("<Q", len(state_json)) + state_json
    pos = [0]

    def read(stream, buf, size):
        n = min(size, len(blob) - pos[0], 7)
        C.memmove(buf, blob[pos[0]:pos[0] + n], n)
        pos[0] += n
        return n

    reader = Read(read)
    assert state.contents.load(plugin, C.byref(IStream(None, reader))), "load failed"

    out = bytearray()

    def write(stream, buf, size):
        out.extend(C.string_at(buf, size))
        return size

    writer = Write(write)
    assert state.contents.save(plugin, C.byref(OStream(None, writer)))
    (length,) = struct.unpack("<Q", out[:8])
    played = play_through(plugin, play, events, stop_at, song) if play is not None else None
    plugin.contents.destroy(plugin)
    entry.deinit()
    saved = json.loads(out[8:8 + length])
    return saved if play is None else (saved, played)


RATE, BLOCK = 48000.0, 512


def test_signal(seconds=1.5):
    """A stereo test signal, in blocks: a sawtooth sweeping 55–880 Hz on the left, noise from a
    fixed generator on the right, both at about −6 dBFS, and a stretch of silence at the end."""
    import math
    n = int(RATE * seconds)
    left, right, seed, phase = [], [], 12345, 0.0
    for i in range(n):
        hz = 55.0 * 16 ** (i / n)
        phase = (phase + hz / RATE) % 1.0
        seed = (seed * 1103515245 + 12345) % 2 ** 31
        loud = i < n * 0.8
        left.append((phase * 2 - 1) * 0.5 if loud else 0.0)
        right.append((seed / 2 ** 30 - 1) * 0.5 if loud else 0.0)
    return [(left[i:i + BLOCK], right[i:i + BLOCK]) for i in range(0, n, BLOCK)]


class EventHeader(C.Structure):
    _fields_ = [
        ("size", C.c_uint32), ("time", C.c_uint32), ("space_id", C.c_uint16),
        ("type", C.c_uint16), ("flags", C.c_uint32),
    ]

class NoteEvent(C.Structure):
    _fields_ = [
        ("header", EventHeader), ("note_id", C.c_int32), ("port_index", C.c_int16),
        ("channel", C.c_int16), ("key", C.c_int16), ("velocity", C.c_double),
    ]

class MidiEvent(C.Structure):
    _fields_ = [("header", EventHeader), ("port_index", C.c_uint16), ("data", C.c_uint8 * 3)]

# clap/events.h
NOTE_ON, NOTE_OFF, MIDI = 0, 1, 10


def note_on(key, velocity):
    return NoteEvent(EventHeader(C.sizeof(NoteEvent), 0, 0, NOTE_ON, 0), -1, 0, 0, key, velocity)


def note_off(key):
    return NoteEvent(EventHeader(C.sizeof(NoteEvent), 0, 0, NOTE_OFF, 0), -1, 0, 0, key, 0.0)


def midi(*data):
    return MidiEvent(EventHeader(C.sizeof(MidiEvent), 0, 0, MIDI, 0), 0, (C.c_uint8 * 3)(*data))


class Transport(C.Structure):
    # clap/events.h, clap_event_transport_t. Positions in 2^-31 quarter notes (or seconds).
    _fields_ = [
        ("header", EventHeader), ("flags", C.c_uint32),
        ("song_pos_beats", C.c_int64), ("song_pos_seconds", C.c_int64),
        ("tempo", C.c_double), ("tempo_inc", C.c_double),
        ("loop_start_beats", C.c_int64), ("loop_end_beats", C.c_int64),
        ("loop_start_seconds", C.c_int64), ("loop_end_seconds", C.c_int64),
        ("bar_start", C.c_int64), ("bar_number", C.c_int32),
        ("tsig_num", C.c_uint16), ("tsig_denom", C.c_uint16),
    ]

TRANSPORT, HAS_TEMPO, HAS_BEATS, IS_PLAYING, IS_LOOPING = 9, 1 << 0, 1 << 1, 1 << 4, 1 << 6


class Param(C.Structure):
    _fields_ = [
        ("header", EventHeader), ("param_id", C.c_uint32), ("cookie", C.c_void_p),
        ("note_id", C.c_int32), ("port_index", C.c_int16), ("channel", C.c_int16),
        ("key", C.c_int16), ("value", C.c_double),
    ]

PARAM_VALUE = 5


def set_param(name, value):
    """Parameter `name` (its id) to `value` (as CLAP has it: an enum's or a switch's index, else 0-1).
    nih-plug's CLAP id is a hash of its own."""
    number = 0
    for byte in name.encode():
        number = (number * 31 + byte) & 0xFFFFFFFF
    number &= ~(1 << 31)
    return Param(EventHeader(C.sizeof(Param), 0, 0, PARAM_VALUE, 0), number, None, -1, -1, -1, -1,
                 value)


def song(tempo=120.0, start=0.0, loop=None, until=None):
    """A transport that plays at `tempo` from `start` quarter notes, round `loop` (its start and end),
    if any, and stops at frame `until`: what it is at a frame."""
    def at(frame):
        playing = until is None or frame < until
        beats = start + frame * tempo / 60.0 / RATE
        flags = HAS_TEMPO | HAS_BEATS | (IS_PLAYING if playing else 0)
        fixed = lambda x: round(x * 2 ** 31)
        transport = Transport(EventHeader(C.sizeof(Transport), 0, 0, TRANSPORT, 0), flags)
        if loop:
            transport.flags |= IS_LOOPING
            transport.loop_start_beats, transport.loop_end_beats = map(fixed, loop)
            if beats >= loop[1]:
                beats = loop[0] + (beats - loop[0]) % (loop[1] - loop[0])
        transport.song_pos_beats, transport.tempo = fixed(beats), tempo
        transport.tsig_num = transport.tsig_denom = 4
        return transport
    return at


def play_through(plugin, blocks, events=(), stop_at=None, song=None):
    """Process `blocks`, with `events` a list of (frame, event) in order (`note_on`, `note_off`,
    `midi`, `set_param`) and, with `stop_at`, a transport that stops at that frame (a block's first) or,
    with `song`, one with a song position (see there), and return the output, as float32 bytes."""
    p = plugin.contents
    assert C.cast(p.activate, Activate)(plugin, RATE, 1, BLOCK)
    assert C.cast(p.start_processing, Simple)(plugin)
    sink = OutEvents(None, Push(lambda l, e: True))
    out = bytearray()
    steady = 0
    for left, right in blocks:
        frames = len(left)
        ins = [(C.c_float * frames)(*left), (C.c_float * frames)(*right)]
        outs = [(C.c_float * frames)(), (C.c_float * frames)()]
        in_ptrs = (C.POINTER(C.c_float) * 2)(*[C.cast(b, C.POINTER(C.c_float)) for b in ins])
        out_ptrs = (C.POINTER(C.c_float) * 2)(*[C.cast(b, C.POINTER(C.c_float)) for b in outs])
        audio_in = AudioBuffer(in_ptrs, None, 2, 0, 0)
        audio_out = AudioBuffer(out_ptrs, None, 2, 0, 0)
        now = [(at - steady, e) for at, e in events if steady <= at < steady + frames]
        for time, event in now:
            event.header.time = time
        in_events = InEvents(None, Size(lambda l: len(now)),
                             Get(lambda l, i: C.addressof(now[i][1])))
        transport = None
        if stop_at is not None:
            flags = IS_PLAYING if steady < stop_at else 0
            transport = Transport(EventHeader(C.sizeof(Transport), 0, 0, TRANSPORT, 0), flags)
        if song is not None:
            transport = song(steady)
        process = Process(steady, frames, C.cast(C.pointer(transport), C.c_void_p) if transport else None, C.pointer(audio_in), C.pointer(audio_out), 1, 1,
                          C.pointer(in_events), C.pointer(sink))
        status = C.cast(p.process, ProcessFn)(plugin, C.byref(process))
        assert status != 0, "process failed"
        for b in outs:
            out.extend(bytes(b))
        steady += frames
    C.cast(p.stop_processing, Deactivate)(plugin)
    C.cast(p.deactivate, Deactivate)(plugin)
    return bytes(out)



def main():
    args = sys.argv[1:]
    plugin_path = args.pop(0)
    old_path = args[args.index("--compare") + 1] if "--compare" in args else None
    only = args[args.index("--only") + 1] if "--only" in args else ""
    fixtures = Path(__file__).parent / "fixtures"
    failures = 0
    blocks = test_signal() if old_path else None
    # Over each other, in the middle of blocks, and one let go of.
    events = [(700, note_on(60, 0.5)), (9000, note_on(72, 0.9)), (15001, note_off(72)),
              (30000, note_on(48, 0.3)), (45000, note_off(60)), (50000, note_off(48))]
    events = events if "--notes" in args else ()
    host = song() if "--play" in args else None
    for fixture in sorted(fixtures.glob("state-*.json")):
        if ".expected" in fixture.name:
            continue
        params_file = fixture.with_name(fixture.stem + ".expected-params.json")
        changed = json.loads(params_file.read_bytes()) if params_file.exists() else {}
        sounds = changed.pop("sounds", "the same")
        before = json.loads(fixture.read_bytes())
        if old_path and fixture.name.startswith(only):
            after, new_sound = load_and_save(plugin_path, fixture.read_bytes(), blocks, events, song=host)
            _, old_sound = load_and_save(old_path, fixture.read_bytes(), blocks, events, song=host)
        else:
            after, new_sound, old_sound = load_and_save(plugin_path, fixture.read_bytes()), None, None
        problems = []
        for key, value in before["params"].items():
            if key not in changed and after["params"].get(key) != value:
                problems.append(f"param {key}: {value} -> {after['params'].get(key)}")
        expected_file = fixture.with_name(fixture.stem + ".expected.json")
        if expected_file.exists():
            expected = json.loads(expected_file.read_bytes())
            state = json.loads(after["fields"]["state"])
            if state != expected:
                problems.append(f"state: {state}, expected {expected}")
        else:
            problems.append(f"no {expected_file.name}")
        # Parameters the migration sets, changes or removes (Plugin::filter_state).
        for key, value in changed.items():
            if after["params"].get(key) != value:
                problems.append(f"param {key}: {after['params'].get(key)}, expected {value}")
        note = ""
        if old_sound is not None:
            same = old_sound == new_sound
            peak = max(abs(x) for x in struct.unpack(f"<{len(new_sound) // 4}f", new_sound))
            if sounds == "the same":
                note = f"  (sound: bit-identical to the old build{', with notes' if events else ''}{', playing' if host else ''}, {len(new_sound) // 8} frames, " \
                       f"peak {peak:.3f})" if same else ""
                if not same:
                    a = struct.unpack(f"<{len(old_sound) // 4}f", old_sound)
                    b = struct.unpack(f"<{len(new_sound) // 4}f", new_sound)
                    worst = max(abs(x - y) for x, y in zip(a, b))
                    problems.append(f"sound differs from the old build (largest difference {worst:.3g})")
            else:
                note = f"  (sound: {'the same' if same else 'differs'}, as expected: {sounds})"
        status = "ok" if not problems else "FAIL"
        print(f"{status:4} {fixture.name}{note}")
        for problem in problems:
            print("     ", problem)
        failures += bool(problems)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
