//! A channel as a QR code: does it say what somebody with another radio needs? Whether a phone can read the code itself is tested in `qr.rs`.

use super::*;

fn says(b: &mut Bench) -> String {
    b.open(Part::Share);
    b.check(&SILENCE);
    let s = b.ui.rooms.share().says().to_string();
    // The radio goes on hearing its channel, and red or green lead back to the list.
    assert_eq!(b.ui.probe(&mut b.chip), None);
    b.keys("5ud#*b");
    b.check(&SILENCE);
    assert_eq!(b.ui.part, Part::Share);
    b.keys("x");
    assert_eq!((b.ui.part, Ui::other(b.ui.row, !0).unwrap().1), (Part::List, Part::Share));
    b.keys("mm");
    assert_eq!(b.ui.part, Part::List);
    b.hold(Key::Exit);
    s
}

#[test]
fn what_somebody_else_needs() {
    in_every_language(|lang| {
        let mut b = bench(Kept { owner: EVERYTHING, ..USED });
        b.ui.settle(&mut b.chip);
        b.ui.speak(lang);
        let mut at = |group, n, code: u8| {
            if group == Group::Family {
                b.ui.kept.codes[n as usize - 1] = code;
            }
            b.ui.tune(Place { group, n }, &mut b.chip);
            b.ui.look_again(&mut b.chip);
            says(&mut b)
        };
        assert_eq!(at(Group::Family, 5, 0), "FRS/GMRS channel 5\n462.6625 MHz FM");
        assert_eq!(at(Group::Family, 17, 12), "FRS/GMRS channel 17, code 12\n462.600 MHz FM\nTone 100.0 Hz");
        assert_eq!(at(Group::Family, 1, 121), "FRS/GMRS channel 1, code 121\n462.5625 MHz FM\nDCS 754");
        assert_eq!(at(Group::Family, 23, 0), "GMRS channel 15R\n462.550 MHz FM\nOffset +5 MHz");
        // The radio's own words stay out: whoever reads it may speak another language.
        assert_eq!(at(Group::Ham, 1, 0), "146.520 MHz FM");
        assert_eq!(at(Group::Mine, 1, 0), "Long Lake\n448.375 MHz FM\nOffset -5 MHz\nTone 77.0 Hz");
        assert_eq!(at(Group::Aircraft, 1, 0), "121.500 MHz AM");
        assert_eq!(at(Group::Mine, 1_000, 0), "@@@@ mmmmmmm\n224.100 MHz FM\nOffset -1.6 MHz\nTone 250.3 Hz");
    });
}
