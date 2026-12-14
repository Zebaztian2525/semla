"""State compatibility test: load every saved state in tests/fixtures into the built plugin through
CLAP (clap.state), save it again and check that the parameters survived and that the plugin's own
state field is what `state-NAME.expected.json` says (and, if there is one, that the parameters
in `state-NAME.expected-params.json` have those values: ones an older state didn't have).

usage: python3 tests/state_compat.py target/bundled/Semla.clap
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

class State(C.Structure):
    _fields_ = [
        ("save", C.CFUNCTYPE(C.c_bool, PP, C.POINTER(OStream))),
        ("load", C.CFUNCTYPE(C.c_bool, PP, C.POINTER(IStream))),
    ]



def load_and_save(plugin_path, state_json):
    """Load `state_json` into a fresh plugin instance through clap.state and return what it saves."""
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
    plugin.contents.destroy(plugin)
    entry.deinit()
    return json.loads(out[8:8 + length])



def main():
    plugin_path = sys.argv[1]
    fixtures = Path(__file__).parent / "fixtures"
    failures = 0
    for fixture in sorted(fixtures.glob("state-*.json")):
        if ".expected" in fixture.name:
            continue
        before = json.loads(fixture.read_bytes())
        after = load_and_save(plugin_path, fixture.read_bytes())
        problems = []
        for key, value in before["params"].items():
            if after["params"].get(key) != value:
                problems.append(f"param {key}: {value} -> {after['params'].get(key)}")
        expected_file = fixture.with_name(fixture.stem + ".expected.json")
        if expected_file.exists():
            expected = json.loads(expected_file.read_bytes())
            state = json.loads(after["fields"]["state"])
            if state != expected:
                problems.append(f"state: {state}, expected {expected}")
        else:
            problems.append(f"no {expected_file.name}")
        # Parameters an older state doesn't have, set by the migration (Plugin::filter_state).
        params_file = fixture.with_name(fixture.stem + ".expected-params.json")
        if params_file.exists():
            for key, value in json.loads(params_file.read_bytes()).items():
                if after["params"].get(key) != value:
                    problems.append(f"param {key}: {after['params'].get(key)}, expected {value}")
        status = "ok" if not problems else "FAIL"
        print(f"{status:4} {fixture.name}")
        for problem in problems:
            print("     ", problem)
        failures += bool(problems)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
