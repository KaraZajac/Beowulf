//! Digital voices on the computer: two calls as the radio chip's modem hears them (`emu/p25_signal.py` makes them, by the book), in real time, and with everything that can go wrong on the way.

use super::guess::{Piece, SIGNS};
use super::voice::FADE;
use super::*;

pub const CLEAR: &[u8] = include_bytes!("../../../emu/p25-clear.modem");
const SECRET: &[u8] = include_bytes!("../../../emu/p25-secret.modem");
/// The other kind of signal, on another network and for another group.
pub const SIMULCAST: &[u8] = include_bytes!("../../../emu/p25-simulcast.modem");
/// Weak: six signs in a hundred are wrong.
pub const WEAK: &[u8] = include_bytes!("../../../emu/p25-weak.modem");
/// Encrypted, too, on the same network as the clear one. But only the algorithm and the key say so.
const ZERO: &[u8] = include_bytes!("../../../emu/p25-zero.modem");

/// The signs that call group 1234 for station 567890.
const FIELD: [u32; 4] = [0x0000_0000, 0xA72B_B478, 0x06C5_B136, 0x4969_B000];

struct Nothing;
impl Memory for Nothing {
    fn read(&mut self, _: u32, _: &mut [u8]) {}
    fn write(&mut self, _: u32, _: &[u8]) {}
    fn erase(&mut self, _: u32) {}
}

fn dice(seed: &mut u32, n: u32) -> u32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) % n
}

/// The bytes of a call, and when each one was ready, in microseconds.
pub fn bytes(file: &[u8]) -> Vec<(u8, u32)> {
    bytes_from(file, 0)
}

/// The same if the modem begins with this bit.
pub fn bytes_from(file: &[u8], first: usize) -> Vec<(u8, u32)> {
    let word = |i: usize| u32::from_le_bytes(file[i..i + 4].try_into().unwrap()) as usize;
    let bits = &file[12 + word(0).div_ceil(8)..];
    let (mut looks, mut out, mut b) = (word(8), vec![], 0u8);
    for (i, &x) in bits.iter().enumerate() {
        looks += if i > 0 { (x & 127) as usize } else { 0 };
        b = b << 1 | x >> 7;
        if i >= first && (i - first) % 8 == 7 {
            out.push((b, 1_000 + (looks as u64 * 256 / 13) as u32));
        }
    }
    out
}

struct Heard {
    d: Digital,
    /// What came out of the speaker.
    sound: Vec<i32>,
    groups: Vec<u16>,
}

thread_local!(static NOW: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
thread_local!(static LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// All of it in real time, with the speaker reading its ring meanwhile. `None` is a byte that's missing.
fn hear(call: impl IntoIterator<Item = Option<(u8, u32)>>) -> Heard {
    let mut h = Heard { d: Digital::NEW, sound: vec![], groups: vec![] };
    for x in call {
        let Some((b, at)) = x else {
            h.d.put(0, LOST);
            continue;
        };
        while h.sound.len() < at as usize / 125 {
            h.sound.push(h.d.sound[h.sound.len() % SOUND] as i32 - MIDDLE as i32);
            // Even if nothing comes, the slow interrupt is there every two milliseconds.
            if h.sound.len() % 16 == 0 {
                NOW.set(h.sound.len() % SOUND);
                h.d.work(|| NOW.get());
            }
        }
        NOW.set(h.sound.len() % SOUND);
        let calls = h.d.calls;
        h.d.put(b, at & 0xFF_FFFF);
        h.d.work(|| NOW.get());
        if h.d.calls != calls {
            h.groups.push(group(&mut Nothing, &h.d.frames.field).0);
        }
    }
    h
}

fn loud(h: &Heard) -> usize {
    h.sound.iter().filter(|v| v.abs() > 25).count()
}

#[test]
fn a_call() {
    let h = hear(bytes(CLEAR).into_iter().map(Some));
    assert_eq!((h.d.pieces, h.d.frames.net), (108, 0x293));
    assert!(loud(&h) > 10_000, "{} loud samples", loud(&h));
    assert!(h.groups.iter().filter(|&&g| g == 1_234).count() >= 3 && h.groups.iter().all(|&g| g == 0 || g == 1_234), "{:?}", h.groups);
    // It's over, and nobody knows what the next one is.
    assert_eq!((h.d.open, h.d.frames.kind, h.d.frames.heads), (Open::Begins, 3, 14));
    // The speaker goes on reading, and then there's nothing left to hear.
    let mut d = h.d;
    for i in h.sound.len()..h.sound.len() + 2 * SOUND {
        NOW.set(i % SOUND);
        d.work(|| NOW.get());
    }
    assert!(d.sound.iter().all(|&v| v == MIDDLE), "it repeats itself");
}

#[test]
fn simulcast() {
    let h = hear(bytes(SIMULCAST).into_iter().map(Some));
    assert_eq!((h.d.pieces, h.d.frames.net), (108, 0x1A7));
    assert_eq!(h.groups, [4321; 7]);
    assert!(loud(&h) > 91 * FRAME * 2 / 3, "{} samples", loud(&h));
}

#[test]
fn upside_down() {
    // The same in every other respect: which way up it comes depends on the station and on the receiver.
    let h = hear(bytes(CLEAR).into_iter().map(|(b, at)| Some((!b, at))));
    let up = hear(bytes(CLEAR).into_iter().map(Some));
    assert_eq!((h.d.pieces, h.groups == up.groups, h.sound == up.sound), (108, true, true));
}

#[test]
fn encrypted() {
    let h = hear(bytes(SECRET).into_iter().map(Some));
    assert_eq!((h.d.pieces, h.d.frames.net, loud(&h)), (54, 0x2AB, 0));
    let mut open = vec![];
    let (mut d, all) = (Digital::NEW, bytes(SECRET));
    for (b, at) in all {
        d.put(b, at);
        d.work(|| 0);
        if open.last() != Some(&d.open) {
            open.push(d.open);
        }
    }
    assert_eq!(open, [Open::Begins, Open::Secret, Open::Begins]);
}

#[test]
fn holes_and_a_shaky_clock() {
    // The modem begins anew every 1.4 seconds and misses some 20 ms then. And the processor sees a byte up to 24 us late.
    let mut seed = 3;
    let mut hole = 0;
    let h = hear(bytes(CLEAR).into_iter().enumerate().filter_map(|(i, (b, at))| {
        if i % 1_100 == 1_099 {
            hole = 30;
            return Some(None);
        }
        hole -= (hole > 0) as i32;
        (hole == 0).then(|| Some((b, at + dice(&mut seed, 24))))
    }));
    assert!(h.d.pieces >= 100 && loud(&h) > 9_000, "{} pieces, {} loud samples", h.d.pieces, loud(&h));
}

#[test]
fn an_encrypted_voice_stays_closed_whatever_is_missing() {
    // The modem begins anew now and then, and what comes meanwhile is lost: holes of every length, anywhere. On a real radio one of them opened the speaker for a third of a second, because a signal that stands
    // still looks like a frame that says that nothing is encrypted.
    let all = bytes(SECRET);
    let mut opened = vec![];
    for long in (4..100).step_by(6) {
        for from in (20..all.len() - long).step_by(37) {
            for down in [false, true] {
                let mut d = Digital::NEW;
                for (i, &(b, at)) in all.iter().enumerate() {
                    if i == from {
                        d.put(0, LOST);
                    }
                    if (from..from + long).contains(&i) {
                        continue;
                    }
                    d.put(if down { !b } else { b }, at);
                    d.work(|| 0);
                    if d.open == Open::Clear {
                        opened.push((long, from, down));
                        break;
                    }
                }
            }
        }
    }
    assert!(opened.is_empty(), "opened by {} holes: {:?}", opened.len(), &opened[..opened.len().min(8)]);
}

/// When a symbol comes in one of the files, in microseconds. 60 of them are before the call. Its first frame has 396, and each one with a voice 864.
fn symbol(n: u32) -> u32 {
    1_000 + n * 625 / 3
}
const FIRST: u32 = 60 + 396;

/// What the modem says when nobody is there, from one time to the other.
fn noise(from: u32, to: u32, seed: &mut u32) -> Vec<(u8, u32)> {
    let (mut out, mut at) = (vec![], from);
    while at < to {
        out.push((dice(seed, 256) as u8, at));
        at += 560 + dice(seed, 260);
    }
    out
}

/// So many samples in the speaker after this time aren't silence.
fn after(h: &Heard, at: u32) -> usize {
    h.sound[(at / 125) as usize..].iter().filter(|&&v| v != 0).count()
}

/// The clear call, broken off right behind its last voice.
fn cut_off() -> (Vec<(u8, u32)>, u32) {
    let ends = symbol(FIRST + 12 * 864);
    (bytes(CLEAR).into_iter().filter(|x| x.1 < ends).collect(), ends)
}

#[test]
fn only_the_algorithm_says_that_its_encrypted() {
    // Half of what it says is as in a call that isn't. So it isn't called encrypted, but it isn't opened either.
    for down in [false, true] {
        let mut d = Digital::NEW;
        for (b, at) in bytes(ZERO) {
            d.put(if down { !b } else { b }, at);
            d.work(|| 0);
            assert_eq!(d.open, Open::Begins);
        }
        assert_eq!((d.pieces, d.frames.net), (18, 0x293));
    }
}

#[test]
fn a_clear_voice_is_never_called_encrypted() {
    // Where the modem begins anew nobody knows what was sent, and it's guessed: half of that is wrong, as in an encrypted call. A padlock on a voice that everybody may hear would shut the speaker, and a scan
    // would go on in the middle of a sentence. Holes of up to 52 milliseconds, anywhere; on a real radio they have some 20.
    let all = bytes(CLEAR);
    let mut closed = vec![];
    for long in (4..85).step_by(5) {
        for from in (20..all.len() - long).step_by(23) {
            let mut d = Digital::NEW;
            for (i, &(b, at)) in all.iter().enumerate() {
                if i == from {
                    d.put(0, LOST);
                }
                if !(from..from + long).contains(&i) {
                    d.put(b, at);
                    d.work(|| 0);
                }
                if d.open == Open::Secret {
                    closed.push((long, from));
                    break;
                }
            }
        }
    }
    assert!(closed.is_empty(), "closed by {} holes: {:?}", closed.len(), &closed[..closed.len().min(8)]);
}

#[test]
fn noise_doesnt_say_that_somebody_is_encrypted() {
    // Whatever isn't clear looks like that. So behind an end that nobody has heard there would be a padlock, and a scan would go on at once. In the middle of a sentence the speaker would be shut for a third of a
    // second more than the noise lasts.
    let ((one, ends), all) = (cut_off(), bytes(CLEAR));
    fn closed(mut call: impl Iterator<Item = (u8, u32)>) -> bool {
        let mut d = Digital::NEW;
        call.any(|(b, at)| {
            d.put(b, at);
            d.work(|| 0);
            d.open == Open::Secret
        })
    }
    for k in 0..60 {
        assert!(!closed(one.iter().copied().chain(noise(ends + k * 531, ends + 500_000, &mut (k + 1)))), "behind the end, {k}");
        for long in [100_000, 200_000, 300_000] {
            let from = symbol(FIRST + 2 * 864) + k * 17_300;
            let gone = from..from + long;
            let mut call = [noise(from, from + long, &mut (k + 77)), all.iter().copied().filter(|x| !gone.contains(&x.1)).collect()].concat();
            call.sort_by_key(|x| x.1);
            assert!(!closed(call.into_iter()), "{} ms of noise, {k}", long / 1_000);
        }
    }
}

#[test]
fn a_break_over_a_head_doesnt_end_a_call() {
    // What was missing is guessed, and by chance that can look like another kind of frame. It was due, so it goes on as if nothing had been there.
    let all = bytes(CLEAR);
    for f in 2..12 {
        for k in 0..60 {
            let from = symbol(FIRST + f * 864) - 20_000 + k * 500;
            let gone = from..from + 12_000 + k % 7 * 3_500;
            let (mut d, mut here) = (Digital::NEW, true);
            for &(b, at) in all.iter().filter(|x| !gone.contains(&x.1) && x.1 < symbol(FIRST + 12 * 864)) {
                if here && at >= gone.end {
                    d.put(0, LOST);
                    here = false;
                }
                d.put(b, at);
                d.work(|| 0);
                assert!(d.open == Open::Clear || at < symbol(FIRST + 2 * 864), "frame {f}, a break of {} ms, {k}", (gone.end - gone.start) / 1_000);
            }
        }
    }
}

#[test]
fn an_encrypted_call_right_behind_a_clear_one() {
    // Neither the end of the first is heard nor the beginning of the second, and both are on the same network.
    let ((one, ends), from) = (cut_off(), symbol(FIRST));
    let mut played = vec![];
    for gap in (2_000..200_000).step_by(3_700) {
        let mut seed = gap;
        let two = bytes(ZERO).into_iter().filter(|x| x.1 >= from).map(|(b, at)| (b, at - from + ends + gap));
        let h = hear(one.iter().copied().chain(noise(ends, ends + gap, &mut seed)).chain(two).map(Some));
        played.push(after(&h, ends));
    }
    rarely(played);
}

#[test]
fn an_encrypted_station_takes_over_in_the_middle() {
    // A stronger one, at any moment of the clear call. What's left of the clear one's last frame can sound like nothing for a moment, never longer. (Only if it begins just when a frame is due, to a few
    // thousandths of a second, nobody can tell before it says how it's encrypted.)
    let (all, from) = (bytes(CLEAR), symbol(FIRST));
    let mut played = vec![];
    for at in (symbol(FIRST + 4 * 864) + 4_000..symbol(FIRST + 8 * 864)).step_by(9_700) {
        let two = bytes(ZERO).into_iter().filter(|x| x.1 >= from).map(|(b, t)| (b, t - from + at));
        let h = hear(all.iter().copied().filter(|x| x.1 < at).chain(two).map(Some));
        played.push(after(&h, at));
    }
    let mean = played.iter().sum::<usize>() / played.len();
    // Without a look at a beginning in the middle it would be 1,070 in the mean.
    assert!(mean <= 930 && played.iter().all(|&n| n <= 9 * FRAME + SOUND + FADE), "{mean} samples in the mean: {played:?}");
}

#[test]
fn nothing_follows_from_what_was_before_a_long_silence() {
    // Not a byte for a while, and then somebody else begins, at any place in what would have been the old call's beat. The old one's last piece is only complete with the next byte, so that one is still heard.
    let ((one, ends), from) = (cut_off(), symbol(FIRST));
    for gap in (270_000..460_000).step_by(6_100) {
        let two = bytes(ZERO).into_iter().filter(|x| x.1 >= from).map(|(b, at)| (b, at - from + ends + gap));
        let h = hear(one.iter().copied().chain(two).map(Some));
        assert!(after(&h, ends + gap) <= FRAME + FADE, "{} samples after {} ms without a byte", after(&h, ends + gap), gap / 1_000);
    }
}

#[test]
fn the_speaker_never_says_anything_twice() {
    // It reads its ring by itself, whether there's something new in it or not. Now and then the processor is busy for longer than there's something left. Here that's for 25 milliseconds, ten before nothing is
    // left, right behind a call without an end. For the other 15 it gets to hear what's old, but then there's silence, and not the last voice once more until the ring is through.
    let (one, ends) = cut_off();
    let mut h = Heard { d: Digital::NEW, sound: vec![], groups: vec![] };
    let (mut waits, mut late, mut once) = (vec![], 0, false);
    for (b, at) in one.into_iter().chain(noise(ends, ends + 400_000, &mut 5)) {
        while h.sound.len() < at as usize / 125 {
            h.sound.push(h.d.sound[h.sound.len() % SOUND] as i32 - MIDDLE as i32);
        }
        waits.push((b, at));
        // As soon as less than ten milliseconds are left.
        let left = (h.d.to as usize + SOUND - h.sound.len() % SOUND) % SOUND;
        late = if late > 0 { late - 1 } else if at > ends && left < 80 && !once { 40 } else { 0 };
        once |= late > 0;
        if late == 0 {
            NOW.set(h.sound.len() % SOUND);
            for (b, at) in waits.drain(..) {
                h.d.put(b, at);
            }
            h.d.work(|| NOW.get());
        }
    }
    let again = h.sound[(ends / 125) as usize..].windows(SOUND + 40).filter(|w| w[0].abs() > 25 && (0..40).all(|i| w[i] == w[i + SOUND])).count();
    assert!(once && again <= 15 * 8, "{again} samples are heard again, a round later");
}

#[test]
fn nothing_is_left_of_a_call_without_an_end() {
    let (one, ends) = cut_off();
    let mut played = vec![];
    for seed in 1..60 {
        // In every other one the modem has begun anew somewhere in the last frame.
        let hole = ends - 150_000 + seed * 2_000;
        let there = |x: &(u8, u32)| seed % 2 == 0 || !(hole..hole + 20_000).contains(&x.1);
        let (first, then): (Vec<_>, Vec<_>) = one.iter().copied().filter(there).partition(|x| seed % 2 == 0 || x.1 < hole);
        let lost = if seed % 2 == 0 { None } else { Some(None) };
        let h = hear(first.into_iter().map(Some).chain(lost).chain(then.into_iter().map(Some)).chain(noise(ends, ends + 1_000_000, &mut { seed }).into_iter().map(Some)));
        played.push(after(&h, ends));
        assert!(!h.d.frames.there() || h.d.open != Open::Clear);
    }
    rarely(played);
}

/// What was on its way to the speaker when a call broke off is still heard, and then nothing more. Now and then noise looks a little like a beginning. Then it's a frame longer, or two.
fn rarely(played: Vec<usize>) {
    let more = played.iter().filter(|&&n| n > SOUND + FADE).count();
    assert!(more <= played.len() / 10 && played.iter().all(|&n| n <= 18 * FRAME + SOUND + FADE), "{more} of {}: {played:?}", played.len());
}

/// The first 57 signs of a frame, with one that belongs to the repeater. Some of the head's are turned.
fn begins(net: u16, kind: u16, turned: u32) -> impl Iterator<Item = signs::Sign> {
    let mut head = turned;
    for i in 0..16 {
        head ^= if (net << 4 | kind) & 0x8000 >> i != 0 { frames::HEAD[i] } else { 0 };
    }
    let all = (frames::BEGINS as u64) << 32 | head as u64;
    (0..57).map(move |i| signs::Sign { below: i != 35 && all >> (55 - (i - i / 36)) & 1 != 0, sure: 9, reach: 0 })
}

#[test]
fn an_end_is_an_end_even_if_its_hard_to_hear() {
    // 32 signs name the kind of a frame, and that there's none with a voice any more. When a frame is due and begins, it's from the network that's known, and nine of them may be wrong. Without a frame before
    // it, only four.
    let mut seed = 11;
    let (mut ends, mut goes_on) = (0, 0);
    for _ in 0..500 {
        let mut turned = 0u32;
        while turned.count_ones() < 7 {
            turned |= 1 << dice(&mut seed, 32);
        }
        for kind in [3, 10] {
            let mut f = Frames::NEW;
            for s in begins(0x293, 5, 0) {
                f.hear(s);
            }
            // The voice, which doesn't matter here.
            for i in 57..864 {
                f.hear(signs::Sign { below: i & 1 != 0, sure: 9, reach: 0 });
            }
            let over = begins(0x293, kind, turned).any(|s| f.hear(s) == Said::Over);
            // Very seldom they turn it into the head of another network.
            ends += (kind == 3 && over && !f.there() && f.net == 0x293) as u32;
            goes_on += (kind == 10 && !over && f.kind == 10) as u32;
        }
    }
    assert!(ends > 480 && goes_on > 480, "{ends} ends and {goes_on} voices of 500");
}

#[test]
fn another_network_is_somebody_else() {
    // A stronger one takes the frequency over, just when a frame is due.
    let mut d = Digital::NEW;
    for s in begins(0x293, 5, 0) {
        d.frames.hear(s);
    }
    for i in 57..864 {
        d.frames.hear(signs::Sign { below: i & 1 != 0, sure: 9, reach: 0 });
    }
    assert!(begins(0x2AB, 10, 0).any(|s| d.frames.hear(s) == Said::Over));
    assert_eq!((d.frames.net, d.frames.kind, d.frames.there()), (0x2AB, 10, true));
}

#[test]
fn no_time_for_a_while() {
    // More bytes than there's room for. The newest are in the places of the oldest then, so one that came later would be read first, and then one from the past: to a clock that goes round every 16 seconds that's
    // 80,000 symbols later, and all of them would be worked out.
    let all = bytes(CLEAR);
    for many in [40, 64, 65, 90, 128, 200] {
        let mut d = Digital::NEW;
        for (i, &(b, at)) in all.iter().enumerate() {
            d.put(b, at);
            if !(600..600 + many).contains(&i) {
                d.work(|| 0);
                assert_eq!(d.at, at * MICRO, "after {many} bytes at once, byte {i}");
            }
        }
        assert!(d.pieces >= 100 && d.open == Open::Begins && d.frames.kind == 3, "{} pieces after {many} bytes at once", d.pieces);
    }
}

#[test]
fn the_oldest_byte_is_replaced_while_somebody_reads_it() {
    // All 64 places are full, and just then the quick interrupt has one more. Whoever reads the oldest one now gets the newest, and the next is from the past.
    let all = bytes(CLEAR);
    for i in (600..1_500).step_by(97) {
        let mut d = Digital::NEW;
        for &(b, at) in &all[..i] {
            d.put(b, at);
            d.work(|| 0);
        }
        let was = d.pieces;
        for &(b, at) in &all[i..i + 65] {
            d.put(b, at);
        }
        d.came = d.came.wrapping_sub(1);
        d.work(|| 0);
        d.came = d.came.wrapping_add(1);
        d.work(|| 0);
        let many = d.pieces.wrapping_sub(was);
        assert!(many <= 4 && d.at == all[i + 64].1 * MICRO, "{many} pieces at once");
    }
}

#[test]
fn the_speaker_doesnt_wait_for_all_that_has_come() {
    // Half a second of a call at once, as if there had been no time for it. The speaker's ring is looked after before each byte, not only when everything is done.
    let mut d = Digital::NEW;
    let all = bytes(CLEAR);
    let mut looks = 0;
    for some in all.chunks(60) {
        for &(b, at) in some {
            d.put(b, at);
        }
        LOOKS.set(0);
        d.work(|| {
            LOOKS.set(LOOKS.get() + 1);
            0
        });
        looks = looks.max(some.len() - LOOKS.get().min(some.len()));
    }
    assert_eq!(looks, 0, "bytes without a look at the speaker");
}

#[test]
fn after_a_break_every_piece_is_said() {
    // Now and then the modem begins anew, and for some 20 milliseconds nothing comes. Then two pieces of the voice can be ready at once. The first one has to be on its way to the speaker before the second is in its
    // place, and none may be lost because there's no room for it yet.
    let all = bytes(CLEAR);
    let end = all.last().unwrap().1 as usize / 125;
    for k in 0..60u32 {
        let from = 700_000 + 19_300 * k;
        let gone = from..from + 12_000 + k % 5 * 2_000;
        let mut here = false;
        let h = hear(all.iter().filter(|b| !gone.contains(&b.1)).flat_map(|&b| {
            let first = b.1 >= gone.end && !core::mem::replace(&mut here, b.1 >= gone.end);
            [first.then_some(None), Some(Some(b))].into_iter().flatten()
        }));
        let v = &h.sound[h.sound.iter().position(|&v| v != 0).unwrap()..end - 400];
        let silent = v.split(|&v| v != 0).map(|q| q.len()).max().unwrap();
        assert!(silent <= 56, "{silent} samples of silence with a break of {} ms after {} ms", (gone.end - gone.start) / 1_000, from / 1_000);
        let again = v.windows(SOUND + 40).filter(|w| w[0].abs() > 25 && (0..40).all(|i| w[i] == w[i + SOUND])).count();
        assert_eq!(again, 0, "heard twice, with a break after {} ms", from / 1_000);
    }
}

#[test]
fn the_next_one_has_a_voice_of_their_own() {
    let h = hear(bytes(CLEAR).into_iter().map(Some));
    assert_eq!((h.d.voice.height, h.d.voice.many, h.d.calls), (88, 30, 0));
    assert!(h.d.voice.last.iter().all(|&v| v == 0));
}

#[test]
fn noise_is_nobody() {
    // Six minutes of it. A few times it looks like a beginning, and then there's no network behind it.
    let mut seed = 1;
    let mut at = 1_000u32;
    let mut d = Digital::NEW;
    let mut begins = 0;
    for _ in 0..540_000 {
        at = at.wrapping_add(560 + dice(&mut seed, 260));
        let there = d.frames.there();
        d.put(dice(&mut seed, 256) as u8, at & 0xFF_FFFF);
        d.work(|| 0);
        begins += (d.frames.there() && !there) as u32;
        assert!(d.open != Open::Clear);
    }
    assert_eq!((d.frames.heads, d.pieces), (0, 0), "after {begins} beginnings");
}

#[test]
fn a_turned_sign_is_as_if_it_had_always_been_so() {
    let mut seed = 7;
    let (mut v, mut g) = (Voice::NEW, Guess::NEW);
    let (mut a, mut b) = (Look::NEW, Look::NEW);
    let mut done = 0;
    while done < 400 {
        let mut p = Piece::NEW;
        for i in 0..SIGNS {
            p.neg[i] = dice(&mut seed, 2) != 0;
        }
        for i in 0..72 {
            (p.sure[i], p.reach[i]) = (dice(&mut seed, 16) as u8, dice(&mut seed, 160) as i8);
        }
        if !g.sees(&mut a, &p, &v) {
            continue;
        }
        for _ in 0..4 {
            // One of the signs behind the first word, or one that nobody has heard.
            let j = loop {
                let j = dice(&mut seed, SIGNS as u32) as usize;
                if j >= 72 || guess::word_of(j) >= 1 && guess::word_of(j) <= 3 {
                    break j;
                }
            };
            a.turns(&mut p, j);
            assert!(g.sees(&mut b, &p, &v) && a.same(&b), "sign {j}");
        }
        g.told(&mut a, &mut p, &mut v);
        done += 1;
    }
}

#[test]
fn whatever_comes_it_speaks() {
    // Chance alone: every height, every loudness, and nothing outside of any table. The tests look at each access.
    let mut seed = 5;
    let (mut v, mut g, mut l) = (Voice::NEW, Guess::NEW, Look::NEW);
    let mut heights = std::collections::HashSet::new();
    for _ in 0..4_000 {
        let mut p = Piece::NEW;
        for i in 0..72 {
            (p.neg[i], p.sure[i], p.reach[i]) = (dice(&mut seed, 2) != 0, dice(&mut seed, 16) as u8, dice(&mut seed, 160) as i8);
        }
        if g.hear(&mut l, &mut p, &mut v) {
            heights.insert(v.height);
            v.speak();
        }
    }
    assert!(heights.len() > 180, "{} heights", heights.len());
}

#[test]
fn one_or_two_wrong_signs_in_the_group() {
    let field = FIELD;
    assert_eq!(group(&mut Nothing, &field), (1_234, true));
    let turned = |i: usize, f: &mut [u32; 4]| f[i / 32] ^= 1 << (31 - i % 32);
    let mut right = 0;
    for i in 0..120 {
        let mut f = field;
        turned(i, &mut f);
        assert_eq!(group(&mut Nothing, &f), (1_234, true), "sign {i}");
        for k in (0..i).step_by(7) {
            let mut f = f;
            turned(k, &mut f);
            right += (group(&mut Nothing, &f).0 == 1_234) as u32;
        }
    }
    assert!(right > 1_000, "{right} of 1,080");
}

/// A soft station is made as loud as others, a loud one hardly louder, and nothing is ever cut off. Beside an ordinary voice, digital ones were too quiet.
#[test]
fn soft_voices_get_louder() {
    use super::voice::{Voice, FRAME};
    // The same vowel as strong as it was sent, four times weaker, and four times stronger: a strength is the logarithm of it, 2,048 for twice as much.
    let mean = |more: i16| {
        let mut v = Voice::NEW;
        (v.toned, v.height, v.many) = (0xFFF, 88, 30);
        v.last = core::array::from_fn(|l| if l == 0 { 0 } else { 21_600 - 250 * l as i16 + more });
        let (mut sums, mut widest) = ((0i64, 0i64), 0);
        for piece in 0..150 {
            v.speak();
            for i in 0..FRAME {
                let p = v.pulse(i) as i32 - MIDDLE as i32;
                widest = widest.max(p.abs());
                if piece >= 100 {
                    sums = (sums.0 + v.out[i].unsigned_abs() as i64, sums.1 + p.abs() as i64);
                }
            }
        }
        assert!(widest < MIDDLE as i32, "cut off: {widest}");
        // It uses all the room there is, or nearly.
        assert!(widest > MIDDLE as i32 * 4 / 5, "{widest}");
        // Both of 32,768.
        (sums.0 / (50 * FRAME as i64), sums.1 * 1_024 / 75 / (50 * FRAME as i64))
    };
    let (soft, usual, strong) = (mean(-4_096), mean(0), mean(3_000));
    assert!(soft.0 * 3 < usual.0 && usual.0 * 2 < strong.0, "{soft:?} {usual:?} {strong:?}");
    // Between the softest and the loudest one there's little left of that, and a usual one is twice as loud as it was, at least.
    assert!(strong.1 < soft.1 * 2 && usual.1 > usual.0 * 2 && soft.1 > soft.0 * 5, "{soft:?} {usual:?} {strong:?}");
}

/// What lies below 300 Hz is out of a small speaker's reach, and an ordinary voice has nothing there. It doesn't take any room from the rest: with a deep voice's lowest tones as strong as they like, what's above them is as loud as without.
#[test]
fn the_lowest_tones_take_no_room() {
    use super::voice::{Voice, FRAME};
    let heard = |low: i16| {
        let mut v = Voice::NEW;
        // 100 Hz, and 35 harmonics of that.
        (v.toned, v.height, v.many) = (0xFFF, 120, 35);
        v.last = core::array::from_fn(|l| match l {
            0 => 0,
            1 | 2 => 19_600 + low,
            _ => 19_600 - 150 * l as i16,
        });
        for _ in 0..100 {
            v.speak();
        }
        // How much of 800 Hz is in it, the eighth harmonic.
        let (mut a, mut b) = (0f64, 0f64);
        for piece in 0..10 {
            v.speak();
            for i in 0..FRAME {
                let (p, t) = (v.pulse(i) as f64 - MIDDLE as f64, (piece * FRAME + i) as f64 * (8.0 * 4.0 / 319.0) * core::f64::consts::TAU);
                (a, b) = (a + p * t.cos(), b + p * t.sin());
            }
        }
        (a * a + b * b).sqrt()
    };
    let (without, with) = (heard(-8_000), heard(2_048));
    assert!(with > without * 0.8, "{without:.0} without them, {with:.0} with them");
}

/// Where the loudness was guessed wrong, a piece of 20 milliseconds comes out many times louder than the voice. It's held down, and nobody who goes on talking gets softer for it. A voice that really gets louder is heard like that.
#[test]
fn a_crack_is_held_down() {
    use super::voice::{Voice, FRAME};
    let mut v = Voice::NEW;
    (v.toned, v.height, v.many) = (0xFFF, 88, 30);
    let mut says = |more: i16| {
        v.last = core::array::from_fn(|l| if l == 0 { 0 } else { 19_600 - 250 * l as i16 + more });
        v.speak();
        (0..FRAME).map(|i| (v.pulse(i) as i64 - MIDDLE as i64).abs()).sum::<i64>() / FRAME as i64
    };
    let before = (0..150).map(|_| says(0)).last().unwrap();
    // Eight times as strong for a moment.
    let crack = says(6_144);
    says(0);
    let after = says(0);
    assert!(crack < before * 3 / 2, "{before}, and the crack {crack}");
    assert!(after > before * 2 / 3, "{before}, and then {after}");
    // Twice as strong from now on. Both are at the limit, and which piece has the higher peak is a matter of chance, so it's the mean of ten.
    let louder = (0..20).map(|_| says(2_048)).skip(10).sum::<i64>() / 10;
    assert!(louder > before * 9 / 10, "{before}, and louder {louder}");
}
