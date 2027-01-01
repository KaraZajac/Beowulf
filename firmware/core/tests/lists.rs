//! The real lists: is what the radio finds near a place what a plain calculation finds in the plain tables?
//!
//! The plain tables are lists/us-plain, which `python3 lists/build.py --get` makes together with lists/us.pack. They aren't in the repository, and without them there's nothing to compare with.
use std::collections::HashMap;
use std::path::PathBuf;

use beowulf_core::channels::{weather, Book, Group, Place};
use beowulf_core::kept::Kept;
use beowulf_core::lists::{units, Air, List, Lists, Near, AT, ROOM};
use beowulf_core::memory::Memory;

struct Pack {
    bytes: Vec<u8>,
    /// How many times it was asked, and for how many bytes.
    asked: u32,
    read: u32,
}

impl Memory for Pack {
    fn read(&mut self, at: u32, to: &mut [u8]) {
        let at = (at - AT) as usize;
        assert!(at + to.len() <= ROOM as usize, "reads past the end of the lists");
        self.asked += 1;
        self.read += to.len() as u32;
        for (i, b) in to.iter_mut().enumerate() {
            *b = *self.bytes.get(at + i).unwrap_or(&0xFF);
        }
    }
    fn write(&mut self, _: u32, _: &[u8]) {
        panic!()
    }
    fn erase(&mut self, _: u32) {
        panic!()
    }
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lists")
}

fn pack() -> Option<Pack> {
    std::fs::read(folder().join("us.pack")).ok().map(|bytes| Pack { bytes, asked: 0, read: 0 }).or_else(|| {
        println!("skipped: no lists/us.pack");
        None
    })
}

/// The same, if the plain tables are there, too.
fn with_tables() -> Option<Pack> {
    if !folder().join("us-plain").exists() {
        println!("skipped: no lists/us-plain (python3 lists/build.py --get makes it)");
        return None;
    }
    pack()
}

/// A plain table: names have no commas in them.
fn table(name: &str) -> Vec<Vec<String>> {
    let s = std::fs::read_to_string(folder().join("us-plain").join(name)).unwrap();
    s.lines().skip(1).map(|l| l.split(',').map(str::to_string).collect()).collect()
}

fn miles(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb, d) = (a.0.to_radians(), b.0.to_radians(), (b.1 - a.1).to_radians());
    3958.8 * (la.sin() * lb.sin() + la.cos() * lb.cos() * d.cos()).min(1.0).acos()
}

fn at(r: &[String], i: usize) -> (f64, f64) {
    (r[i].parse().unwrap(), r[i + 1].parse().unwrap())
}

fn word(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap().trim_end().to_string()
}

fn random(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed as usize
}

#[test]
fn every_zip_code() {
    let Some(mut m) = with_tables() else { return };
    let l = Lists::open(&mut m).unwrap();
    let all = table("zips.csv");
    let known: HashMap<u32, &Vec<String>> = all.iter().map(|r| (r[0].parse().unwrap(), r)).collect();
    let mut worst = 0.0f64;
    for code in 0..100_000u32 {
        let got = l.zip(&mut m, code);
        let Some(r) = known.get(&code) else {
            // Not a place: the nearest number of the same area, or nothing if the area has none.
            let near = (0..100).flat_map(|d| [code.wrapping_sub(d), code + d]).find(|c| c / 100 == code / 100 && known.contains_key(c));
            assert_eq!(got.map(|z| z.code), near, "{code}");
            continue;
        };
        let z = got.unwrap();
        assert_eq!((z.code, word(&z.state)), (code, r[3].clone()));
        let off = miles(at(r, 1), (17.0 + z.spot.y as f64 / 256.0, z.spot.x as f64 / 256.0 - 181.0));
        // Alaska's areas are hundreds of miles wide, and so are their steps.
        assert!(off < if r[3] == "AK" { 25.0 } else { 3.0 }, "{code} is {off:.1} miles off");
        if r[3] != "AK" {
            worst = worst.max(off);
        }
    }
    println!("{} ZIP codes, none more than {worst:.1} miles off outside Alaska", all.len());
}

/// 1,000 random ZIP codes: the same nearest stations as a plain calculation, with the same names, frequencies, distances and directions.
#[test]
fn the_nearest_stations() {
    let Some(mut m) = with_tables() else { return };
    let l = Lists::open(&mut m).unwrap();
    let (zips, mut seed) = (table("zips.csv"), 0x1234_5678_9ABCu64);
    for (list, name, reach, most) in [(List::Repeaters, "repeaters.csv", 75.0, 40), (List::Airports, "airports.csv", 50.0, 16), (List::Weather, "weather.csv", 100.0, 4)] {
        let all = table(name);
        let (mut checked, mut full) = (0, 0);
        for _ in 0..1_000 {
            let r = &zips[random(&mut seed) % zips.len()];
            // From where the radio thinks the ZIP code is: how far off that can be is the other test.
            let z = l.zip(&mut m, r[0].parse().unwrap()).unwrap();
            let here = (17.0 + z.spot.y as f64 / 256.0, z.spot.x as f64 / 256.0 - 181.0);
            let mut plain: Vec<(f64, &Vec<String>)> = all.iter().filter(|a| (at(a, 0).0 - here.0).abs() < 2.0).map(|a| (miles(here, at(a, 0)), a)).filter(|a| a.0 <= reach + 1.0).collect();
            plain.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut out = [Near::NOTHING; 40];
            let n = l.near(&mut m, list, z.spot, units(reach as i32), &mut out[..most]);
            // As many as there are, give or take those right at the edge.
            let (least, more) = (plain.iter().filter(|a| a.0 < reach - 1.0).count().min(most), plain.len().min(most));
            assert!((least..=more).contains(&n), "{}: {n} {name}, should be {least} to {more}", r[0]);
            full += (n == most) as u32;
            let last = plain.get(n.wrapping_sub(1)).map_or(0.0, |a| a.0);
            for (i, o) in out[..n].iter().enumerate() {
                assert!(i == 0 || out[i - 1].far <= o.far, "not sorted");
                // Which one is it? The one at that distance with the same name and channels.
                let (what, channels) = match list {
                    List::Repeaters => {
                        let x = l.repeater(&mut m, o.at());
                        (word(&x.town) + "/" + &word(&x.call), vec![(x.hears, x.talks as i64)])
                    }
                    List::Airports => {
                        let (town, count) = l.airport(&mut m, o.at());
                        (word(&town), (0..count).map(|i| l.airport_channel(&mut m, o.at(), i)).map(|(hz, k)| (hz, k as i64)).collect())
                    }
                    List::Weather => {
                        let x = l.station(&mut m, o.at());
                        (word(&x.town), vec![(x.channel as u32, 0)])
                    }
                    List::Music => unreachable!(),
                };
                let far = o.far as f64 * 69.09 / 4096.0;
                let same = |a: &&(f64, &Vec<String>)| {
                    let r = a.1;
                    (a.0 - far).abs() < 0.25 + a.0 * 0.01
                        && match list {
                            List::Repeaters => {
                                let (hz, shift): (u32, i64) = (r[2].parse().unwrap(), r[3].parse().unwrap());
                                let usual = if hz < 200_000_000 { 600_000 } else if hz < 300_000_000 { 1_600_000 } else { 5_000_000 };
                                let talks = if shift.abs() == usual { hz as i64 + shift } else { 0 };
                                what == format!("{}/{}", r[6], r[5].chars().take(6).collect::<String>()) && channels[0] == (hz, talks)
                            }
                            List::Airports => {
                                let c: Vec<(u32, i64)> = r[4].split(' ').map(|c| c.split_once(':').unwrap()).map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).collect();
                                what == r[3] && channels == c
                            }
                            List::Weather => what == r[4] && channels[0].0 == r[2].parse::<u32>().unwrap(),
                            List::Music => unreachable!(),
                        }
                };
                // Its direction, unless it's so near that a few hundred yards turn it. Clubs have twins: same name, frequency and distance.
                let right_way = |a: &&(f64, &Vec<String>)| {
                    let p = at(a.1, 0);
                    let angle = ((p.1 - here.1) * ((p.0 + here.0) / 2.0).to_radians().cos()).atan2(p.0 - here.0).to_degrees().rem_euclid(360.0);
                    let turn = (angle - o.way as f64 * 45.0 + 540.0).rem_euclid(360.0) - 180.0;
                    a.0 < 3.0 || turn.abs() < 22.5 + 5.0
                };
                let Some(found) = plain.iter().filter(same).find(right_way) else {
                    panic!("{}: {what} {channels:?}, {far:.1} miles at {} degrees, isn't in the plain table", r[0], o.way as u32 * 45)
                };
                // And it belongs among the nearest.
                assert!(found.0 <= last + 0.25 + last * 0.01, "{}: {what} is {:.1} miles away, the last should be {last:.1}", r[0], found.0);
                checked += 1;
            }
        }
        println!("{name}: {checked} stations near 1000 ZIP codes, {full} times as many as fit");
    }
}

#[test]
fn the_music_of_a_place() {
    let Some(mut m) = with_tables() else { return };
    let l = Lists::open(&mut m).unwrap();
    let (zips, all) = (table("zips.csv"), table("fm.csv"));
    let mut seed = 88_100;
    let (mut heard, mut most) = (0, 0);
    for _ in 0..1_000 {
        let r = &zips[random(&mut seed) % zips.len()];
        let z = l.zip(&mut m, r[0].parse().unwrap()).unwrap();
        let here = (17.0 + z.spot.y as f64 / 256.0, z.spot.x as f64 / 256.0 - 181.0);
        // How far inside the reach of each station.
        let plain: Vec<(f64, u16, String)> = all
            .iter()
            .filter(|a| (at(a, 0).0 - here.0).abs() < 1.5)
            .map(|a| (a[3].parse::<f64>().unwrap() - miles(here, at(a, 0)), a[2].parse().unwrap(), a[4].clone()))
            .filter(|a| a.0 > -1.5)
            .collect();
        let mut out = [Near::NOTHING; 64];
        let n = l.near(&mut m, List::Music, z.spot, units(68), &mut out);
        let out = &out[..n];
        assert!(out.is_sorted_by_key(|o| o.far), "not in the order of the dial");
        // Everything that's clearly in reach is there, and nothing that clearly isn't.
        let name = |m: &mut Pack, o: &Near| (o.far, word(&l.music(m, o.at())));
        let found: Vec<(u16, String)> = out.iter().map(|o| name(&mut m, o)).collect();
        for (inside, channel, call) in &plain {
            assert!(*inside < 1.2 || found.contains(&(*channel, call.clone())), "{}: {call} is missing, {inside:.1} miles inside", r[0]);
        }
        assert!(found.iter().all(|f| plain.iter().any(|p| (p.1, &p.2) == (f.0, &f.1))), "{}: {found:?}", r[0]);
        heard += (n > 0) as u32;
        most = most.max(n);
    }
    // Only the emptiest places have none, and nowhere are there more than the radio keeps.
    assert!(heard > 970 && (40..=56).contains(&most), "{heard} {most}");
}

#[test]
fn around_chicago() {
    let Some(mut m) = pack() else { return };
    let l = Lists::open(&mut m).unwrap();
    let here = l.zip(&mut m, 60601).unwrap();
    let mut out = [Near::NOTHING; 16];
    assert!(l.near(&mut m, List::Airports, here.spot, 200, &mut out) > 3);
    let (name, _) = l.airport(&mut m, out[0].at());
    assert_eq!((word(&name), out[0].miles(), out[0].way, l.airport_channel(&mut m, out[0].at(), 0)), ("Midway".into(), 10, 5, (135_200_000, Air::Tower)));
}

/// What the radio does with a place, wherever it is on the map.
fn everything(m: &mut Pack, l: &Lists, code: u32) {
    let Some(z) = l.zip(m, code) else { return };
    let mut out = [Near::NOTHING; 48];
    for (list, reach, most) in [(List::Repeaters, 75, 40), (List::Airports, 50, 16), (List::Weather, 100, 4), (List::Music, 68, 48)] {
        let n = l.near(m, list, z.spot, units(reach), &mut out[..most]);
        for o in &out[..n] {
            match list {
                List::Repeaters => {
                    l.repeater(m, o.at());
                }
                List::Airports => {
                    for i in 0..l.airport(m, o.at()).1 {
                        l.airport_channel(m, o.at(), i);
                    }
                }
                List::Weather => {
                    l.station(m, o.at());
                }
                // Their names are read one by one, when they're on the screen.
                List::Music => {
                    l.music(m, o.at());
                }
            }
        }
    }
}

/// How long the radio takes for that, in milliseconds: its bus has 3.75 million bits a second, and each question is five bytes.
fn took(m: &mut Pack) -> f64 {
    let bytes = std::mem::take(&mut m.read) + std::mem::take(&mut m.asked) * 5;
    bytes as f64 * 8.0 / 3_750.0
}

/// Where the most is. The search gives up after a certain number of records, and that must be far more than any place needs.
#[test]
fn never_long() {
    let Some(mut m) = with_tables() else { return };
    let l = Lists::open(&mut m).unwrap();
    let mut longest = (0.0, 0);
    for r in table("zips.csv").iter().step_by(7) {
        let code = r[0].parse().unwrap();
        took(&mut m);
        everything(&mut m, &l, code);
        let t = took(&mut m);
        if t > longest.0 {
            longest = (t, code);
        }
    }
    println!("at most {:.0} ms, at {:05}", longest.0, longest.1);
    assert!(longest.0 < 60.0);
}

/// The power went during an update, or the chip has lost something: the radio may find nonsense, but it neither stops nor searches for ever.
#[test]
fn damaged_lists() {
    let Some(mut m) = pack() else { return };
    let whole = m.bytes.clone();
    let l = Lists::open(&mut m).unwrap();
    let (mut seed, mut longest) = (0x9876_5432_1234u64, 0.0f64);
    for round in 0..400 {
        m.bytes.clone_from(&whole);
        let sectors = whole.len() / 4_096;
        for _ in 0..1 + random(&mut seed) % 12 {
            let at = random(&mut seed) % sectors * 4_096;
            for i in at..at + 4_096 {
                m.bytes[i] = match round % 4 {
                    0 => 0xFF,
                    1 => 0,
                    // Another sector, as if the lists had changed underneath.
                    2 => whole[(i + 4_096 * 17) % whole.len()],
                    _ => random(&mut seed) as u8,
                };
            }
        }
        // The tables at the beginning of each list do the most harm.
        for start in [36, 40, 44, 48, 52].map(|i| u32::from_le_bytes(whole[i..i + 4].try_into().unwrap()) as usize) {
            if round % 3 == 0 {
                for i in start..start + 2_000 {
                    m.bytes[i] = if round % 2 == 0 { random(&mut seed) as u8 } else { 0xFF };
                }
            }
        }
        for _ in 0..20 {
            took(&mut m);
            everything(&mut m, &l, random(&mut seed) as u32 % 100_000);
            longest = longest.max(took(&mut m));
        }
    }
    println!("at most {longest:.0} ms");
    assert!(longest < 1_000.0, "{longest:.0} ms: the radio would seem dead, and the watchdog would restart it");
}

/// A whole memory chip with nothing but the lists in it.
struct Whole(Vec<u8>);

impl Memory for Whole {
    fn read(&mut self, at: u32, to: &mut [u8]) {
        to.copy_from_slice(&self.0[at as usize..][..to.len()]);
    }
    fn write(&mut self, _: u32, _: &[u8]) {
        panic!()
    }
    fn erase(&mut self, _: u32) {
        panic!()
    }
}

/// Two weather stations near a place may be on the same channel. Only the nearer one is heard there, so only that one is listed, and the nearest of all comes first. Until 0.8.0 such a channel was there twice.
#[test]
fn every_weather_channel_once() {
    let Some(pack) = with_tables() else { return };
    let mut m = Whole(vec![0xFF; 0x20_0000]);
    m.0[AT as usize..][..pack.bytes.len()].copy_from_slice(&pack.bytes);
    let l = Lists::open(&mut m).unwrap();
    let mut b = Book::new();
    b.open(&mut m);
    let (zips, mut seed, mut fewer) = (table("zips.csv"), 11, 0);
    for _ in 0..400 {
        let Some(z) = l.zip(&mut m, zips[random(&mut seed) % zips.len()][0].parse().unwrap()) else { continue };
        let mut near = [Near::NOTHING; 4];
        let n = l.near(&mut m, List::Weather, z.spot, units(100), &mut near);
        let mut once: Vec<u32> = vec![];
        for s in &near[..n] {
            let hz = weather(l.station(&mut m, s.at()).channel - 1);
            if !once.contains(&hz) {
                once.push(hz);
            }
        }
        b.go_to(&mut m, z.spot);
        if n > 0 {
            let listed: Vec<u32> = (1..=b.weather()).map(|n| b.at(&mut m, Place { group: Group::Weather, n }, &Kept::NEW).unwrap().hears).collect();
            assert_eq!(listed, once);
            fewer += (once.len() < n) as u32;
        }
    }
    assert!(fewer > 5, "only {fewer} places have two stations on one channel: this test tests nothing");
}
