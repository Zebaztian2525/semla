"""Vintage through the built plugin, as a host runs it: the seed is saved and loaded, and decides
every sample.

usage: python3 tests/vintage.py target/bundled/Semla.clap
"""
import json
import struct
import sys

from state_compat import load_and_save, note_on, test_signal

path = sys.argv[1]
blocks = test_signal(3)
# The same on both sides, so that what differs is Vintage's.
blocks = [(left, left) for left, _ in blocks]
failures = 0


def check(what, ok):
    global failures
    print("ok  " if ok else "FAIL", what)
    failures += not ok


def state(vintage, seed, **params):
    field = {"version": 7} if seed is None else {"version": 7, "seed": seed}
    values = {"cutoff": 600.0, "resonance": 0.9, "env_amount": 2.0, "vintage": vintage, **params}
    return json.dumps({
        "version": "0.6.0",
        "params": {name: {"f32": value} for name, value in values.items()},
        "fields": {"state": json.dumps(field)},
    }).encode()


def play(saved):
    """What the plugin saves after loading `saved`, and its output, as [(left, right)] per block."""
    after, sound = load_and_save(path, saved, blocks, [(700, note_on(60, 0.5))])
    samples = struct.unpack(f"<{len(sound) // 4}f", sound)
    out, at = [], 0
    for left, _ in blocks:
        n = len(left)
        out.append((samples[at:at + n], samples[at + n:at + 2 * n]))
        at += 2 * n
    return after, out


saved, first = play(state(1.0, 4711))
check("the seed is saved as it was loaded", json.loads(saved["fields"]["state"])["seed"] == 4711)
check("the same seed gives the same samples", play(state(1.0, 4711))[1] == first)
again = json.dumps(saved).encode()
check("a saved project opened again gives the same samples", play(again)[1] == first)
check("another seed gives others", play(state(1.0, 4712))[1] != first)
check("at 100 % left and right differ", any(left != right for left, right in first))
off = play(state(0.0, 4711))[1]
check("at 0 % left and right are the same", all(left == right for left, right in off))
check("at 0 % the seed changes nothing", play(state(0.0, 4712))[1] == off)
no_seed = play(state(1.0, None))
check("a state without a seed gets the fixed one", no_seed[1] == play(state(1.0, 1))[1])
# New instances: nothing loaded that has a seed (no `state` field), so each keeps its own.
fresh = json.dumps({"version": "0.6.0", "params": {}, "fields": {}}).encode()
seeds = {json.loads(load_and_save(path, fresh)["fields"]["state"])["seed"] for _ in range(5)}
check(f"new instances get seeds of their own ({len(seeds)} of 5 different)", len(seeds) == 5)
sys.exit(1 if failures else 0)
