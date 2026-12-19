"""The sequencer through the built plugin, with a host that plays: that every step starts on its very
sample by the song position, whatever the tempo, the blocks and the place the song starts from; that
it goes round the host's loop and stops with the host; and that a pattern is saved and loaded.

The steps are compared with notes: gates in time with the song must sound, bit for bit, as notes sent
to the plugin on the samples worked out here.

usage: python3 tests/sequencer.py target/bundled/Semla.clap
"""
import json
import random
import struct
import sys
from fractions import Fraction

from note_input import blocks_of, first_difference, state
from state_compat import load_and_save, note_off, note_on, set_param, song

FRAMES = 86400
PER_BEAT = {"4": 1, "8": 2, "8t": 3, "16": 4, "16t": 6, "32": 8}


def project(gates=(), cutoff=(), mode=(), **changes):
    """`note_input`'s project, with the sequencer on."""
    params = json.loads(state())["params"]
    params.update({
        "vintage": {"f32": 0.0}, "seq_on": {"bool": True}, "seq_rate": {"string": "16"},
        "seq_length": {"i32": 16}, "seq_swing": {"f32": 0.5}, "seq_gate_length": {"f32": 0.5},
        "seq_cutoff_depth": {"f32": 1.0}, "seq_mode_depth": {"f32": 1.0},
        "seq_smooth": {"f32": 0.0}, "env_trigger": {"string": "seq"},
        # (A step's attack and release inside its gate, even for short steps.)
        "env_attack": {"f32": -3.25},
    })
    params.update(changes)
    pattern = {"gate": [i in gates for i in range(16)],
               "cutoff": [dict(cutoff).get(i, 0.0) for i in range(16)],
               "mode": [dict(mode).get(i) for i in range(16)]}
    field = json.dumps({"version": 8, "seed": 1, "pattern": pattern})
    return json.dumps({"version": "0.7.0", "params": params, "fields": {"state": field}}).encode()


def left(blocks, out):
    samples, result, at = struct.unpack(f"<{len(out) // 4}f", out), [], 0
    for block, _ in blocks:
        result += samples[at:at + len(block)]
        at += 2 * len(block)
    return result


def blocks_like(sizes):
    """The test signal in blocks of these sizes (the last ones go on)."""
    whole, = blocks_of(FRAMES, FRAMES / 48000)
    blocks, at = [], 0
    while at < FRAMES:
        size = min(next(sizes), FRAMES - at)
        blocks.append((whole[0][at:at + size], whole[1][at:at + size]))
        at += size
    return blocks


def main():
    plugin = sys.argv[1]
    failures = 0

    def check(what, ok):
        nonlocal failures
        print("ok  " if ok else "FAIL", what)
        failures += not ok

    def play(saved, transport, blocks, events=()):
        return left(blocks, load_and_save(plugin, saved, blocks, events, song=transport)[1])

    def fixed(size):
        return iter(lambda: size, None)

    def wild():
        rng = random.Random(5)
        return iter(lambda: rng.randint(1, 512), None)

    def as_notes(gates, rate, tempo, start, swing=Fraction(1, 2), gate=Fraction(1, 2)):
        """The note events that should sound the same: on the sample nearest each step's place."""
        per_beat = PER_BEAT[rate]
        per_frame = Fraction(tempo) / 60 / 48000
        begins = lambda k: (k + (2 * swing - 1 if k % 2 else 0)) / per_beat
        frame = lambda beats: -((-(beats - start) / per_frame + Fraction(1, 2)).__floor__())
        events = []
        for k in range((start * per_beat).__floor__() - 1, ((start + FRAMES * per_frame) * per_beat).__ceil__()):
            if k % 16 not in gates:
                continue
            on, off = begins(k), begins(k) + gate * (begins(k + 1) - begins(k))
            if 0 <= frame(on) < FRAMES:
                events.append((frame(on), note_on(60, 1.0)))
                events.append((frame(off), note_off(60)))
        return [e for e in events if e[0] < FRAMES]

    some = {0, 1, 3, 4, 6, 7, 9, 10, 12, 13, 15}
    notes = project(seq_on={"bool": False}, env_trigger={"string": "note"})
    for tempo in (90, 120, 174):
        for rate in ("16", "8t"):
            saved = project(some, seq_rate={"string": rate})
            # From the song's start, and 33 bars and a half step into it.
            for start in (Fraction(0), 132 + Fraction(1, 2 * PER_BEAT[rate])):
                events = as_notes(some, rate, tempo, start)
                want = play(notes, None, blocks_like(fixed(512)), events)
                same = all(play(saved, song(float(tempo), float(start)), blocks_like(sizes)) == want
                           for sizes in (fixed(1), fixed(37), fixed(480), fixed(512), wild()))
                check(f"{tempo} BPM, 1/{rate}, from {float(start):.3f}: {len(events) // 2} gates "
                      "sound as notes on their samples, in blocks of 1, 37, 480, 512 and 1-512",
                      same and len(events) > 10)
    for swing in (0.5625, 0.75):
        saved = project(some, seq_swing={"f32": swing})
        want = play(notes, None, blocks_like(fixed(512)),
                    as_notes(some, "16", 120, Fraction(0), Fraction(swing)))
        check(f"Swing {100 * swing} % moves every second step back by {2 * swing - 1} steps",
              play(saved, song(), blocks_like(wild())) == want)

    # Automation splits a block: nih-plug counts the position on in its parts.
    saved = project(some)
    plain = play(saved, song(174.0), blocks_like(fixed(512)))
    split = [(at, set_param("env_threshold", at % 2 * 0.5)) for at in range(100, FRAMES, 777)]
    check("blocks split by automation change nothing",
          play(saved, song(174.0), blocks_like(fixed(512)), split) == plain)

    # A loop from step 4 to step 7 (4500 samples a step is 160 BPM): steps 4, 5, 6 over and over.
    looped = play(project({4}), song(160.0, 1.0, loop=(1.0, 1.75)), blocks_like(wild()))
    events = [e for at in range(0, FRAMES, 13500) for e in
              ((at, note_on(60, 1.0)), (at + 2250, note_off(60)))]
    check("the host's loop is followed within its blocks",
          looped == play(notes, None, blocks_like(fixed(512)), events))

    # The rows: heard from the step's very sample, and from the middle of one at once.
    quiet = play(project(), song(), blocks_like(fixed(512)))
    for what, rows in (("Cutoff", {"cutoff": {2: 2.0}}), ("Mode", {"mode": {2: 1.0}})):
        at = first_difference(quiet, play(project(**rows), song(), blocks_like(fixed(512))))
        check(f"the {what} row's step 3 is heard from sample {at}", at == 12000)
        at = first_difference(play(project(), song(start=0.6), blocks_like(fixed(512))),
                              play(project(**rows), song(start=0.6), blocks_like(fixed(512))))
        check(f"from the middle of it, from sample {at}", at == 0)

    # The host stops, or doesn't play.
    full = dict(gates=some, cutoff={i: 2.0 for i in range(16)}, mode={i: 0.5 for i in range(16)})
    still = project(seq_on={"bool": False})
    silent = play(still, None, blocks_like(fixed(512)))
    check("a host that doesn't play hears nothing of it",
          play(project(**full), song(until=0), blocks_like(fixed(512))) == silent)
    check("and one that says nothing of its transport",
          play(project(**full), None, blocks_like(fixed(512))) == silent)
    stopped = play(project(**full), song(until=5120), blocks_like(fixed(512)))
    late = max(abs(a - b) for a, b in zip(stopped[14000:], silent[14000:]))
    check(f"after a stop the sound goes back to the filter's own (at most {late:.1g} off)",
          late < 1e-5 and max(map(abs, silent[14000:])) > 0.01)

    # Saved and loaded.
    pattern = dict(gates={1, 5, 15}, cutoff={0: -4.0, 3: 0.25, 15: 1.5}, mode={0: 0.0, 7: 0.5, 15: 1.0})
    saved = project(**pattern, seq_length={"i32": 11}, seq_rate={"string": "8t"})
    once = load_and_save(plugin, saved)
    twice = load_and_save(plugin, json.dumps(once).encode())
    # (Saved in the format of the build, whichever version it is.)
    given, back = (json.loads(s["fields"]["state"]) for s in (json.loads(saved), once))
    check("a pattern comes back as it was saved",
          (back["pattern"], back["seed"]) == (given["pattern"], given["seed"]))
    check("and again", twice == once and once["params"]["seq_length"] == {"i32": 11})
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
