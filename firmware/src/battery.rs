//! The battery's bars. Method and thresholds are Kestrel's: four readings averaged, none while transmitting or just after, and a
//! little stickiness so a bar doesn't flicker.

/// Readings skipped after a transmission, about ten seconds.
const REST: u8 = 45;

pub struct Battery {
    /// The factory's six steps for this radio, from an empty to a full battery.
    steps: [u8; 6],
    readings: [u16; 4],
    at: usize,
    rest: u8,
    bars: u8,
}

impl Battery {
    pub fn new(steps: [u8; 6], first: u16) -> Battery {
        let mut b = Battery { steps, readings: [first; 4], at: 0, rest: 0, bars: 4 };
        b.count();
        b
    }

    /// One reading every quarter second.
    pub fn reading(&mut self, raw: u16, sending: bool) {
        if sending {
            self.rest = REST;
        } else if self.rest > 0 {
            self.rest -= 1;
        } else {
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
