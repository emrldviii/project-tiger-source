// SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
// SPDX-License-Identifier: GPL-2.0-or-later

//! Who holds which entity slots of a shared instance, and the handover of the ones a member leaves behind (udt 23 to 26,
//! notes/d1-live-captures-2026-11-05.md, "Entity-slot handover").
//!
//! A game that leaves an area gives up what it ran there (25 `abandon_entity_slots`). The host names the game that carries
//! on with it (23): that one takes over what it has a copy of and asks to purge the rest (26), which the host then tells
//! everybody (24).
//!
//! The enemies themselves are named earlier, with the area: udt 32 `abdicate_authority` {u8 area, slot set at +4} lists all that
//! the game ran there and lets go of (56578 0xB5A680), and 25 only what is left over. A game links what it runs to the squads
//! as it is granted an area (0x2A1440, 0x1BF900), so a claim comes before the grant. A member who leaves the instance says
//! nothing: the others keep what they had from him, nobody runs it, and a slot he fills anew when he comes back is taken for
//! the old thing in it.
//!
//! The byte in a 23 and a 24 is the instance's replication epoch, not a counter of the connection: the join result starts
//! it, and udt 42 is `advance_replication_epoch`. Two games compare it on every packet they send each other and drop the
//! packet when it differs (56578 0xB62E58), so every member has to go through every step: who has nothing to do gets a 23
//! with no slots. A step that is not the next one ends the game (0xB51C9B, 0xB5366D).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use crate::entity::{EntitySlotMask, ENTITY_INDEX_COUNT, ENTITY_MASK_BYTES};

/// One step of the epoch, for one member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotOrder {
    /// udt 23: carry on with what is in these slots.
    Claim { epoch: u8, slots: EntitySlotMask },
    /// udt 24: nothing is left in these slots.
    Purge { epoch: u8, slots: EntitySlotMask },
}

impl SlotOrder {
    /// The message's udt and struct image, as the live hosts filled them.
    pub fn message(&self) -> (u32, Vec<u8>) {
        match self {
            Self::Claim { epoch, slots } => {
                let mut b = vec![0u8; 0x608];
                b[0] = *epoch;
                b[4..4 + ENTITY_MASK_BYTES].copy_from_slice(&slots.to_struct_bytes());
                b[0x604] = 4;
                (23, b)
            }
            Self::Purge { epoch, slots } => {
                let mut b = vec![0u8; 0x604];
                (b[0], b[1]) = (4, *epoch);
                b[4..4 + ENTITY_MASK_BYTES].copy_from_slice(&slots.to_struct_bytes());
                (24, b)
            }
        }
    }
}

/// The slot set of a udt 25 or 26.
pub fn slots_of(image: &[u8]) -> Option<EntitySlotMask> {
    EntitySlotMask::from_struct_bytes(image.get(4..4 + ENTITY_MASK_BYTES)?)
}

#[derive(Debug, Clone, Default)]
struct Holder {
    slots: EntitySlotMask,
    /// Steps this member's connection has not sent yet.
    orders: VecDeque<SlotOrder>,
}

/// How long after a game let go of an area (udt 32) its player may still be reported in it. He is there for good if he is for
/// longer: a game also lets go of an area as a film in it ends, and gets it again.
const WALKS_OUT: Duration = Duration::from_secs(10);

/// What a game let go of in an area and nobody carries on with yet.
#[derive(Debug, Clone)]
struct LeftBehind {
    from: usize,
    slots: EntitySlotMask,
    since: Instant,
    /// Its player is out of the area.
    gone: bool,
}

/// One shared instance's slots, by membership slot.
#[derive(Debug, Clone, Default)]
pub struct SlotLedger {
    epoch: u8,
    holders: BTreeMap<usize, Holder>,
    /// By area and who let go of it: two may walk out of one area, one after the other.
    left_behind: BTreeMap<(usize, usize), LeftBehind>,
}

impl SlotLedger {
    fn free(&self, index: usize) -> bool {
        !self.holders.values().any(|h| h.slots.get(index))
    }

    /// `member` joins: the epoch it starts at and its slots, `range` with others in place of those another member has.
    pub fn join(&mut self, member: usize, range: std::ops::Range<usize>) -> (u8, EntitySlotMask) {
        self.holders.remove(&member);
        let mut slots = EntitySlotMask::empty();
        let others = (0..ENTITY_INDEX_COUNT).rev().filter(|i| !range.contains(i));
        for i in range.clone().chain(others).filter(|i| self.free(*i)).take(range.len()) {
            slots.set(i);
        }
        self.holders.insert(member, Holder { slots: slots.clone(), orders: VecDeque::new() });
        (self.epoch, slots)
    }

    /// `member` left the instance. `heir` carries on with all it had, if its games hand slots over at all.
    pub fn leave(&mut self, member: usize, heir: Option<usize>) {
        let Some(had) = self.holders.remove(&member) else { return };
        self.left_behind.retain(|_, l| l.from != member);
        if let Some(heir) = heir {
            self.claim(heir, &had.slots);
        }
    }

    /// udt 32: `from`'s game let go of `slots` in `area`. Its player is still in the area, as a rule.
    pub fn let_go(&mut self, from: usize, area: usize, slots: &EntitySlotMask, gone: bool, now: Instant) {
        if slots.count() > 0 {
            self.left_behind.insert((area, from), LeftBehind { from, slots: slots.clone(), since: now, gone });
        }
    }

    /// The areas `member` let go of and is out of now that it is in `area`. Back in one, it has everything there again.
    pub fn walked(&mut self, member: usize, area: usize, now: Instant) -> Vec<usize> {
        self.left_behind.retain(|(a, _), l| l.from != member || (*a != area && (l.gone || now.saturating_duration_since(l.since) < WALKS_OUT)));
        for l in self.left_behind.values_mut().filter(|l| l.from == member) {
            l.gone = true;
        }
        self.left_behind.iter().filter(|(_, l)| l.gone).map(|((a, _), _)| *a).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// `heir` is in `area`, whose last game let go of it: how much it carries on with.
    pub fn take_up(&mut self, area: usize, heir: usize) -> usize {
        let left: Vec<_> = self.left_behind.iter().filter(|((a, _), l)| *a == area && l.gone).map(|(k, _)| *k).collect();
        let mut n = 0;
        for k in left {
            let Some(l) = self.left_behind.remove(&k) else { continue };
            self.abandon(l.from, heir, &l.slots);
            n += l.slots.count();
        }
        n
    }

    /// Up to `count` more slots for `member`, from the end that no member's own range comes to.
    pub fn more(&mut self, member: usize, count: u32) -> EntitySlotMask {
        let mut grant = EntitySlotMask::empty();
        for i in (0..ENTITY_INDEX_COUNT).rev().filter(|i| self.free(*i)).take(count as usize) {
            grant.set(i);
        }
        if let Some(h) = self.holders.get_mut(&member) {
            h.slots.union_with(&grant);
        }
        grant
    }

    /// `member` gave slots back (udt 20).
    pub fn give_back(&mut self, member: usize, slots: &EntitySlotMask) {
        if let Some(h) = self.holders.get_mut(&member) {
            h.slots.subtract(slots);
        }
        self.empty(slots);
    }

    /// Whatever was left behind in `slots` is not there any more.
    fn empty(&mut self, slots: &EntitySlotMask) {
        self.left_behind.retain(|_, l| {
            l.slots.subtract(slots);
            l.slots.count() > 0
        });
    }

    fn step(&mut self, order: impl Fn(usize, u8) -> SlotOrder) {
        self.epoch = self.epoch.wrapping_add(1);
        for (member, h) in &mut self.holders {
            h.orders.push_back(order(*member, self.epoch));
        }
    }

    /// udt 25: `from` left `slots` behind and `heir` carries on with them; the leaver itself where nobody else is.
    pub fn abandon(&mut self, from: usize, heir: usize, slots: &EntitySlotMask) {
        if from != heir {
            self.give_back(from, slots);
        }
        self.claim(heir, slots);
    }

    fn claim(&mut self, heir: usize, slots: &EntitySlotMask) {
        if let Some(h) = self.holders.get_mut(&heir) {
            h.slots.union_with(slots);
        }
        self.step(|member, epoch| SlotOrder::Claim { epoch, slots: if member == heir { slots.clone() } else { EntitySlotMask::empty() } });
    }

    /// udt 26: nothing is left in `slots`. A game that has no world of the instance answers a 23 with no slots too; that is
    /// no step.
    pub fn purge(&mut self, slots: &EntitySlotMask) {
        if slots.count() == 0 {
            return;
        }
        for h in self.holders.values_mut() {
            h.slots.subtract(slots);
        }
        self.empty(slots);
        self.step(|_, epoch| SlotOrder::Purge { epoch, slots: slots.clone() });
    }

    /// Whether `member`'s connection has steps to send.
    pub fn due(&self, member: usize) -> bool {
        self.holders.get(&member).is_some_and(|h| !h.orders.is_empty())
    }

    /// The steps `member`'s connection has to send, in order.
    pub fn take(&mut self, member: usize) -> Vec<SlotOrder> {
        self.holders.get_mut(&member).map(|h| h.orders.drain(..).collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(slots: impl IntoIterator<Item = usize>) -> EntitySlotMask {
        let mut m = EntitySlotMask::empty();
        for i in slots {
            m.set(i);
        }
        m
    }

    #[test]
    fn every_member_goes_through_every_step() {
        let mut l = SlotLedger::default();
        assert_eq!(l.join(0, 0..500), (0, set(0..500)));
        assert_eq!(l.join(1, 500..1000), (0, set(500..1000)));
        l.abandon(0, 1, &set([3, 4, 5]));
        assert_eq!(l.take(0), [SlotOrder::Claim { epoch: 1, slots: set([]) }]);
        assert_eq!(l.take(1), [SlotOrder::Claim { epoch: 1, slots: set([3, 4, 5]) }]);
        l.purge(&set([]));
        assert!(l.take(0).is_empty(), "no slots: no step");
        l.purge(&set([5]));
        // A third comes in between: it starts where the others are and gets nothing older.
        assert_eq!(l.join(2, 1000..1500).0, 2);
        l.abandon(1, 1, &set([501]));
        for member in [0, 1] {
            let orders = l.take(member);
            assert_eq!(orders[0], SlotOrder::Purge { epoch: 2, slots: set([5]) });
            assert_eq!(orders[1], SlotOrder::Claim { epoch: 3, slots: if member == 1 { set([501]) } else { set([]) } });
            assert_eq!(orders.len(), 2);
        }
        assert_eq!(l.take(2), [SlotOrder::Claim { epoch: 3, slots: set([]) }]);
    }

    #[test]
    fn no_slot_is_ever_two_members() {
        let mut l = SlotLedger::default();
        l.join(0, 0..500);
        l.join(1, 500..1000);
        l.abandon(0, 1, &set([3, 4, 5]));
        l.purge(&set([5]));
        l.leave(0, None);
        let last = ENTITY_INDEX_COUNT - 1;
        assert_eq!(l.join(0, 0..500).1, set((0..3).chain(5..500).chain([last - 1, last])), "3 and 4 are still the other's");
        l.give_back(1, &set([3]));
        assert_eq!(l.more(0, 2), set([last - 3, last - 2]));
        assert_eq!(l.more(1, 1), set([last - 4]));
        l.leave(0, None);
        assert_eq!(l.join(0, 0..500).1, set((0..4).chain(5..500).chain([last])));
    }

    #[test]
    fn what_a_leaver_had_is_nobodys_until_it_is_gone() {
        let mut l = SlotLedger::default();
        l.join(0, 0..500);
        l.join(1, 500..1000);
        l.leave(0, Some(1));
        assert_eq!(l.take(1), [SlotOrder::Claim { epoch: 1, slots: set(0..500) }]);
        let (epoch, slots) = l.join(0, 0..500);
        assert_eq!((epoch, slots), (1, set(ENTITY_INDEX_COUNT - 500..ENTITY_INDEX_COUNT)), "the other's game still has things in its old ones");
        l.purge(&set(10..500)); // all but ten enemies
        assert_eq!(l.take(0), l.take(1));
        l.leave(0, Some(1));
        l.purge(&set(ENTITY_INDEX_COUNT - 500..ENTITY_INDEX_COUNT));
        assert_eq!(l.join(0, 0..500).1, set((10..500).chain(ENTITY_INDEX_COUNT - 10..ENTITY_INDEX_COUNT)));
    }

    #[test]
    fn what_a_game_lets_go_of_waits_for_the_next_one_there() {
        let now = Instant::now();
        let later = |s| now + Duration::from_secs(s);
        let mut l = SlotLedger::default();
        l.join(0, 0..500);
        l.join(1, 500..1000);
        l.let_go(0, 7, &set([1, 2, 3]), false, now);
        l.let_go(0, 7, &set([]), false, now);
        assert!(!l.due(0) && !l.due(1), "its player is still there");
        assert_eq!(l.walked(1, 7, now), [0; 0]);
        assert_eq!(l.walked(0, 13, later(1)), [7]);
        l.give_back(0, &set([2]));
        assert_eq!(l.take_up(7, 1), 2);
        assert_eq!(l.take(1), [SlotOrder::Claim { epoch: 1, slots: set([1, 3]) }]);
        assert_eq!((l.take_up(7, 1), l.take(1).len(), l.take(0).len()), (0, 0, 1), "once");
        // Nobody came: the one who left has it again.
        l.let_go(1, 7, &set([1]), false, later(2));
        assert_eq!(l.walked(1, 13, later(3)), [7]);
        assert_eq!(l.walked(1, 13, later(60)), [7], "as long as it takes");
        assert_eq!(l.walked(1, 7, later(61)), [0; 0]);
        // A film ended and the game got the area again: its player walks on much later.
        l.let_go(1, 7, &set([1]), false, later(70));
        assert_eq!(l.walked(1, 13, later(100)), [0; 0]);
        l.let_go(1, 13, &set([1]), true, later(101));
        l.purge(&set([1]));
        assert_eq!(l.take_up(13, 0), 0, "nothing is left of it");
    }

    #[test]
    fn two_who_walk_out_of_one_area_leave_both_their_parts() {
        let now = Instant::now();
        let mut l = SlotLedger::default();
        l.join(0, 0..500);
        l.join(1, 500..1000);
        l.join(2, 1000..1500);
        l.let_go(0, 7, &set([1, 2]), false, now);
        l.let_go(1, 7, &set([501]), false, now);
        assert_eq!(l.walked(0, 13, now), [7]);
        assert_eq!(l.take_up(7, 2), 2, "the second one's player is still there");
        assert_eq!(l.walked(1, 13, now), [7]);
        assert_eq!(l.take_up(7, 2), 1);
    }

    #[test]
    fn the_epoch_goes_round_and_the_images_are_the_live_ones() {
        let mut l = SlotLedger::default();
        l.join(0, 0..500);
        for _ in 0..256 {
            l.abandon(0, 0, &set([8]));
        }
        let orders = l.take(0);
        assert_eq!((orders[254].message().1[0], orders[255].message().1[0]), (255, 0));
        let (udt, claim) = orders[0].message();
        assert_eq!((udt, claim.len(), claim[0], claim[4], claim[5], claim[0x604]), (23, 0x608, 1, 0, 1, 4));
        let (udt, purge) = SlotOrder::Purge { epoch: 9, slots: set([8]) }.message();
        assert_eq!((udt, purge.len(), purge[0], purge[1], purge[4], purge[5]), (24, 0x604, 4, 9, 0, 1));
        assert_eq!(slots_of(&purge), Some(set([8])));
    }
}
