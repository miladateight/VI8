//! Ownership of the two asynchronous Mesh high-water-mark readback buffers.
//! A closed but not submitted recording owns its destination just as firmly
//! as submitted GPU work. The same native recording can be used again by a
//! synchronous submission, so its ownership lasts through clear/release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Flight {
    queue: usize,
    fence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Free,
    Requested,
    Owned { recording: u64, flight: Option<Flight> },
    Retired(Flight),
}

pub(super) struct Slots {
    slots: [Slot; 2],
    next: usize,
}

impl Slots {
    pub(super) fn new() -> Self {
        Self { slots: [Slot::Requested, Slot::Free], next: 1 }
    }

    pub(super) fn claim(&mut self, recording: u64) -> Option<u8> {
        if self.slots.iter().any(|s| matches!(s, Slot::Owned { recording: owner, .. } if *owner == recording)) {
            return None;
        }
        let slot = self.slots.iter().position(|&s| s == Slot::Requested)?;
        self.slots[slot] = Slot::Owned { recording, flight: None };
        Some(slot as u8)
    }

    // Called behind the actual successful signal, under the submission lock.
    // A repeated native recording can only replace its own earlier receipt.
    pub(super) fn submitted(&mut self, slot: u8, recording: u64, queue: usize, fence: u64) {
        let Some(Slot::Owned { recording: owner, flight }) = self.slots.get_mut(slot as usize) else { return };
        if *owner == recording && fence != 0 && fence != u64::MAX {
            *flight = Some(Flight { queue, fence });
        }
    }

    // A recording that was abandoned never gets a fence. A submitted
    // recording can be retired before feedback has been consumed, but its
    // buffer cannot be reused until the exact queue's fence has completed.
    pub(super) fn release(&mut self, slot: u8, recording: u64) {
        let Some(state) = self.slots.get_mut(slot as usize) else { return };
        if let Slot::Owned { recording: owner, flight } = *state {
            if owner == recording {
                *state = flight.map_or(Slot::Free, Slot::Retired);
                self.request();
            }
        }
    }

    fn request(&mut self) {
        if self.slots.contains(&Slot::Requested) { return; }
        for i in [self.next, self.next ^ 1] {
            if self.slots[i] == Slot::Free {
                self.slots[i] = Slot::Requested;
                self.next = i ^ 1;
                return;
            }
        }
    }

    // The caller serializes polling with queue submission and holds the
    // slot mutex throughout consume(), including the CPU reads of mapped
    // memory. No recording can claim the destination while it is read.
    pub(super) fn poll(&mut self, completed: impl Fn(usize) -> u64, mut consume: impl FnMut(usize)) {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let flight = match *slot {
                Slot::Owned { flight: Some(flight), .. } | Slot::Retired(flight) => flight,
                _ => continue,
            };
            let done = completed(flight.queue);
            if done == u64::MAX || done < flight.fence { continue; }
            consume(i);
            *slot = match *slot {
                Slot::Owned { recording, .. } => Slot::Owned { recording, flight: None },
                _ => Slot::Free,
            };
        }
        self.request();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_recorded_but_unsent_copies_cannot_share_a_destination() {
        let mut s = Slots::new();
        assert_eq!(s.claim(10), Some(0));
        s.poll(|_| 100, |_| panic!("no submitted copy"));
        assert_eq!(s.claim(10), None);
        assert_eq!(s.claim(20), Some(1));
        s.poll(|_| 100, |_| panic!("no submitted copy"));
        assert_eq!(s.claim(30), None);
        s.release(0, 10);
        assert_eq!(s.claim(30), Some(0));
    }

    #[test]
    fn waits_for_actual_queue_and_rejects_device_removed() {
        let mut s = Slots::new();
        let slot=s.claim(10).unwrap();
        s.submitted(slot,10,1,57);
        s.release(slot,10);
        for compute in [0,56,u64::MAX] {
            s.poll(|q| if q==0 {999} else {compute}, |_| panic!("premature CPU read"));
        }
        let mut read=Vec::new();
        s.poll(|q| if q==1 {57} else {0}, |i| read.push(i));
        assert_eq!(read,vec![0]);
        s.poll(|_| 100, |_| panic!("consumed twice"));
    }

    #[test]
    fn consumed_copy_is_still_owned_until_recording_is_destroyed() {
        let mut s=Slots::new();
        let a=s.claim(10).unwrap();
        s.submitted(a,10,0,1);
        s.poll(|_|1, |i| assert_eq!(i,0));
        let b=s.claim(20).unwrap();
        assert_eq!(b,1);
        assert_eq!(s.claim(30),None);
        s.submitted(a,10,0,2); // repeated synchronous native list
        s.poll(|_|1, |_| panic!("new write not completed"));
        s.poll(|_|2, |i| assert_eq!(i,0));
        assert_eq!(s.claim(30),None);
        s.release(a,10);
        assert_eq!(s.claim(30),Some(0));
    }

    #[test]
    fn closing_and_releasing_wrong_recording_does_not_release_live_slot() {
        let mut s=Slots::new();
        let a=s.claim(10).unwrap();
        s.release(a,9);
        s.submitted(a,9,0,10);
        s.poll(|_|10, |_| panic!("wrong recording"));
        assert_eq!(s.claim(20),Some(1));
        assert_eq!(s.claim(30),None);
        s.release(a,10);
        assert_eq!(s.claim(30),Some(0));
    }

    #[test]
    fn retiring_pending_copy_keeps_it_until_consumed() {
        let mut s=Slots::new();
        let a=s.claim(10).unwrap();
        s.submitted(a,10,0,10);
        s.release(a,10);
        assert_eq!(s.claim(20),Some(1));
        s.poll(|_|9, |_| panic!("premature"));
        assert_eq!(s.claim(30),None);
        s.poll(|_|10, |i| assert_eq!(i,0));
        assert_eq!(s.claim(30),Some(0));
    }

    #[test]
    fn duplicate_list_receipt_preserves_last_signal() {
        let mut s=Slots::new();
        let a=s.claim(10).unwrap();
        s.submitted(a,10,0,9);
        s.submitted(a,10,0,9);
        s.submitted(a,10,1,11);
        s.release(a,10);
        s.poll(|q| if q==0 {100} else {10}, |_| panic!("old fence"));
        s.poll(|q| if q==0 {100} else {11}, |i| assert_eq!(i,0));
    }
}
