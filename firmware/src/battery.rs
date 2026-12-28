//! The battery's bars. Method and thresholds are Kestrel's: four readings averaged, none while transmitting or just after, and a
//! little stickiness so a bar doesn't flicker.

/// No readings for so long after a transmission, in tenths of a millisecond: ten seconds. A hidden radio's shortest pause is fifteen.
const REST: u32 = 100_000;

pub struct Battery {
    /// The factory's six steps for this radio, from an empty to a full battery.
    steps: [u8; 6],
    readings: [u16; 4],
    at: usize,
    /// When it last transmitted.
    sent: u32,
    bars: u8,
}

impl Battery {
    pub fn new(steps: [u8; 6], first: u16) -> Battery {
        let mut b = Battery { steps, readings: [first; 4], at: 0, sent: 0u32.wrapping_sub(REST), bars: 4 };
        b.count();
        b
    }

    /// One reading every quarter second.
    pub fn reading(&mut self, raw: u16, sending: bool, now: u32) {
        if sending {
            self.sent = now;
        } else if now.wrapping_sub(self.sent) >= REST {
            self.readings[self.at] = raw;
            self.at = (self.at + 1) % 4;
            self.count();
        }
    }

    pub fn bars(&self) -> u8 {
        self.bars
    }

    fn now(&self) -> i16 {
        (self.readings.iter().sum::<u16>() / 4 >> 4) as i16
    }

    /// At the factory's lowest step, about 6.2 V, the current of a transmission can make the radio restart (Kestrel). Steps that don't rise
    /// are no measurement, so they forbid nothing.
    pub fn flat(&self) -> bool {
        self.steps[0] < self.steps[1] && self.now() <= self.steps[0] as i16
    }

    fn count(&mut self) {
        let now = self.now();
        let t = self.steps.map(i16::from);
        let steps = [t[2], t[3], (t[3] + t[4]) / 2, t[4]];
        let lit = self.bars as usize;
        // A lit bar goes out a little below its step, a dark one lights a little above it.
        self.bars = steps.iter().enumerate().filter(|&(i, &s)| now > if i < lit { s - 3 } else { s + 3 }).count() as u8;
    }
}
