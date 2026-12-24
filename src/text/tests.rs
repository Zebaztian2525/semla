use crate::SemlaParams;
use nih_plug::prelude::{Param, ParamPtr, Params};

/// Texts that are no value for any parameter.
fn nonsense() -> Vec<String> {
    let mut texts: Vec<String> = [
        "",
        " ",
        "      ",
        "\t\n",
        "å",
        "ä",
        "ö",
        "Å",
        "å4",
        "aå",
        "aå4",
        "Cö3",
        "c♯4",
        "é",
        "🎛",
        "🎛️4",
        "a🎛",
        "👩‍🎤",
        "250 å",
        "å250",
        "12🎛",
        "50 % ö",
        "-å",
        "#",
        "a#",
        "a#å",
        "-",
        "+",
        ".",
        ",",
        "%",
        "Hz",
        "dB",
        "nan",
        "NaN",
        "-nan",
        "inf",
        "-inf",
        "infinity",
        "nan %",
        "inf dB",
        "1,abc",
        "1.2.3",
        "12abc",
        "1e3",
        "0x10",
        "--3",
        "1 000",
        "250 kkk",
        "50 %%",
        "C2147483647",
        "C-2147483648",
        "C 178956970",
        "\0",
        "\u{feff}",
        "\u{202e}12",
        "١٢",
        "½",
    ]
    .map(str::to_owned)
    .into();
    for part in ["å", "a", "9", " ", "🎛", "1,", "C4"] {
        texts.push(part.repeat(10_000));
    }
    texts
}

/// (Boxed: the pointers are to the parameters where they are now.)
fn all() -> (Box<SemlaParams>, Vec<(String, ParamPtr)>) {
    let params = Box::new(SemlaParams::default());
    let map = params.param_map();
    let map = map.into_iter().map(|(id, param, _)| (id, param)).collect();
    (params, map)
}

/// Every parameter there is, also one added later without a conversion from here.
#[test]
fn nonsense_is_no_value_for_any_parameter() {
    let (_params, all) = all();
    assert_eq!(all.len(), 42);
    for (id, param) in all {
        for text in nonsense() {
            // SAFETY: the parameters live to the end of the test.
            let read = unsafe { param.string_to_normalized_value(&text) };
            let start: String = text.chars().take(20).collect();
            assert_eq!(read, None, "{id}: {start:?}");
        }
    }
}

/// What a parameter shows, a host may send back.
#[test]
fn every_parameter_reads_what_it_shows() {
    let (_params, all) = all();
    for (id, param) in all {
        for i in 0..=50 {
            // SAFETY: as above.
            unsafe {
                let shown = param.normalized_value_to_string(i as f32 / 50.0, true);
                let read = param.string_to_normalized_value(&shown);
                let read = read.unwrap_or_else(|| panic!("{id}: {shown:?} isn't read"));
                // (Less than 0.05 ms is shown as 0.0 ms, and read as 0.)
                let again = param.normalized_value_to_string(read, true);
                assert_eq!(
                    again,
                    if shown == "0.0 ms" { "0 ms" } else { &shown },
                    "{id}"
                );
            }
        }
    }
}

#[test]
fn a_switch_reads_on_and_off() {
    let bp = SemlaParams::default().bp;
    for (text, on) in [
        ("On", 1.0),
        ("on ", 1.0),
        ("true", 1.0),
        ("Off", 0.0),
        ("0", 0.0),
    ] {
        assert_eq!(bp.string_to_normalized_value(text), Some(on), "{text}");
    }
}

/// Cutoff Fine: cents, with any of their names or none, and no other unit; and what it shows.
#[test]
fn cutoff_fine_reads_cents() {
    let fine = SemlaParams::default().cutoff_fine;
    for (text, cents, shown) in [
        ("25", 25.0, "+25 cent"),
        ("+25 cent", 25.0, "+25 cent"),
        ("-10 c", -10.0, "-10 cent"),
        ("−10 c", -10.0, "-10 cent"),
        ("0", 0.0, "0 cent"),
        ("-0", 0.0, "0 cent"),
        ("-0.04", 0.0, "0 cent"),
        ("7,5 Cents", 7.5, "+7.5 cent"),
        ("-0.5ct", -0.5, "-0.5 cent"),
        ("12.34", 12.3, "+12.3 cent"),
        ("+100 cent", 100.0, "+100 cent"),
        ("400", 100.0, "+100 cent"),
        ("-1200 cent", -100.0, "-100 cent"),
    ] {
        let read = fine.string_to_normalized_value(text).expect(text);
        assert!((fine.preview_plain(read) - cents).abs() < 1e-4, "{text}");
        assert_eq!(fine.normalized_value_to_string(read, true), shown, "{text}");
    }
    for text in [
        "25 Hz", "25 dB", "25 %", "1 oct", "cent", "c", "C4", "25 cc", "+-5",
    ] {
        assert_eq!(fine.string_to_normalized_value(text), None, "{text}");
    }
    // And its unit is no one else's.
    let (_params, all) = all();
    for (id, param) in all {
        // SAFETY: as above.
        let read = unsafe { param.string_to_normalized_value("25 cent") };
        assert_eq!(read.is_some(), id == "cutoff_fine", "{id}");
    }
}
