"""Text to value, as a host asks for it: sends the built plugin text through CLAP's
clap_plugin_params.text_to_value, for every parameter it has. Texts that are no value (å, ä, ö, emoji,
nothing, spaces, very long ones, mixtures, bytes that aren't UTF-8) must be refused, with the host's value left
alone and the plugin's saved state as it was; and what the plugin shows for a value must be read again.

Each parameter's texts are sent by a process of its own, so that a crash is a failure of that parameter
and not of the whole test.

usage: python3 tests/value_text.py target/bundled/Semla.clap
"""
import ctypes as C
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

from state_compat import Entry, Factory, GetExt, Host, OStream, PLUGIN_ID, PP, Req, State, Version, Write

NONSENSE = [text.encode() for text in (
    "", " ", "        ", "\t\n", "å", "ä", "ö", "Å", "å4", "aå", "aå4", "Cö3", "c♯4", "é", "🎛", "🎛️4", "a🎛",
    "👩‍🎤", "250 å", "å250", "12🎛", "50 % ö", "-å", "#", "a#", "a#å", "-", ".", ",", "%", "Hz", "nan", "-inf",
    "nan %", "1,abc", "1.2.3", "12abc", "1e3", "250 kkk", "C2147483647", "½", "å" * 100_000, "a" * 100_000,
    "9" * 100_000, " " * 100_000, "🎛" * 100_000, "C4 å 🎛 1,2 kHz " * 10_000,
)] + [b"\xe5", b"25\xff", b"\xf0\x9f"]
# (Values, with what is shown for them.)
VALUES = {
    "Cutoff": {"250": "250.0 Hz", "1,2 kHz": "1.2 kHz", "1.2k": "1.2 kHz", "A4": "440.0 Hz", "99 kHz": "20.0 kHz"},
    "Cutoff Fine": {"25": "+25 cent", "+25 cent": "+25 cent", "-10 c": "-10 cent", "0": "0 cent", "2,5": "+2.5 cent"},
    "Asymmetry": {"50": "50 %", "50 %": "50 %", "0": "0 %", "400": "100 %"},
    "Low Cut": {"100 Hz": "100.0 Hz"}, "Tone": {"5,5k": "5.5 kHz"}, "Mode": {"notch": "Notch"},
    "Output": {"-3 dB": "-3.0 dB", "-2,5": "-2.5 dB"}, "Mix": {"50 %": "50 %", "50": "50 %"},
    "Resonance": {"0,7": "0.70"}, "Attack": {"1,2 s": "1.20 s"}, "Seq Length": {"12": "12"},
    "BP": {"On": "On", "off": "Off"}, "Tone Model": {"Ladder": "Ladder"},
}


class Info(C.Structure):
    _fields_ = [("id", C.c_uint32), ("flags", C.c_uint32), ("cookie", C.c_void_p),
                ("name", C.c_char * 256), ("module", C.c_char * 1024),
                ("min", C.c_double), ("max", C.c_double), ("default", C.c_double)]


class Params(C.Structure):
    _fields_ = [
        ("count", C.CFUNCTYPE(C.c_uint32, PP)),
        ("get_info", C.CFUNCTYPE(C.c_bool, PP, C.c_uint32, C.POINTER(Info))),
        ("get_value", C.CFUNCTYPE(C.c_bool, PP, C.c_uint32, C.POINTER(C.c_double))),
        ("value_to_text", C.CFUNCTYPE(C.c_bool, PP, C.c_uint32, C.c_double, C.c_char_p, C.c_uint32)),
        ("text_to_value", C.CFUNCTYPE(C.c_bool, PP, C.c_uint32, C.c_char_p, C.POINTER(C.c_double))),
        ("flush", C.c_void_p),
    ]


class Session:
    def __init__(self, path):
        self.library = C.CDLL(path)
        entry = Entry.in_dll(self.library, "clap_entry")
        assert entry.init(path.encode())
        factory = C.cast(entry.get_factory(b"clap.plugin-factory"), C.POINTER(Factory))
        self.calls = GetExt(lambda h, name: None), Req(lambda h: None)
        extension, none = self.calls
        self.host = Host(Version(1, 2, 2), None, b"text test", b"", b"", b"1", extension, none, none, none)
        self.plugin = factory.contents.create(factory, C.byref(self.host), PLUGIN_ID)
        assert self.plugin and self.plugin.contents.init(self.plugin)
        get = lambda name, kind: C.cast(
            self.plugin.contents.get_extension(self.plugin, name), C.POINTER(kind)).contents
        self.params, self.state = get(b"clap.params", Params), get(b"clap.state", State)

    def infos(self):
        for i in range(self.params.count(self.plugin)):
            info = Info()
            assert self.params.get_info(self.plugin, i, C.byref(info))
            yield info

    def read(self, param, text):
        """(Whether it is a value, the value: 12345 is the host's own, left alone.)"""
        value = C.c_double(12345)
        ok = self.params.text_to_value(self.plugin, param, text, C.byref(value))
        return ok, value.value

    def shown(self, param, value):
        buffer = C.create_string_buffer(256)
        assert self.params.value_to_text(self.plugin, param, value, buffer, 256)
        return buffer.value.decode()

    def save(self):
        out = bytearray()
        write = Write(lambda s, b, n: (out.extend(C.string_at(b, n)), n)[1])
        assert self.state.save(self.plugin, C.byref(OStream(None, write)))
        return bytes(out)


def check_one(path, index):
    """One parameter; prints what is wrong."""
    session = Session(path)
    info = list(session.infos())[index]
    name, wrong, before = info.name.decode(), [], session.save()
    for text in NONSENSE:
        print(f"at {text[:16]!r} ({len(text)} bytes)", flush=True)
        got = session.read(info.id, text)
        if got != (False, 12345):
            wrong.append(f"{text[:16]!r} is read as {got[1]}")
    for i in range(21):
        shown = session.shown(info.id, info.min + (info.max - info.min) * i / 20)
        ok, value = session.read(info.id, shown.encode())
        if not ok or session.shown(info.id, value) not in (shown, shown.replace("0.0 ms", "0 ms")):
            wrong.append(f"{shown!r}, as it is shown, is read as {value}")
    for text, want in VALUES.get(name, {}).items():
        ok, value = session.read(info.id, text.encode())
        if not ok or session.shown(info.id, value) != want:
            wrong.append(f"{text!r} isn't {want}, but {ok} {value}")
    if session.save() != before:
        wrong.append("the plugin's state changed")
    print("; ".join(wrong) or "fine", flush=True)
    os._exit(1 if wrong else 0)


def main():
    path = os.path.abspath(sys.argv[1])
    if len(sys.argv) > 2:
        check_one(path, int(sys.argv[2]))
    names = [info.name.decode() for info in Session(path).infos()]
    assert set(VALUES) <= set(names), set(VALUES) - set(names)
    run = lambda index: subprocess.run([sys.executable, __file__, path, str(index)], timeout=60,
                                       capture_output=True, text=True, errors="replace")
    failures = 0
    with ThreadPoolExecutor(4) as pool:
        for name, done in zip(names, pool.map(run, range(len(names)))):
            last = (done.stdout.strip().splitlines() or ["nothing"])[-1]
            crash = f"CRASH (exit {done.returncode}) " if done.returncode not in (0, 1) else ""
            print(f"ok   {name}" if done.returncode == 0 else f"FAIL {name}  {crash}{last[:300]}")
            failures += done.returncode != 0
    print(f"{len(names)} parameters, {len(NONSENSE)} texts that are no value each, {failures} failed")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
