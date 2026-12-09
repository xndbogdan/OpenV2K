//! Every body's handle for the whole run, as retail's one table hands them out
//! ([MULTIPLAYER.md](../../../docs/re/MULTIPLAYER.md), "Session tick, handles
//! and queues").
//!
//! Retail keeps a single handle table from start-up to exit. A birth
//! (`FUN_004104B0` with no handle) takes the next free entry of the local
//! slot's block (`004F7378`, 1 outside a session) before the type's
//! constructor runs; a death returns it to the tail of the free list when the
//! sweep frees the body (`FUN_004149F0`). A block's fresh entries go out from
//! 255 down, then the returned ones in the order they came back. The menu's
//! first open spawns two bodies that live for the whole run (`FUN_0042B230`:
//! the flag camera's anchor, then Klaus), so a world's first body is 253.
//!
//! The port rebuilds its entity list for each world, so the table lives
//! here, outside it: a manager records its births and removals while it is
//! built, and replays them when it takes the table over.

use std::collections::HashMap;

use crate::network::handles::HandleTable;
use crate::network::slots::SLOTS;

/// The menu pair's stand-in ids: the port has no such bodies (it draws the
/// menu's flag and Klaus outside the entity list), and its ids count up from 1.
const MENU_BODIES: [u32; 2] = [u32::MAX, u32::MAX - 1];

/// `004F7378` outside a session (`FUN_0046BC60`, `FUN_0046BFC0`).
const SINGLE_PLAY_SLOT: u8 = 1;

/// The handle's entry: its slot test in `FUN_00412DA0` reads these bits.
pub const fn handle_entry(handle: u32) -> u32 {
    (handle >> 16) & 0x3FF
}

#[derive(Clone, Debug)]
pub struct BodySlots {
    table: HandleTable,
    /// `004F7378`.
    local: u8,
    handles: HashMap<u32, u32>,
}

impl BodySlots {
    /// Start-up: the network module's open gives the table nine blocks of
    /// 256 (`FUN_00438880`), the local slot is 1 (`FUN_0046BC60`), and the
    /// menu's first open births its two bodies.
    pub fn start() -> Self {
        let mut slots = Self {
            table: HandleTable::new(SLOTS, 0x100),
            local: SINGLE_PLAY_SLOT,
            handles: HashMap::new(),
        };
        for id in MENU_BODIES {
            slots.birth(id);
        }
        slots
    }

    /// `FUN_004104B0` with no handle: `FUN_0043A290` under the local slot.
    fn birth(&mut self, id: u32) {
        if let Some(handle) = self.table.allocate(self.local, id) {
            self.handles.insert(id, handle);
        }
    }

    /// `FUN_004104B0` with a peer's handle: `FUN_0043A3C0` takes that entry
    /// out of the peer's block, leaving the local block alone.
    fn peer_birth(&mut self, id: u32, handle: u32) {
        if self.table.register(handle, id) {
            self.handles.insert(id, handle);
        }
    }

    /// `FUN_004149F0` -> `FUN_0043A600`.
    fn release(&mut self, id: u32) -> Option<u32> {
        let handle = self.handles.remove(&id)?;
        self.table.free(handle);
        Some(handle)
    }

    pub fn handle(&self, id: u32) -> Option<u32> {
        self.handles.get(&id).copied()
    }

    /// `FUN_00410BB0`: every live body, in list order (the menu pair first,
    /// as the oldest), gives its handle back and takes a new one under the
    /// local slot. It runs once the slot is known: on hosting
    /// (`FUN_0043CD50`), on a client's wait row (`FUN_0043D210`), and after
    /// a session closes (`FUN_0042CED0`, `FUN_0044FEB0`).
    pub fn rehandle(&mut self, local: u8, world: impl IntoIterator<Item = u32>) {
        self.local = local;
        for id in MENU_BODIES.into_iter().chain(world) {
            let _ = self.release(id);
            self.birth(id);
        }
    }
}

/// `FUN_0046BFC0` leaves the local slot at 1, and `FUN_00410BB0` follows.
pub const SESSION_CLOSED_SLOT: u8 = SINGLE_PLAY_SLOT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotOp {
    Birth(u32),
    PeerBirth(u32, u32),
    Release(u32),
}

/// A manager's link to the table: its births and removals in order, kept
/// until it takes the table over.
#[derive(Clone, Debug, Default)]
pub(crate) struct ManagerSlots {
    slots: Option<BodySlots>,
    log: Vec<SlotOp>,
    /// The next birth is a peer's body, which carries its own handle.
    peer_birth_next: bool,
    /// Handles freed since the network game last read them; kept only once
    /// it has asked.
    released: Option<Vec<u32>>,
}

impl ManagerSlots {
    fn apply(&mut self, op: SlotOp) {
        match self.slots.as_mut() {
            Some(slots) => match op {
                SlotOp::Birth(id) => slots.birth(id),
                SlotOp::PeerBirth(id, handle) => slots.peer_birth(id, handle),
                SlotOp::Release(id) => {
                    if let (Some(handle), Some(released)) = (slots.release(id), &mut self.released)
                    {
                        released.push(handle);
                    }
                }
            },
            None => self.log.push(op),
        }
    }

    pub(crate) fn birth(&mut self, id: u32) {
        if std::mem::take(&mut self.peer_birth_next) {
            return;
        }
        self.apply(SlotOp::Birth(id));
    }

    pub(crate) fn expect_peer_birth(&mut self, expected: bool) {
        self.peer_birth_next = expected;
    }

    pub(crate) fn peer_birth(&mut self, id: u32, handle: u32) {
        self.apply(SlotOp::PeerBirth(id, handle));
    }

    pub(crate) fn release(&mut self, id: u32) {
        self.apply(SlotOp::Release(id));
    }

    pub(crate) fn handle(&self, id: u32) -> Option<u32> {
        self.slots.as_ref()?.handle(id)
    }

    pub(crate) fn adopt(&mut self, slots: BodySlots) {
        self.slots = Some(slots);
        for op in std::mem::take(&mut self.log) {
            self.apply(op);
        }
    }

    /// The handles freed since the last call, in the order they were freed
    /// (`FUN_00414990`'s list order); the first call starts the record.
    pub(crate) fn take_released(&mut self) -> Vec<u32> {
        std::mem::take(self.released.get_or_insert_with(Vec::new))
    }

    pub(crate) fn take(&mut self) -> Option<BodySlots> {
        self.slots.take()
    }

    pub(crate) fn slots(&self) -> Option<&BodySlots> {
        self.slots.as_ref()
    }

    pub(crate) fn slots_mut(&mut self) -> Option<&mut BodySlots> {
        self.slots.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(slots: &BodySlots, ids: impl IntoIterator<Item = u32>) -> Vec<u32> {
        ids.into_iter()
            .map(|id| handle_entry(slots.handle(id).unwrap()))
            .collect()
    }

    /// Lab: the menu pair holds 255 and 254 with serial 1 for the whole run.
    #[test]
    fn start_up_gives_the_menu_pair_255_and_254() {
        let slots = BodySlots::start();
        assert_eq!(slots.handle(MENU_BODIES[0]), Some(0x04FF_0001));
        assert_eq!(slots.handle(MENU_BODIES[1]), Some(0x04FE_0001));
    }

    /// Fresh entries go first; returned ones follow in the order they came
    /// back, each a generation on.
    #[test]
    fn returned_entries_follow_the_fresh_ones_in_return_order() {
        let mut slots = ManagerSlots::default();
        for id in 1..=3 {
            slots.birth(id);
        }
        slots.release(2);
        slots.release(1);
        slots.adopt(BodySlots::start());
        let table = slots.slots().unwrap();
        assert_eq!(entries(table, [3]), [251]);
        for id in 4..=254 {
            slots.birth(id);
        }
        let table = slots.slots().unwrap();
        assert_eq!(entries(table, [4, 253]), [250, 1]);
        assert_eq!(table.handle(254), Some(0x04FC_0002));
        slots.birth(255);
        assert_eq!(slots.handle(255), Some(0x04FD_0002));
    }

    /// A peer's body sits in its peer's block: the local births go on as
    /// if it were not there.
    #[test]
    fn a_peer_birth_takes_no_local_entry() {
        let mut slots = ManagerSlots::default();
        slots.adopt(BodySlots::start());
        slots.expect_peer_birth(true);
        slots.birth(1);
        slots.peer_birth(1, 0x08FF_0001);
        slots.birth(2);
        assert_eq!(slots.handle(1), Some(0x08FF_0001));
        assert_eq!(slots.handle(2), Some(0x04FD_0001));
    }

    /// The network game reads the handles freed since it last asked, in the
    /// order freed; none before its first ask.
    #[test]
    fn freed_handles_are_kept_once_asked() {
        let mut slots = ManagerSlots::default();
        slots.adopt(BodySlots::start());
        for id in 1..=3 {
            slots.birth(id);
        }
        slots.release(1);
        assert!(slots.take_released().is_empty());
        slots.release(3);
        slots.release(2);
        assert_eq!(slots.take_released(), [0x04FB_0001, 0x04FC_0001]);
    }

    /// `FUN_00410BB0` on hosting: the pair gives 255 and 254 back to the
    /// tail of block 1 and takes the next two fresh entries.
    #[test]
    fn hosting_moves_the_menu_pair_to_the_next_fresh_entries() {
        let mut slots = BodySlots::start();
        slots.rehandle(1, []);
        assert_eq!(entries(&slots, MENU_BODIES), [253, 252]);
        slots.rehandle(2, []);
        assert_eq!(slots.handle(MENU_BODIES[0]), Some(0x08FF_0001));
        slots.rehandle(SESSION_CLOSED_SLOT, []);
        assert_eq!(entries(&slots, MENU_BODIES), [251, 250]);
    }
}
