//! From signs to frames, and in them the nine pieces of voice.
//!
//! Every frame of P25 begins with the same 24 symbols, and all of them are outer ones: strong, and their signs are certain. Behind them, 32 symbols say which network it is and what kind of frame. One
//! symbol in 36 belongs to the repeater and is skipped.

use super::guess::{Piece, HEARD};
use super::signs::Sign;
use super::{of, to};

/// The beginning: below is 1.
pub(super) const BEGINS: u32 = 0x04_CF5F;
/// What each bit of a head does to the 32 signs that say it: the twelve bits of the network, and the four of the kind.
pub(super) const HEAD: [u32; 16] = [0x80A9_3A77, 0x00F3_B5DF, 0x40A7_28E4, 0x0023_5547, 0x20FA_AE05, 0x00E2_1F7C, 0x1027_D8AA, 0x0071_0FBE, 0x0813_EC55, 0x0091_BDA8, 0x0453_7982, 0x0048_DED4, 0x0229_BCC1, 0x008D_551D, 0x01E7_6BBF, 0x00B5_1F51];
/// The kinds there are, four bits for each: the first frame, the end, voice, control, voice again, data, and the end with more.
const KINDS: u32 = 0x0FCA_7530;
/// The 32 signs of each of these kinds, for a network that's all zeros. And what each bit of a network changes in them, the lowest one first.
static KIND: [u32; 7] = {
    let (mut all, mut k) = ([0; 7], 0);
    while k < 28 {
        if KINDS >> k & 1 != 0 {
            all[k / 4] ^= HEAD[15 - k % 4];
        }
        k += 1;
    }
    all
};
static NET: [u32; 12] = {
    let (mut all, mut k) = ([0; 12], 0);
    while k < 12 {
        all[k] = HEAD[11 - k];
        k += 1;
    }
    all
};
/// Between the pieces of voice of every second frame, 120 signs say how it's encrypted. These say that it isn't: no key, and the algorithm for that, with everything that protects it.
static CLEAR: [u32; 4] = [0x0000_0000, 0x0000_0009, 0x8000_FB2D, 0x2BE6_7200];
/// So many of the signs may be wrong in either half of them. Each half counts by itself, because the algorithm and the key are only in the second one, and the first is all zeros here: that's also what a
/// signal that stands still looks like. By chance half of them are wrong, and with so many in both halves it's certain that it isn't this. In both: when the modem begins anew, up to forty signs of one half
/// are only guessed. In between nobody knows, and it stays as it was.
const DOUBT: u8 = 15;
const NEVER: u8 = 18;
/// A head has 32 signs, and so many of them may be wrong. If the frame was due and has begun, it comes from the network that's known, and then it may be five more.
const HARD: u32 = 5;
/// So many symbols has a frame with voice.
const LONG: u16 = 864;
/// No frame, and no kind known.
const NONE: u16 = u16::MAX;
const UNKNOWN: u8 = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Said {
    Nothing,
    /// A piece of voice is in `piece`.
    Voice,
    /// Now it's known whether everybody may hear it.
    Open(bool),
    /// Who's called is in `field`.
    Call,
    /// A frame without a voice, or the first one of somebody. What was known about the one before doesn't count any more.
    Over,
}

#[derive(Clone)]
pub struct Frames {
    /// The last 24 signs, and those of the head.
    last: u32,
    head: u32,
    /// Which symbol of its frame comes next, and whether everything is upside down.
    at: u16,
    down: bool,
    /// What kind of frame it is: with voice, 5 and 10. Only data, 7 and 12.
    pub kind: u8,
    /// Is it certain that it's a frame at all? Every fourth time chance alone makes a head that's only a little wrong. So the first one of a network has to be better, or the next has to say the same.
    pub sure: bool,
    /// So many heads were certain.
    pub heads: u8,
    /// Frames in a row whose beginning didn't come when it should. Each one counts once, or twice if there was nothing like it: after that nothing is heard. And for so many bytes more it may be that something
    /// was missing right before.
    pub doubts: u8,
    pub hole: u8,
    /// The network, and the 32 signs that say it.
    pub net: u16,
    code: u32,
    /// So many signs of a field aren't as they are when nothing is encrypted: in this half of it, and in the one before.
    wrong: u8,
    before: u8,
    /// The field between the voices of every other frame, 120 signs, the first one on top. It says who's called, and by whom.
    pub field: [u32; 4],
    pub piece: Piece,
}

#[inline(always)]
fn voices(kind: u8) -> bool {
    kind == 5 || kind == 10
}

impl Frames {
    pub const NEW: Frames = Frames { last: 0, head: 0, at: NONE, down: false, kind: UNKNOWN, sure: false, heads: 0, doubts: 0, hole: 0, net: 0, code: 0, wrong: 0, before: 0, field: [0; 4], piece: Piece::NEW };

    /// Is somebody heard?
    #[inline(always)]
    pub fn there(&self) -> bool {
        self.at != NONE
    }

    /// One symbol more.
    #[inline(never)]
    pub fn hear(&mut self, s: Sign) -> Said {
        self.last = self.last << 1 | s.below as u32;
        // How many of the 24 aren't like a beginning. Upside down it's all of them.
        let wrong = ones((self.last ^ BEGINS) & 0xFF_FFFF);
        if self.at == LONG {
            // The next one is due, whether its beginning can be read or not.
            (self.at, self.kind) = (0, 15 - self.kind);
        }
        if self.at == 23 {
            let wrong = if self.down { 24 - wrong } else { wrong };
            self.doubts += 1 + (wrong > 6 && self.hole == 0) as u8;
            if wrong <= 5 {
                self.doubts = 0;
            } else if self.doubts > 4 {
                self.at = NONE;
            }
        } else if wrong <= 1 || wrong >= 23 {
            if self.at == NONE || self.doubts > 0 || !voices(self.kind) {
                // It isn't where the next one was due, so it may be somebody else.
                (self.at, self.down, self.kind, self.doubts) = (24, wrong > 1, UNKNOWN, 0);
                return Said::Over;
            }
            if wrong & 1 == 0 {
                // All of them are right (0), or upside down (24). In the middle of a voice. Once in half an hour that's chance, so the beat stays. But most likely somebody stronger talks now, and nothing more is heard until the next one is due.
                self.doubts = 2;
            }
        }
        let at = self.at;
        if at == NONE {
            return Said::Nothing;
        }
        self.at += 1;
        if at % 36 == 35 {
            return Said::Nothing;
        }
        let (i, neg) = ((at - at / 36) as usize, s.below ^ self.down);
        if i < 56 {
            // The last 32 of these are the head.
            self.head = self.head << 1 | neg as u32;
            return if i == 55 { self.named() } else { Said::Nothing };
        }
        // Nine pieces, 92 symbols from one to the next. But the first one is 20 earlier than that, and the last one 4.
        let k = if i < 128 { i - 56 } else if i < 768 { (i - 36) % 92 } else { i - 768 };
        if k >= HEARD {
            // Twenty signs of the field are between two pieces.
            let n = (i - 128) / 92 * 20 + k - HEARD;
            if n >= 120 {
                return Said::Nothing;
            }
            let bit = 1 << (31 - n % 32);
            if self.kind == 5 {
                let f = to(&mut self.field, n / 32);
                *f = if neg { *f | bit } else { *f & !bit };
                return if n == 119 { Said::Call } else { Said::Nothing };
            }
            if n % 60 == 0 {
                (self.before, self.wrong) = (self.wrong, 0);
            }
            self.wrong += (neg != (of(&CLEAR, n / 32) & bit != 0)) as u8;
            let clear = self.wrong.max(self.before) <= DOUBT;
            // Noise says that it isn't, too. So for that the beginning of this frame must have been heard.
            return if n == 119 && (clear || self.wrong.min(self.before) >= NEVER && self.doubts == 0) { Said::Open(clear) } else { Said::Nothing };
        }
        {
            *to(&mut self.piece.neg, k) = neg;
            *to(&mut self.piece.sure, k) = s.sure;
            *to(&mut self.piece.reach, k) = s.reach;
            if k == HEARD - 1 {
                return Said::Voice;
            }
        }
        Said::Nothing
    }

    /// The head is complete: the kind and the network that fit best. The one that's known comes first, and then all others there could be, always only one bit from the last. Two heads differ in six signs at
    /// least, so if only two are wrong no other one can be better. To compare all of them takes 15 milliseconds, and the voice would have to wait for that. So only the known one counts if the beginning didn't
    /// come, or if something was missing just now.
    #[inline(never)]
    fn named(&mut self) -> Said {
        // If something was missing right before, some of the signs are only guessed, and by chance they can make it another kind.
        let due = self.sure && self.doubts | self.hole == 0 && voices(self.kind);
        let (mut best, mut kind, mut found, mut code) = (2 * HARD, UNKNOWN, 0, 0);
        let (mut more, mut word, mut net, mut i) = (if due { 0 } else { HARD }, self.head ^ self.code, self.net, 0u32);
        loop {
            let mut k = 0;
            while k < 7 {
                let wrong = ones(word ^ of(&KIND, k)) + more;
                if wrong < best {
                    (best, kind, found, code) = (wrong, (KINDS >> (4 * k) & 15) as u8, net, word);
                }
                k += 1;
            }
            i += 1;
            if best <= HARD + 2 || self.doubts | self.hole > 0 || i == 4_096 {
                break;
            }
            more = HARD;
            let b = i.trailing_zeros();
            net ^= 1 << b;
            word ^= of(&NET, b as usize);
        }
        let same = found == self.net;
        if kind == UNKNOWN || self.doubts > 0 && !same {
            // If its beginning didn't come, it's the network from before or none at all. A voice that was due goes on all the same.
            if !voices(self.kind) {
                self.at = NONE;
            }
            return Said::Nothing;
        }
        self.sure = same || best <= HARD + 2;
        (self.kind, self.net, self.code) = (kind, found, code ^ self.head);
        self.heads = self.heads.wrapping_add(self.sure as u8);
        if !voices(kind) {
            // The very first frame says how it's encrypted, too. But only in a way that a signal that stands still has as well, so nobody relies on it.
            self.at = NONE;
        } else if same {
            return Said::Nothing;
        }
        Said::Over
    }
}

/// How many bits are set. The processor has no order for it.
#[inline(never)]
pub fn ones(v: u32) -> u32 {
    let v = v - (v >> 1 & 0x5555_5555);
    let v = (v & 0x3333_3333) + (v >> 2 & 0x3333_3333);
    ((v + (v >> 4) & 0x0F0F_0F0F).wrapping_mul(0x0101_0101)) >> 24
}
