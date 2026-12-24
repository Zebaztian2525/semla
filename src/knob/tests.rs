use super::*;
use crate::preview::{NoHost, GESTURES, SET};
use crate::SemlaParams;
use egui::{Event, Modifiers, PointerButton};

const RECT: Rect = Rect::from_min_max(Pos2::new(20.0, 120.0), Pos2::new(80.0, 220.0));

/// What the host got.
struct Heard {
    gestures: Vec<&'static str>,
    values: Vec<f32>,
}

/// Drag a knob for `param` up by each of `moves` (pixels, with Shift held or not), a frame for each.
fn drag<P: Param>(param: &P, scale: f32, fine: bool, moves: &[(f32, bool)]) -> Heard {
    let ctx = egui::Context::default();
    let look = Look {
        fine,
        ..Look::default()
    };
    let mut time = 0.0;
    let mut frame = |modifiers: Modifiers, events: Vec<Event>| {
        time += 0.02;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(600.0))),
            events,
            modifiers,
            time: Some(time),
            ..Default::default()
        };
        let setter = ParamSetter::new(&NoHost);
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    knob(ui, RECT, scale, "Knob", param, &setter, look)
                });
        });
        ctx.read_response(id_of("Knob"))
            .expect("drawn")
            .rect
            .center()
    };
    let held = |shift| Modifiers {
        shift,
        ..Modifiers::NONE
    };
    let button = |pos, pressed, modifiers| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    };
    let mut pos = frame(Modifiers::NONE, vec![]);
    GESTURES.with(|g| g.borrow_mut().clear());
    SET.with(|set| set.borrow_mut().clear());
    let first = held(moves[0].1);
    frame(
        first,
        vec![Event::PointerMoved(pos), button(pos, true, first)],
    );
    for &(up, shift) in moves {
        pos.y -= up;
        frame(held(shift), vec![Event::PointerMoved(pos)]);
    }
    let last = held(moves[moves.len() - 1].1);
    frame(last, vec![button(pos, false, last)]);
    frame(Modifiers::NONE, vec![]);
    let gestures = GESTURES.with(|g| std::mem::take(&mut *g.borrow_mut()));
    let set = SET.with(|set| std::mem::take(&mut *set.borrow_mut()));
    Heard {
        gestures: gestures.into_iter().map(|(what, _)| what).collect(),
        values: set.into_iter().map(|(_, value)| value).collect(),
    }
}

fn assert_near(got: f32, want: f32, what: &str) {
    assert!((got - want).abs() < 2e-5, "{what}: {got}, not {want}");
}

/// The full range is 200 pixels, and 2000 with Fine, with Shift, and with both; at any size of the window.
#[test]
fn fine_and_shift_are_each_ten_times_finer_and_both_are_no_more() {
    let params = SemlaParams::default();
    let start = params.cutoff.unmodulated_normalized_value();
    for scale in [0.75, 1.0, 1.5] {
        for (fine, shift, pixels) in [
            (false, false, 200.0),
            (true, false, 2000.0),
            (false, true, 2000.0),
            (true, true, 2000.0),
        ] {
            for way in [1.0, -1.0] {
                let heard = drag(&params.cutoff, scale, fine, &[(way * 10.0, shift); 4]);
                let want = start + way * 40.0 / (pixels * scale);
                let what = format!("scale {scale}, Fine {fine}, Shift {shift}");
                assert_near(*heard.values.last().unwrap(), want, &what);
                // One gesture, whatever the way.
                assert_eq!(
                    heard.gestures,
                    ["begin", "set", "set", "set", "set", "end"],
                    "{what}"
                );
            }
        }
    }
}

/// Without either, each value is to the bit what it was before Fine.
#[test]
fn a_plain_drag_is_as_it_was() {
    let params = SemlaParams::default();
    let heard = drag(
        &params.cutoff,
        1.0,
        false,
        &[(10.0, false), (3.0, false), (-7.0, false)],
    );
    let mut position = params.cutoff.unmodulated_normalized_value();
    let want: Vec<f32> = [10.0_f32, 3.0, -7.0]
        .into_iter()
        .map(|up| {
            position = (position + up / 200.0).clamp(0.0, 1.0);
            let plain = params.cutoff.preview_plain(position);
            params.cutoff.preview_normalized(plain)
        })
        .collect();
    assert_eq!(heard.values, want);
}

/// Shift pressed or let go of on the way: from there on finer or not, without a jump.
#[test]
fn shift_can_change_in_the_middle_of_a_drag() {
    let params = SemlaParams::default();
    let start = params.cutoff.unmodulated_normalized_value();
    let moves = [(20.0, false), (20.0, true), (20.0, false)];
    let heard = drag(&params.cutoff, 1.0, false, &moves);
    for (got, want) in heard.values.iter().zip([0.1, 0.11, 0.21]) {
        assert_near(*got, start + want, "Shift on the way");
    }
    let heard = drag(&params.cutoff, 1.0, true, &moves);
    for (got, want) in heard.values.iter().zip([0.01, 0.02, 0.03]) {
        assert_near(*got, start + want, "Shift on the way, with Fine");
    }
}

/// The whole range can be reached with Fine, and no more.
#[test]
fn fine_reaches_the_whole_range() {
    let params = SemlaParams::default();
    for (up, end) in [(500.0, 1.0), (-500.0, 0.0)] {
        let heard = drag(&params.cutoff, 1.0, true, &[(up, false); 5]);
        assert_near(*heard.values.last().unwrap(), end, "the end");
    }
}

/// Shift is finer for a knob that goes in steps too: Length, 1 to 16.
#[test]
fn shift_works_on_a_stepped_knob() {
    let params = SemlaParams::default();
    let start = params.seq_length.unmodulated_plain_value();
    let length = |shift| {
        let heard = drag(&params.seq_length, 1.0, false, &[(-10.0, shift); 8]);
        params
            .seq_length
            .preview_plain(*heard.values.last().unwrap())
    };
    let (plain, fine) = (length(false), length(true));
    assert_eq!((start, plain), (16, 10));
    assert_eq!(fine, 15);
}
