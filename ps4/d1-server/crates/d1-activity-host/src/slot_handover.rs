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
//! What a game let go of it never takes up again by itself, not even as it gets the area back: only a claim does that (0xB51D60;
//! its other caller is a single object's request). Until then an enemy stands still and nothing hurts it. So every list of a 32 is
//! answered, before the area is granted to anybody: with a claim for the next one there, or for the leaver himself where nobody is.
//! A game takes a claim in the world its player is in (0xBA2BD0) and asks to purge what it is told of another: what he left behind
//! a public area's door is gone and comes anew, and in a mission his game keeps it going while he is away.
//!
//! An area passes from one game to another in this order: it is taken away from the one, that one lists what it had (32, also with
//! nothing), the other one claims it and only then gets the area. Two games with the area at once each make its enemies.
//!
//! The byte in a 23 and a 24 is the instance's replication epoch, not a counter of the connection: the join result starts
//! it, and udt 42 is `advance_replication_epoch`. Two games compare it on every packet they send each other and drop the
//! packet when it differs (56578 0xB62E58), so every member has to go through every step: who has nothing to do gets a 23
//! with no slots. A step that is not the next one ends the game (0xB51C9B, 0xB5366D).

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use crate::entity::{EntitySlotMask, ENTITY_INDEX_COUNT, ENTITY_MASK_BYTES};
use crate::shared_scripts::GIVE_BACK;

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

/// How long after a game let go of an area (udt 32) with its player still reported there it is told to carry on: just before it
/// gets the area back ([`GIVE_BACK`]). As a rule he is reported out of it before.
const STAYS: Duration = Duration::from_millis(250);

/// How long the next one in an area waits for the last one's game to let go of it.
const LETS_GO: Duration = Duration::from_secs(1);

/// The one whose game lets go of an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetsGo {
    /// It has the area, and its player is still reported there.
    Leaving,
    /// It has the area; its player is out of it and nobody is there.
    Away,
    /// Another game has the area.
    Guest,
}

/// `heir` waits for an area until `from`'s game let go of it.
#[derive(Debug, Clone)]
struct Wait {
    heir: usize,
    from: usize,
    until: Instant,
}

/// One shared instance's slots, by membership slot.
#[derive(Debug, Clone, Default)]
pub struct SlotLedger {
    epoch: u8,
    holders: BTreeMap<usize, Holder>,
    /// By area and member: what his game just let go of (udt 32), and when. Two may walk out of one area, one after the other.
    let_go: BTreeMap<(usize, usize), (EntitySlotMask, Instant)>,
    /// By area and member: what his game was told to carry on with though it had let go of it.
    kept: BTreeMap<(usize, usize), EntitySlotMask>,
    /// By area and member: when his game last let go of it.
    last: BTreeMap<(usize, usize), Instant>,
    /// By area.
    waits: BTreeMap<usize, Wait>,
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

    /// `member` left the instance. What it had in an area is for the one `owner` names, who has that area now, and the rest for
    /// `heir`; for nobody, if its games hand no slots over at all.
    pub fn leave(&mut self, member: usize, heir: Option<usize>, owner: impl Fn(usize) -> Option<usize>) {
        let Some(mut had) = self.holders.remove(&member) else { return };
        let mut theirs: BTreeMap<usize, EntitySlotMask> = BTreeMap::new();
        let let_go = std::mem::take(&mut self.let_go).into_iter().map(|(k, (slots, since))| (k, slots, Some(since)));
        let kept = std::mem::take(&mut self.kept).into_iter().map(|(k, slots)| (k, slots, None));
        for (k, slots, since) in let_go.chain(kept).collect::<Vec<_>>() {
            match since {
                _ if k.1 == member => theirs.entry(k.0).or_default().union_with(&slots),
                Some(since) => _ = self.let_go.insert(k, (slots, since)),
                None => _ = self.kept.insert(k, slots),
            }
        }
        self.last.retain(|(_, m), _| *m != member);
        self.waits.retain(|_, w| w.from != member);
        // Who waited is gone: the one who has the area now does.
        self.waits.retain(|area, w| {
            w.heir = if w.heir == member { owner(*area).unwrap_or(member) } else { w.heir };
            w.heir != member
        });
        let Some(heir) = heir else { return };
        for (area, slots) in theirs {
            had.slots.subtract(&slots);
            let next = owner(area).unwrap_or(heir);
            self.claim(next, &slots);
            self.kept.entry((area, next)).or_default().union_with(&slots);
        }
        self.claim(heir, &had.slots);
    }

    /// udt 32: `from`'s game let go of `slots` in `area`.
    pub fn let_go(&mut self, from: usize, area: usize, slots: &EntitySlotMask, who: LetsGo, now: Instant) {
        self.last.insert((area, from), now);
        self.kept.remove(&(area, from));
        let heir = self.waits.get(&area).filter(|w| w.from == from).map(|w| w.heir);
        if heir.is_some() {
            self.waits.remove(&area);
        }
        if slots.count() == 0 {
            return;
        }
        match (heir, who) {
            (Some(heir), _) => self.hand_on(area, from, heir, slots),
            (None, LetsGo::Leaving) => {
                self.let_go.insert((area, from), (slots.clone(), now));
            }
            (None, LetsGo::Away) => self.hand_on(area, from, from, slots),
            // Too late: the other game has its own already.
            (None, LetsGo::Guest) => self.purge(slots),
        }
    }

    /// `heir`'s game is told to carry on in `area` with `slots`, which `from`'s let go of. Until it lets go of the area itself, it is
    /// known what it has there.
    fn hand_on(&mut self, area: usize, from: usize, heir: usize, slots: &EntitySlotMask) {
        self.abandon(from, heir, slots);
        self.kept.entry((area, heir)).or_default().union_with(slots);
    }

    /// `area` passes from `from`, who is out of it, to `heir`.
    pub fn pass(&mut self, area: usize, from: usize, heir: usize, now: Instant) {
        if let Some(w) = self.waits.get_mut(&area).filter(|w| w.heir == from) {
            // It never got the area: the one it waited for has yet to let go.
            (w.heir, w.until) = (heir, now + LETS_GO);
        } else if let Some((slots, _)) = self.let_go.remove(&(area, from)) {
            self.hand_on(area, from, heir, &slots);
        } else if self.last.get(&(area, from)).is_none_or(|t| now.saturating_duration_since(*t) >= GIVE_BACK) {
            self.waits.insert(area, Wait { heir, from, until: now + LETS_GO });
        } else if let Some(slots) = self.kept.remove(&(area, from)) {
            // It carries on there and did not get the area back yet, so it will not let go of it again.
            self.purge(&slots);
        }
    }

    /// `member` is out of the areas his game let go of, and nobody is there: it carries on with them.
    pub fn walked_out(&mut self, member: usize, area: usize) {
        let left: Vec<_> = self.let_go.keys().filter(|(a, m)| *m == member && *a != area).copied().collect();
        for k in left {
            if let Some((slots, _)) = self.let_go.remove(&k) {
                self.hand_on(k.0, member, member, &slots);
            }
        }
    }

    /// To be asked all the time: whoever let go of an area and is there yet carries on, and nobody waits for ever.
    pub fn tick(&mut self, member: usize, now: Instant) {
        let due = |since: &Instant| now.saturating_duration_since(*since) >= STAYS;
        let stays: Vec<_> = self.let_go.iter().filter(|((_, m), (_, since))| *m == member && due(since)).map(|(k, _)| *k).collect();
        for k in stays {
            if let Some((slots, _)) = self.let_go.remove(&k) {
                self.hand_on(k.0, member, member, &slots);
            }
        }
        let late: Vec<_> = self.waits.iter().filter(|(_, w)| w.heir == member && now >= w.until).map(|(a, w)| (*a, w.from)).collect();
        for (area, from) in late {
            self.waits.remove(&area);
            // (Back before he was told of it, the last one still has the area.)
            if let Some(slots) = self.kept.remove(&(area, from)).filter(|_| from != member) {
                self.purge(&slots);
            }
        }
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

    /// Whatever was in `slots` is not there any more.
    fn empty(&mut self, slots: &EntitySlotMask) {
        self.let_go.retain(|_, (l, _)| {
            l.subtract(slots);
            l.count() > 0
        });
        self.kept.retain(|_, k| {
            k.subtract(slots);
            k.count() > 0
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

    /// Whether `member`'s connection has steps to send, or waits for one.
    pub fn due(&self, member: usize) -> bool {
        self.holders.get(&member).is_some_and(|h| !h.orders.is_empty()) || self.waits.values().any(|w| w.heir == member)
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
        l.leave(0, None, |_| None);
        let last = ENTITY_INDEX_COUNT - 1;
        assert_eq!(l.join(0, 0..500).1, set((0..3).chain(5..500).chain([last - 1, last])), "3 and 4 are still the other's");
        l.give_back(1, &set([3]));
        assert_eq!(l.more(0, 2), set([last - 3, last - 2]));
        assert_eq!(l.more(1, 1), set([last - 4]));
        l.leave(0, None, |_| None);
        assert_eq!(l.join(0, 0..500).1, set((0..4).chain(5..500).chain([last])));
    }

    #[test]
    fn what_a_leaver_had_is_nobodys_until_it_is_gone() {
        let mut l = SlotLedger::default();
        l.join(0, 0..500);
        l.join(1, 500..1000);
        l.leave(0, Some(1), |_| Some(1));
        assert_eq!(l.take(1), [SlotOrder::Claim { epoch: 1, slots: set(0..500) }]);
        let (epoch, slots) = l.join(0, 0..500);
        assert_eq!((epoch, slots), (1, set(ENTITY_INDEX_COUNT - 500..ENTITY_INDEX_COUNT)), "the other's game still has things in its old ones");
        l.purge(&set(10..500)); // all but ten enemies
        assert_eq!(l.take(0), l.take(1));
        l.leave(0, Some(1), |_| Some(1));
        l.purge(&set(ENTITY_INDEX_COUNT - 500..ENTITY_INDEX_COUNT));
        assert_eq!(l.join(0, 0..500).1, set((10..500).chain(ENTITY_INDEX_COUNT - 10..ENTITY_INDEX_COUNT)));
    }

    #[test]
    fn what_a_game_lets_go_of_is_always_somebodys() {
        let now = Instant::now();
        let later = |ms| now + Duration::from_millis(ms);
        let claim = |epoch, slots: EntitySlotMask| vec![SlotOrder::Claim { epoch, slots }];
        let mut l = SlotLedger::default();
        l.join(0, 0..500);
        l.join(1, 500..1000);
        // The other one is there and gets the area: with the enemies, less what is not there any more.
        l.let_go(0, 7, &set([1, 2, 3]), LetsGo::Leaving, now);
        l.tick(0, later(100));
        assert!(!l.due(0) && !l.due(1), "its player is still there");
        l.give_back(0, &set([2]));
        l.pass(7, 0, 1, later(100));
        assert_eq!((l.take(1), l.take(0)), (claim(1, set([1, 3])), claim(1, set([]))));
        // Nobody is there: the leaver's own game. Who comes next waits until that has let go.
        l.let_go(1, 7, &set([1]), LetsGo::Leaving, later(2000));
        l.walked_out(1, 13);
        assert_eq!((l.take(1), l.take(0)), (claim(2, set([1])), claim(2, set([]))));
        l.pass(7, 1, 0, later(3000));
        assert!(l.due(0) && l.take(0).is_empty() && !l.due(1));
        l.let_go(1, 7, &set([1]), LetsGo::Guest, later(3100));
        assert_eq!((l.take(0), l.take(1)), (claim(3, set([1])), claim(3, set([]))));
        // It has nothing any more, or does not answer: not for ever.
        for (answers, t) in [(true, 5000), (false, 6000)] {
            l.pass(7, 1, 0, later(t));
            assert!(l.due(0));
            if answers {
                l.let_go(1, 7, &set([]), LetsGo::Guest, later(t + 100));
            } else {
                l.tick(0, later(t + 1000));
            }
            assert!(!l.due(0));
        }
        // A film ended: its player stays, and it gets the area back.
        l.let_go(0, 7, &set([1]), LetsGo::Leaving, later(8000));
        l.tick(0, later(8300));
        assert_eq!((l.take(0), l.take(1)), (claim(4, set([1])), claim(4, set([]))));
        // Somebody comes before it does: it would not let go again, so they come anew.
        l.pass(7, 0, 1, later(8350));
        let gone = vec![SlotOrder::Purge { epoch: 5, slots: set([1]) }];
        assert_eq!((l.take(0), l.take(1)), (gone.clone(), gone));
        // Too late: the other one has his own.
        l.let_go(0, 7, &set([4]), LetsGo::Guest, later(9000));
        assert_eq!(l.take(1), [SlotOrder::Purge { epoch: 6, slots: set([4]) }]);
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
