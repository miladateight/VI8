//! Where a cash machine keeps the amount being chosen (issue #12). Its arrows move it by one each press, and by more
//! only held for long: for a wheel notch of 100 the amount is set to just short of it, and one press does the last step.
//! The game then shows and limits it as after any press. Only the amount on the screen is set, never money.

use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use crate::native_input::{copy, rd_u32, rd_u64};

/// The title's block for its scripts, and its size (recorded: 13 MiB).
const BLOCK: u64 = 0x0abc_e178;
const BLOCK_SIZE: u64 = 0x0abc_e1b0;
/// The amount is this far into its record, which begins with where the page's own things are.
const AMOUNT: usize = 0x20;
const RECORD: usize = 0x30;
const PAGE: usize = 0x40;
/// Not found, it is looked for again after this.
const AGAIN: Duration = Duration::from_millis(500);

/// The amount and the most it can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amount {
    pub now: i32,
    pub most: i32,
}

fn int(b: &[u8], at: usize) -> i32 {
    rd_u32(b, at) as i32
}

/// What `record` holds with the things of its page in `page`, if it all adds up: the cash and what more fits in the
/// pocket are that limit, the account's money and what more fits there are the other. And what the page shows.
fn read(record: &[u8], page: &[u8]) -> Option<(Amount, i32)> {
    let [cash, pocket, money, account] = [0x08, 0x0c, 0x10, 0x14].map(|at| int(record, at));
    let shows = match int(record, 0x1c) {
        // Deposit, withdraw.
        2 => 0x38,
        4 => 0x30,
        _ => return None,
    };
    let (now, most) = (int(record, AMOUNT), int(record, AMOUNT + 8));
    let adds_up = |has: i32, more: i32, limit: i32| {
        has >= 0 && more >= 0 && limit > 0 && has.checked_add(more) == Some(limit)
    };
    (adds_up(cash, pocket, int(page, 0x2c))
        && adds_up(money, account, int(page, 0x34))
        && most > 0
        && (0..=most).contains(&now))
    .then(|| (Amount { now, most }, int(page, shows)))
}

fn read_at(at: u64) -> Option<(Amount, i32)> {
    let record = copy(at, RECORD)?;
    read(&record, &copy(rd_u64(&record, 0), PAGE)?)
}

/// The record in `block`, which is at `from`, of the machine that shows `shown`. Two that could be it are none: one
/// may be left from before.
fn find(block: &[u8], from: u64, shown: i32) -> Option<u64> {
    let mut found = None;
    for at in (0..block.len().saturating_sub(RECORD)).step_by(8) {
        if int(block, at + AMOUNT) != shown {
            continue;
        }
        let page = rd_u64(block, at).wrapping_sub(from);
        let Some(page) = usize::try_from(page)
            .ok()
            .and_then(|p| block.get(p..p.checked_add(PAGE)?))
        else {
            continue;
        };
        if read(&block[at..at + RECORD], page).is_some_and(|r| r.1 == shown)
            && found.replace(from + at as u64).is_some()
        {
            return None;
        }
    }
    found
}

#[derive(Default)]
pub struct Place {
    at: Option<u64>,
    looked: Option<Instant>,
}

impl Place {
    pub const fn new() -> Self {
        Self {
            at: None,
            looked: None,
        }
    }

    /// The amount of the machine that shows `shown`.
    pub fn look(&mut self, base: usize, shown: i32, now: Instant) -> Option<Amount> {
        if let Some(amount) = self.amount() {
            return Some(amount);
        }
        if base == 0
            || self
                .looked
                .is_some_and(|t| now.saturating_duration_since(t) < AGAIN)
        {
            return None;
        }
        self.looked = Some(now);
        let from = rd_u64(&copy(base as u64 + BLOCK, 8)?, 0);
        let size = usize::try_from(rd_u64(&copy(base as u64 + BLOCK_SIZE, 8)?, 0)).ok()?;
        if from == 0 || !(1 << 20..=64 << 20).contains(&size) {
            return None;
        }
        self.at = find(&copy(from, size)?, from, shown);
        tracing::info!(
            found = self.at.is_some(),
            "native input: a cash machine's amount"
        );
        self.amount()
    }

    pub fn amount(&mut self) -> Option<Amount> {
        let amount = self.at.and_then(read_at).map(|r| r.0);
        if amount.is_none() {
            self.at = None;
        }
        amount
    }

    /// Moves the amount by `by`, within what it can be. Not if the game changed it meanwhile.
    pub fn add(&mut self, by: i32) -> bool {
        let (Some(amount), Some(at)) = (self.amount(), self.at) else {
            return false;
        };
        let to = amount.now.saturating_add(by).clamp(0, amount.most);
        // SAFETY: just read there and all of it added up; the block is the scripts' for as long as the title runs.
        let place = unsafe { &*((at + AMOUNT as u64) as *const AtomicI32) };
        place
            .compare_exchange(amount.now, to, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: u64 = 0x2_8324_0000;

    fn put(block: &mut [u8], at: usize, ints: &[i32]) {
        for (n, v) in ints.iter().enumerate() {
            block[at + n * 4..at + n * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    /// As recorded: a deposit of 128 of 503.
    fn block(at: usize, page: usize) -> Vec<u8> {
        let mut b = vec![0; 0x1000];
        b[at..at + 8].copy_from_slice(&(FROM + page as u64).to_le_bytes());
        put(
            &mut b,
            at + 8,
            &[503, 19_497, 2651, 97_349, 114_948, 2, 128, 0, 503],
        );
        put(&mut b, page + 0x2c, &[20_000, 0, 100_000, 128, 32_767]);
        b
    }

    #[test]
    fn the_record_is_found_by_what_adds_up() {
        let b = block(0x200, 0x800);
        assert_eq!(find(&b, FROM, 128), Some(FROM + 0x200));
        assert_eq!(
            read(&b[0x200..0x230], &b[0x800..0x840]),
            Some((
                Amount {
                    now: 128,
                    most: 503
                },
                128
            ))
        );
        assert_eq!(find(&b, FROM, 127), None, "another amount shows");
        let mut off = b.clone();
        put(&mut off, 0x208, &[504]);
        assert_eq!(find(&off, FROM, 128), None, "it does not add up");
        let mut two = b.clone();
        two.copy_within(0x200..0x230, 0x400);
        assert_eq!(find(&two, FROM, 128), None, "one is left from before");
    }

    #[test]
    fn a_withdrawal_shows_its_own_amount() {
        let mut b = block(0x200, 0x800);
        put(
            &mut b,
            0x208,
            &[0, 20_000, 3154, 96_846, 114_946, 4, 229, 0, 3154],
        );
        put(&mut b, 0x82c, &[20_000, 229, 100_000, 0]);
        assert_eq!(find(&b, FROM, 229), Some(FROM + 0x200));
    }
}
