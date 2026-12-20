"""Notes through the built plugin, as a host sends them (CLAP note events, and MIDI): that they
start the envelope on their very sample, that the block size makes no difference, that every way of
ending a note does, that Note Priority and Glide reach the keytrack, and that they do so with every
trigger, except in projects from before 0.10.1.

usage: python3 tests/note_input.py target/bundled/Semla.clap
"""
import json
import struct
import sys

from state_compat import load_and_save, midi, note_off, note_on, test_signal


def state(field='{"version":6}', **changes):
    """Clean at 1x (no filters around it, so a change is heard on its sample), low cutoff, the
    envelope four octaves up."""
    params = {
        "cutoff": {"f32": 300.0}, "resonance": {"f32": 0.5}, "mode": {"f32": 0.0},
        "bp": {"bool": False}, "model": {"string": "clean"}, "oversampling": {"string": "1x"},
        "drive": {"f32": 0.0}, "output": {"f32": 0.0}, "character": {"f32": 2.0},
        "mix": {"f32": 1.0}, "noise": {"f32": 0.0}, "noise_mode": {"string": "follow"},
        "env_attack": {"f32": -3.0}, "env_hold": {"f32": 0.0}, "env_decay": {"f32": -0.5},
        "env_sustain": {"f32": 0.5}, "env_release": {"f32": -2.0}, "env_amount": {"f32": 4.0},
        "env_velocity": {"f32": 0.0}, "keytrack": {"f32": 0.0},
        "env_trigger": {"string": "note"}, "env_threshold": {"f32": -24.0},
        "env_legato": {"bool": False},
    }
    params.update(changes)
    return json.dumps({"version": "0.5.0", "params": params,
                       "fields": {"state": field}}).encode()


def blocks_of(size, seconds=0.4):
    left, right = [], []
    for l, r in test_signal(seconds / 0.8):
        left += l
        right += r
    n = int(48000 * seconds)
    return [(left[i:min(i + size, n)], right[i:min(i + size, n)]) for i in range(0, n, size)]


def play(plugin, size, events, stop_at=None, **changes):
    blocks = blocks_of(size)
    _, out = load_and_save(plugin, state(**changes), blocks, events, stop_at)
    samples = struct.unpack(f"<{len(out) // 4}f", out)
    left, at = [], 0
    for block, _ in blocks:
        left += samples[at:at + len(block)]
        at += 2 * len(block)
    return left


def first_difference(a, b):
    return next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), None)


def main():
    plugin = sys.argv[1]
    failures = 0

    def check(what, ok):
        nonlocal failures
        print("ok  " if ok else "FAIL", what)
        failures += not ok

    silent = play(plugin, 512, [])
    for at in (0, 700, 1234, 5119):
        noted = play(plugin, 512, [(at, note_on(60, 0.8))])
        check(f"a note at sample {at} is heard from sample {first_difference(silent, noted)}",
              first_difference(silent, noted) == at)
    notes = lambda: [(700, note_on(60, 0.8)), (3001, note_on(67, 0.5)), (5003, note_off(67)),
                     (7777, note_off(60)), (9000, midi(0x90, 72, 100)), (12001, midi(0x90, 72, 0))]
    whole = play(plugin, 512, notes())
    for size in (1, 37, 64, 480):
        check(f"blocks of {size} give the same samples as blocks of 512",
              play(plugin, size, notes()) == whole)
    start = lambda: (700, note_on(60, 0.8))
    held = play(plugin, 512, [start()])
    ended = play(plugin, 512, [start(), (6000, note_off(60))])
    check("a note off is heard from its sample", first_difference(held, ended) == 6000)
    for what, event in (("velocity 0", note_on(60, 0.0)), ("MIDI velocity 0", midi(0x90, 60, 0)),
                        ("MIDI note off", midi(0x80, 60, 64)),
                        ("All Notes Off", midi(0xB0, 123, 0)), ("All Sound Off", midi(0xB0, 120, 0)),
                        ("note off for every key", note_off(-1))):
        check(f"{what} ends the note like a note off",
              play(plugin, 512, [start(), (6000, event)]) == ended)
    check("the transport stopping ends a note held",
          play(plugin, 512, [start()], stop_at=6144)
          == play(plugin, 512, [start(), (6144, note_off(60))]))
    check("a note played with the transport stopped is held",
          play(plugin, 512, [start()], stop_at=0) == held)
    still = dict(env_amount={"f32": 0.0})
    check("at Env Amount 0 notes change nothing",
          play(plugin, 512, notes(), **still) == play(plugin, 512, [], **still))
    check("at Env Amount 0 it sounds as with no note at 4 octaves",
          play(plugin, 512, [], **still) == silent)

    # Keytrack alone: D held, A added above it and let go of again.
    def tracked(events, priority="last", glide=0.0, mode="always"):
        return play(plugin, 512, events, env_amount={"f32": 0.0}, keytrack={"f32": 1.0},
                    note_priority={"string": priority}, glide={"f32": glide},
                    glide_mode={"string": mode})

    d = (700, note_on(62, 0.8))
    both = [d, (5000, note_on(69, 0.8)), (9000, note_off(69))]
    only_d = tracked([d])
    check("Low stays on the D", tracked(both, "low") == only_d)
    for priority in ("last", "high"):
        check(f"{priority.capitalize()} goes to the A at its sample",
              first_difference(tracked(both, priority), only_d) == 5000)
    low_first = [(700, note_on(69, 0.8)), (5000, note_on(62, 0.8))]
    check("High stays on the A when a D comes under it",
          tracked(low_first, "high") == tracked(low_first[:1]))
    at_once, gliding = tracked(both), tracked(both, glide=0.05)
    check("Glide changes nothing before the second note, and the sound from it",
          first_difference(at_once, gliding) == 5000)
    check("Glide gives the same samples in blocks of 37",
          play(plugin, 37, both, env_amount={"f32": 0.0}, keytrack={"f32": 1.0},
               glide={"f32": 0.05}) == gliding)
    check("Glide Mode Legato glides as Always between overlapping notes",
          tracked(both, glide=0.05, mode="legato") == gliding)
    apart = [d, (4000, note_off(62)), (5000, note_on(69, 0.8)), (9000, note_off(69))]
    check("and goes at once, as Glide 0, after a pause",
          tracked(apart, glide=0.05, mode="legato") == tracked(apart) != tracked(apart, glide=0.05))

    # The trigger only says what starts the envelope: in a new project Keytrack follows the notes with
    # all three (in an old one, as `state` makes, only with Note).
    new = '{"version":12,"keytrack_note_only":false}'
    for field, what in ((new, "a new project"), (None, "an old project")):
        def keytracked(events, trigger, keytrack=1.0, amount=0.0):
            more = {"field": field} if field else {}
            return play(plugin, 512, events, env_amount={"f32": amount}, keytrack={"f32": keytrack},
                        env_trigger={"string": trigger}, glide={"f32": 0.05},
                        note_priority={"string": "high"}, glide_mode={"string": "legato"}, **more)

        by_notes = keytracked(both, "note")
        still = keytracked([], "note")
        for trigger in ("audio", "seq"):
            follows = by_notes if field else still
            check(f"{what}: with the trigger {trigger} Keytrack "
                  f"{'follows the notes as with Note' if field else 'stands still'}",
                  keytracked(both, trigger) == follows and by_notes != still)
            check(f"{what}: without notes Keytrack does nothing with the trigger {trigger}",
                  keytracked([], trigger, amount=3.0) == keytracked([], trigger, 0.0, 3.0))
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
