//! The keys. How they're wired and how they're read comes from UV-5RM-Kestrel (GPL-3.0).
//!
//! A new picture takes the display up to 60 ms, and a quick finger is down for less. So everything that takes its time calls `look` now and then,
//! and what was pressed meanwhile waits here until the main loop asks for it.

use at32f421_pac as pac;
use beowulf_core::ui::{Key, Press};

use crate::board;
use crate::hal::clock::SCLK_HZ;
use crate::hal::uptime;

/// No more often than this. All times are in tenths of a millisecond.
const EVERY: u16 = 40;
/// Contacts bounce: a change counts when it has lasted this long.
const CALM: u32 = 100;
const HOLD: u32 = 10_000;
/// A held arrow counts again from here on, ten times a second.
const REPEAT: u32 = 15_000;
const AGAIN: u32 = 1_000;

/// Every key has a number, the same as on the cable: 0 to 9, and then these.
const KEYS: [Key; 11] = [Key::Star, Key::Hash, Key::Menu, Key::Exit, Key::Up, Key::Down, Key::Vfo, Key::Ab, Key::Band, Key::Side1, Key::Side2];
const UP: u8 = 14;
const DOWN: u8 = 15;
const SIDE2: u8 = 20;
pub const NONE: u8 = 255;

/// How they're wired: a line of these for each of the four wires that can be pulled down, and before them one for the keys that need none.
const WIRES: [[u8; 4]; 5] = [[17, 16, 18, 19], [1, 2, 3, 10], [4, 5, 6, 0], [7, 8, 9, 11], [UP, DOWN, 12, 13]];

struct Keys {
    looked: u16,
    /// What was down at the last look, and for how long that hasn't changed.
    raw: u8,
    calm: u32,
    /// What's really down, and for how long.
    down: u8,
    held: u32,
    /// It has counted already, or never will.
    spent: bool,
    waiting: [(u8, Press); 8],
    n: usize,
}

const NOTHING: Keys = Keys { looked: 0, raw: NONE, calm: 0, down: NONE, held: 0, spent: true, waiting: [(NONE, Press::Tap); 8], n: 0 };
static mut STATE: Keys = NOTHING;

fn keys() -> &'static mut Keys {
    // There is one thread and no interrupt, and nobody here calls anybody who looks at the keys.
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}

pub fn key(n: u8) -> Key {
    match n {
        0..=9 => Key::Digit(n),
        _ => KEYS[(n as usize - 10) % KEYS.len()],
    }
}

/// From now on keys count. One that's down already doesn't until it's let go; it's the answer.
pub fn start() -> Option<Key> {
    let down = scan();
    *keys() = Keys { looked: uptime::now(), raw: down, down, ..NOTHING };
    (down != NONE).then(|| key(down))
}

/// Looks at the keys if it's time.
pub fn look() {
    let k = keys();
    let now = uptime::now();
    let passed = now.wrapping_sub(k.looked);
    if passed < EVERY {
        return;
    }
    k.looked = now;
    let raw = scan();
    if raw != k.raw {
        (k.raw, k.calm) = (raw, 0);
        return;
    }
    k.calm = k.calm.saturating_add(passed as u32);
    k.held = k.held.saturating_add(passed as u32);
    if raw != k.down {
        if k.calm >= CALM {
            if !k.spent {
                k.add(k.down, Press::Tap);
            }
            (k.down, k.held, k.spent) = (raw, 0, raw == NONE);
        }
    } else if !k.spent && k.held >= HOLD {
        k.spent = true;
        k.add(raw, Press::Hold);
    } else if matches!(raw, UP | DOWN) && k.held >= REPEAT {
        k.held -= AGAIN;
        k.add(raw, Press::Repeat);
    }
}

impl Keys {
    fn add(&mut self, key: u8, press: Press) {
        if let Some(w) = self.waiting.get_mut(self.n) {
            *w = (key, press);
            self.n += 1;
        }
    }
}

/// What was pressed, one after the other.
pub fn next() -> Option<(Key, Press)> {
    let k = keys();
    let (n, press) = k.waiting[0];
    if k.n == 0 {
        return None;
    }
    k.n -= 1;
    k.waiting.copy_within(1.., 0);
    Some((key(n), press))
}

/// The number of the key that's down, if somebody can dial with it. That's its work then, and letting it go doesn't count any more.
pub fn dialing() -> u8 {
    let k = keys();
    if k.down > DOWN {
        return NONE;
    }
    (k.spent, k.held) = (true, 0);
    k.down
}

fn scan() -> u8 {
    let dp = unsafe { pac::Peripherals::steal() };
    if board::read_side_key2(&dp.gpioa) {
        return SIDE2;
    }
    let mut found = NONE;
    for (i, wires) in WIRES.iter().enumerate() {
        board::set_keypad_row(&dp.gpiob, i as u8);
        cortex_m::asm::delay(SCLK_HZ / 200_000); // 5 us, until the wires have settled
        if let Some(c) = board::read_keypad_column(&dp.gpiob) {
            found = wires[c as usize & 3];
            break;
        }
    }
    board::set_keypad_rows_idle(&dp.gpiob);
    found
}
