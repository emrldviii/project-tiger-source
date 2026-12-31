// SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
// SPDX-License-Identifier: GPL-2.0-or-later

//! ⭐ **Several clients in one activity instance**: shared membership, peer slots, entity-index
//! ranges, and physics-host election through the activity host.
//!
//! Until now every activity-host connection was its own instance with one member, the client
//! itself ([`crate::messages::ReplicateMembership::solo`]). Bungie's model is one mission host per
//! fireteam and one bubble host per public instance, each holding every player in it (GDC 2015,
//! notes/d1-gdc2015-activity-hosts.md). This module is that shared instance, keyed by activity
//! host id, behind `D1_AH_SHARED_INSTANCES=1` (off by default; [`GroupLink`] is the hook).
//!
//! ## Who is in which instance
//!
//! A client's `join_request` names the host it is joining at `+0x08`. A client starting an
//! instance names the host it was given (message 7); a client joining another player's instance
//! names that player's host, which it got by id (activity-host request 0x10 with the host id, a
//! join of type 2: the live Restoration capture). So **every connection whose join request names
//! the same host is in the same instance**, and the instance is the [`InstanceGroup`] under that id.
//!
//! ## What each member is told
//!
//! One `replicate_membership` image, the same for everyone (udt 11, `0x5038` bytes):
//!
//! * member slot `i` holds member `i`'s 40-byte identity and 184-byte properties prefix, each
//!   echoed from **that member's own** join request, as the solo membership echoes one;
//! * the occupancy masks (`+0x502C` and the simulation mask `+0x5028`) have bit `i` for each
//!   occupied slot: `FUN_0029FE70` finds the local member by walking the set bits, so each client
//!   finds itself wherever it sits;
//! * `+0x5020`, the acknowledged peer-session host, is the elected physics host's identity;
//! * `+0x00`, the update number, advances on every change ([`InstanceGroup::generation`]): the
//!   client re-reads the membership when it moves (56578 `0x778D60`).
//!
//! ## Entity indices
//!
//! Each live host granted a client 500 indices **by its peer slot**: slot 0 got 0-499, and the
//! second peer of another player's instance got 500-999 (notes/d1-live-captures-2026-11-05.md).
//! [`entity_range`] is that rule. `[I]` the 500: it held for every host in the captures, and the
//! client's own pool is 12,288 (`ENTITY_INDEX_COUNT`), room for the 20 member slots at 500 each
//! only up to slot 24, which the 20-slot cap never reaches.
//!
//! ## The physics host
//!
//! "The activity host arbitrates which console becomes physics host, and every migration goes
//! through it" (GDC 2015). The first member is elected. When the physics host leaves, the member
//! who joined earliest is elected and the change is a [`Migration`], which the instance answers
//! with a reconcile: the new host is sent the current authoritative state. A member may claim
//! the role ([`InstanceGroups::claim_physics_host`]); the claim is granted only when nobody holds
//! it, so the host does not flap between consoles.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use d1_mp::identity::bot_ids;

use crate::entity::{EntitySlotMask, ENTITY_INDEX_COUNT};
use crate::slot_handover::{LetsGo, SlotLedger, SlotOrder};
use crate::messages::ReplicateMembership as RM;

/// Member slots in a membership image (`11840 / 592`).
pub const MEMBER_CAPACITY: usize = 20;
/// Entity indices granted per peer slot, as every live host did.
pub const ENTITY_INDICES_PER_PEER: usize = 500;
/// Where a `join_request` names the activity host it joins.
pub const JOIN_REQUEST_AH_ID: usize = 0x08;

/// The entity indices of peer slot `slot`.
pub fn entity_range(slot: usize) -> Range<usize> {
    let start = (slot * ENTITY_INDICES_PER_PEER).min(ENTITY_INDEX_COUNT);
    start..(start + ENTITY_INDICES_PER_PEER).min(ENTITY_INDEX_COUNT)
}

/// [`entity_range`] as a mask.
pub fn entity_mask(slot: usize) -> EntitySlotMask {
    let mut m = EntitySlotMask::empty();
    for i in entity_range(slot) {
        m.set(i);
    }
    m
}

/// The host a join request names, if it names one.
pub fn requested_host(join_request_image: &[u8]) -> Option<u64> {
    let b = join_request_image.get(JOIN_REQUEST_AH_ID..JOIN_REQUEST_AH_ID + 8)?;
    Some(u64::from_le_bytes(b.try_into().ok()?)).filter(|&h| h != 0)
}

/// A peer's 40-byte identity; its first 8 bytes are the machine id the client matches peers by.
pub type Identity = [u8; RM::IDENTITY_SIZE];

/// The identities of a `{i32 count; identity[20]}` list in a decoded struct.
pub fn identities(image: &[u8], count_at: usize, list_at: usize) -> Vec<Identity> {
    let count = image.get(count_at..count_at + 4).map_or(0, |b| i32::from_le_bytes(b.try_into().unwrap()));
    (0..count.clamp(0, MEMBER_CAPACITY as i32) as usize)
        .filter_map(|i| image.get(list_at + i * RM::IDENTITY_SIZE..list_at + (i + 1) * RM::IDENTITY_SIZE))
        .map(|b| b.try_into().unwrap())
        .collect()
}

/// One member of a shared instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The connection (the listener numbers them).
    pub conn: u64,
    pub slot: usize,
    pub identity: [u8; RM::IDENTITY_SIZE],
    pub properties: Vec<u8>,
    joined: u64,
    /// It has reported the area it is in ([`GroupLink::arrived`]).
    in_world: bool,
    /// Kill reports from this group's physics host, consumed by this connection.
    step_kills: Vec<Vec<u32>>,
    /// Its answer to the group's slice-set request ([`RM::MEMBER_REQUEST_TOKEN`]).
    request_token: u8,
    /// The area it is in (its slice set / 8), once it reported one ([`GroupLink::in_area`]).
    area: Option<usize>,
}

impl Member {
    pub fn account(&self) -> u64 {
        u64::from_le_bytes(self.identity[0x10..0x18].try_into().unwrap())
    }

    pub fn character(&self) -> u64 {
        u64::from_le_bytes(self.identity[0x18..0x20].try_into().unwrap())
    }

    pub fn fireteam(&self) -> u64 {
        u64::from_le_bytes(self.properties[0xA0..0xA8].try_into().unwrap())
    }
}

/// What one member's connection knows of the area it is in or heading to: its part of the shared
/// region table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionView {
    pub region: u32,
    /// The client's own transition token for it; the record carries one per peer slot.
    pub token: u8,
    /// The area the client stands in while `region` is the one it is heading for, with the token it
    /// entered with. The live host kept that record next to the target's (captures, 5 November).
    pub standing: Option<(u32, u8)>,
    pub public: bool,
    pub threshold: bool,
    /// `(region, session, host)`: the public sessions this client reported.
    pub sessions: Vec<(u32, Vec<u8>, u64)>,
}

impl RegionView {
    fn token_in(&self, region: u32) -> Option<u8> {
        if self.region == region {
            return Some(self.token);
        }
        self.standing.filter(|s| s.0 == region).map(|s| s.1)
    }
}

/// A physics-host change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migration {
    pub from: Option<usize>,
    pub to: Option<usize>,
}

/// One shared instance.
#[derive(Debug, Clone, Default)]
pub struct InstanceGroup {
    members: BTreeMap<usize, Member>,
    /// Bots fill a fireteam: `(seats in all, machine id of the console that plays them)` ([`InstanceGroup::bot_seats`]).
    bots: Option<(usize, [u8; 8])>,
    pvp_seats: Option<usize>,
    /// Places held for peers the session host announced and that have not joined yet.
    reserved: BTreeMap<usize, Identity>,
    views: BTreeMap<usize, RegionView>,
    physics_host: Option<usize>,
    generation: u64,
    next_join: u64,
    /// The activity its startup request launched and the one named beside it.
    launched: Option<(u16, u16)>,
    /// When that was (unix seconds): another start of the same host plays another map of its playlist.
    launched_at: u64,
    /// What was chosen in the lobby of a Private Match.
    options: Vec<(u16, u16)>,
    /// The cinematic activity played here and the last of its scene steps a member finished or
    /// skipped: that scene is over for every member.
    cinematic_over: Option<(u32, usize)>,
    /// Who holds which entity slots.
    slots: SlotLedger,
    /// Its members share a fight: what one leaves behind goes to another.
    hands_over: bool,
    /// Who has which area of a mission ([`Self::owner`]).
    owners: BTreeMap<usize, usize>,
    /// A public instance's own area, and the member whose game runs what lives in it ([`Self::runner`]).
    home: Option<usize>,
    runner: Option<usize>,
}

impl InstanceGroup {
    pub fn members(&self) -> impl Iterator<Item = &Member> {
        self.members.values()
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    pub fn physics_host(&self) -> Option<usize> {
        self.physics_host
    }

    /// Advances on every membership or host change.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn free_slot(&self) -> Option<usize> {
        (0..MEMBER_CAPACITY).find(|s| !self.members.contains_key(s) && !self.reserved.contains_key(s))
    }

    /// Where the bots sit: `(slot, bot)`, from the last slot down. A client takes the first member with its own machine id for
    /// itself (`0x29FE70`) and looks no player up in the last of the 20 places (`0x2A54D0`: 0 to 18), and a bot has the machine id of the console that plays it, so a bot never sits before a player.
    /// None unless the console that plays them holds the simulation (so none in a public instance somebody else holds), and none
    /// in place of a player of its fireteam or a held place. A game that just joined names no fireteam yet, and counts.
    fn bot_seats(&self) -> Vec<(usize, usize)> {
        let target = match self.pvp_seats {
            Some(seats) => self.physics_host.and_then(|s| self.members.get(&s))
                .map(|lead| (seats, lead.identity[..8].try_into().unwrap())),
            None => self.bots,
        };
        let Some((seats, machine)) = target else { return Vec::new() };
        let lead = self.physics_host.and_then(|s| self.members.get(&s));
        let Some(lead) = lead.filter(|m| m.identity[..8] == machine) else { return Vec::new() };
        let people = self.members.values().filter(|m| self.pvp_seats.is_some() || m.fireteam() == 0 || m.fireteam() == lead.fireteam()).count();
        let bots = seats.saturating_sub(people + self.reserved.len()).min(MOST_BOTS);
        let last = self.members.keys().chain(self.reserved.keys()).max().copied().unwrap_or(lead.slot);
        (last + 1..MEMBERS_LOOKED_AT).rev().take(bots).enumerate().map(|(n, slot)| (slot, n)).collect()
    }

    fn elect_earliest(&mut self) -> Migration {
        let from = self.physics_host;
        self.physics_host = self.members.values().min_by_key(|m| m.joined).map(|m| m.slot);
        Migration { from, to: self.physics_host }
    }

    /// The member whose game runs a public instance's area: the physics host, until it is elsewhere and another member is
    /// there. Its connection stays with the instance when its player walks on, and nobody ran the enemies around the ones who
    /// stayed. Not the same as [`Self::physics_host`], whom the membership names as the session's host.
    pub fn runner(&self) -> Option<usize> {
        self.runner.filter(|s| self.members.contains_key(s)).or(self.physics_host)
    }

    /// Who carries on with what is left in `area`: the member who runs a public instance's area, else the earliest there, and
    /// not `leaver`.
    fn heir(&self, area: usize, leaver: Option<usize>) -> Option<usize> {
        let there = |m: &&Member| Some(m.slot) != leaver && m.area == Some(area);
        let runner = self.runner().filter(|_| self.home == Some(area)).and_then(|r| self.members.get(&r));
        runner.filter(there).or_else(|| self.members.values().filter(there).min_by_key(|m| m.joined)).map(|m| m.slot)
    }

    /// Whose game has `area`: the runner's in a public instance, elsewhere as [`crate::shared_scripts`] gives a mission's areas out:
    /// the earliest member's until it is elsewhere and somebody is there.
    fn owner(&self, area: usize) -> Option<usize> {
        if self.home == Some(area) {
            return self.runner();
        }
        let first = || self.members.values().min_by_key(|m| m.joined).map(|m| m.slot);
        self.owners.get(&area).copied().filter(|m| self.members.contains_key(m)).or_else(first)
    }

    /// Give each area to somebody who is in it, if its owner is not.
    fn settle_areas(&mut self, now: Instant) {
        let ours = |a: &usize| self.home.is_none_or(|h| h == *a);
        let areas: std::collections::BTreeSet<usize> = self.members.values().filter_map(|m| m.area).filter(ours).collect();
        let before: Vec<_> = areas.iter().map(|a| (*a, self.owner(*a))).collect();
        self.settle_runner();
        for (area, from) in before {
            if self.home != Some(area) && from.and_then(|s| self.members.get(&s)).is_none_or(|m| m.area.is_some_and(|a| a != area)) {
                if let Some(next) = self.heir(area, from) {
                    self.owners.insert(area, next);
                }
            }
            let Some((from, to)) = from.zip(self.owner(area)).filter(|(from, to)| from != to) else { continue };
            if self.hands_over && self.members.contains_key(&from) {
                self.slots.pass(area, from, to, now);
            }
        }
    }

    /// `slot` left the instance, or its game starts over. Somebody has to say what is left in its slots: the one who carries
    /// on where it was, or anybody.
    fn release_slots_of(&mut self, slot: usize, area: Option<usize>) {
        let others = || self.members.values().filter(|m| m.slot != slot);
        let heir = area.and_then(|a| self.heir(a, Some(slot)));
        let heir = heir.or_else(|| self.runner().filter(|r| *r != slot && self.members.contains_key(r)));
        let heir = heir.or_else(|| others().min_by_key(|m| m.joined).map(|m| m.slot));
        let owners: BTreeMap<usize, usize> = (0..64).filter_map(|a| Some((a, self.owner(a).filter(|o| *o != slot)?))).collect();
        self.slots.leave(slot, heir.filter(|_| self.hands_over), |area| owners.get(&area).copied());
    }

    fn release_slots(&mut self, slot: usize) {
        if let Some(area) = self.members.get(&slot).map(|m| m.area) {
            self.release_slots_of(slot, area);
        }
    }

    fn settle_runner(&mut self) {
        let Some(home) = self.home else { return };
        let now = self.runner();
        let there = |m: &&Member| m.area == Some(home);
        if now.and_then(|s| self.members.get(&s)).is_none_or(|m| m.area.is_some_and(|a| a != home)) {
            if let Some(next) = self.members.values().filter(there).min_by_key(|m| m.joined).map(|m| m.slot) {
                tracing::info!("⭐ shared instance: area {home} passes from peer slot {now:?} to peer slot {next}, who is in it");
                self.runner = Some(next);
            }
        }
    }

    /// ⭐ Write this instance's members into a membership image built for one of them (the solo
    /// image: its own identity in slot 0). Everything outside the member array, the masks and the
    /// host acknowledgement is left as the caller built it.
    pub fn compose(&self, image: &mut [u8]) -> bool {
        if image.len() < RM::STRUCT_SIZE {
            return false;
        }
        let array = RM::MEMBERS..RM::MEMBERS + MEMBER_CAPACITY * RM::MEMBER_STRIDE;
        image[array].fill(0);
        let (mut mask, mut in_world) = (0u32, 0u32);
        for m in self.members.values() {
            let base = RM::MEMBERS + m.slot * RM::MEMBER_STRIDE;
            image[base..base + RM::IDENTITY_SIZE].copy_from_slice(&m.identity);
            let p = base + RM::MEMBER_PROPERTIES;
            image[p..p + m.properties.len()].copy_from_slice(&m.properties);
            image[p + RM::MEMBER_REQUEST_TOKEN] = m.request_token;
            mask |= 1 << m.slot;
            in_world |= u32::from(m.in_world) << m.slot;
        }
        // A bot is a member of the console that holds the simulation: that game plays it, and lists it in its own session as one
        // more player of its machine. The games make a player only of somebody this list names with a fireteam (`0xBA6830`).
        if let Some(lead) = self.physics_host.and_then(|s| self.members.get(&s)) {
            for (slot, n) in self.bot_seats() {
                let base = RM::MEMBERS + slot * RM::MEMBER_STRIDE;
                let mut id = lead.identity;
                for (k, v) in bot_ids(n).into_iter().enumerate() {
                    id[8 + 8 * k..16 + 8 * k].copy_from_slice(&v.to_le_bytes());
                }
                image[base..base + RM::IDENTITY_SIZE].copy_from_slice(&id);
                let p = base + RM::MEMBER_PROPERTIES;
                image[p..p + lead.properties.len()].copy_from_slice(&lead.properties);
                image[p + RM::MEMBER_REQUEST_TOKEN] = lead.request_token;
                mask |= 1 << slot;
                in_world |= u32::from(lead.in_world) << slot;
            }
        }
        // A held place is listed by identity only: the session host lets a peer start its own
        // join once it finds that identity here (`0x75A520`).
        let mut listed = mask;
        for (slot, id) in &self.reserved {
            let base = RM::MEMBERS + slot * RM::MEMBER_STRIDE;
            image[base..base + RM::IDENTITY_SIZE].copy_from_slice(id);
            listed |= 1 << slot;
        }
        image[RM::SIMULATION_OCCUPANCY_MASK..RM::SIMULATION_OCCUPANCY_MASK + 4].copy_from_slice(&mask.to_le_bytes());
        image[RM::OCCUPANCY_MASK..RM::OCCUPANCY_MASK + 4].copy_from_slice(&listed.to_le_bytes());
        image[RM::IN_WORLD_MASK..RM::IN_WORLD_MASK + 4].copy_from_slice(&in_world.to_le_bytes());
        let ack = RM::ACKNOWLEDGED_SESSION_HOST;
        match self.physics_host.and_then(|s| self.members.get(&s)) {
            Some(h) => image[ack..ack + 8].copy_from_slice(&h.identity[..8]),
            None => image[ack..ack + 8].fill(0),
        }
        true
    }
}

impl InstanceGroup {
    /// The region table every member gets: one record per area any of them is in, each with the
    /// transition token of every member there at that member's slot (`0x7775B0` compares its own),
    /// one ambassador, and the public session whichever member reported. A single member in slot 0
    /// keeps the record its connection built.
    pub fn compose_regions(&self, image: &mut [u8], ambassadors: bool) {
        if image.len() < RM::STRUCT_SIZE || self.views.is_empty() || (self.members.len() == 1 && self.members.contains_key(&0)) {
            return;
        }
        crate::public_host::clear_region_records(image);
        let mut regions: Vec<u32> = Vec::new();
        for region in self.views.values().flat_map(|v| [Some(v.region), v.standing.map(|s| s.0)]).flatten() {
            if !regions.contains(&region) {
                regions.push(region);
            }
        }
        for (i, region) in regions.into_iter().take(RM::PAH_REGION_CAPACITY).enumerate() {
            let at = RM::PAH_REGIONS + i * RM::PAH_REGION_STRIDE;
            let record = &mut image[at..at + RM::PAH_REGION_STRIDE];
            record.fill(0);
            record[RM::PAH_REGION_ID..RM::PAH_REGION_ID + 4].copy_from_slice(&region.to_le_bytes());
            let here: Vec<(usize, &RegionView)> = self.views.iter().filter(|(_, v)| v.token_in(region).is_some()).map(|(s, v)| (*s, v)).collect();
            for (slot, v) in &here {
                record[RM::PAH_PEER_TOKENS + slot] = v.token_in(region).unwrap_or(0);
            }
            // The member that opened the public session stays its ambassador.
            let opened = |v: &RegionView| v.sessions.iter().any(|s| s.0 == region);
            let Some((ambassador, lead)) = here.iter().find(|(_, v)| opened(v)).or(here.first()) else { continue };
            RM::apply_region_flags(record, *ambassador, ambassadors, here.iter().any(|(_, v)| v.public && v.region == region || opened(v)));
            record[RM::PAH_REGION_THRESHOLD] = u8::from(lead.threshold && lead.region == region);
            if let Some((_, session, host)) = self.views.values().flat_map(|v| &v.sessions).find(|s| s.0 == region) {
                if session.len() == RM::PAH_ADVERTISED_SESSION_LEN {
                    record[RM::PAH_ADVERTISED_SESSION..RM::PAH_ADVERTISED_SESSION + session.len()].copy_from_slice(session);
                    record[RM::PAH_ADVERTISED_HOST..RM::PAH_ADVERTISED_HOST + 8].copy_from_slice(&host.to_le_bytes());
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupError {
    /// The join request is too short to carry an identity and properties.
    ShortJoinRequest(usize),
    /// All 20 member slots are taken.
    Full { host: u64 },
}

impl std::fmt::Display for GroupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ShortJoinRequest(n) => write!(f, "a {n}-byte join request carries no identity and properties"),
            Self::Full { host } => write!(f, "activity host {host:#018x} has all {MEMBER_CAPACITY} member slots taken"),
        }
    }
}

impl std::error::Error for GroupError {}

/// What a join gave the member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    pub slot: usize,
    pub physics_host: Option<usize>,
    pub generation: u64,
    /// Set when this join elected a physics host (the instance was empty).
    pub migration: Option<Migration>,
    /// The instance's replication epoch, for the join result, and the member's entity slots ([`SlotLedger::join`]).
    pub epoch: u8,
    pub entities: EntitySlotMask,
}

/// How many places of the list a client looks through for a player ([`InstanceGroup::bot_seats`]).
const MEMBERS_LOOKED_AT: usize = 19;
/// The most bots one console can put into its session (`together.c`).
const MOST_BOTS: usize = 11;

/// Every shared instance, by activity host id.
#[derive(Debug, Default)]
pub struct InstanceGroups {
    groups: HashMap<u64, InstanceGroup>,
    /// [`InstanceGroup::bots`] ([`Self::set_bots`]).
    bots: Option<(usize, [u8; 8])>,
}

pub type SharedGroups = Arc<Mutex<InstanceGroups>>;

impl InstanceGroups {
    pub fn shared() -> SharedGroups {
        Arc::new(Mutex::new(Self::default()))
    }

    pub fn get(&self, host: u64) -> Option<&InstanceGroup> {
        self.groups.get(&host)
    }

    /// The instance of `host`, made if it is new: with the bots there are.
    fn entry(&mut self, host: u64) -> &mut InstanceGroup {
        let bots = self.bots;
        self.groups.entry(host).or_insert_with(|| InstanceGroup { bots, ..Default::default() })
    }

    /// `conn` joins `host` with its join request. A connection joining again (a re-join on the
    /// same connection) keeps its slot and refreshes its identity.
    pub fn join(&mut self, host: u64, conn: u64, join_request_image: &[u8]) -> Result<Joined, GroupError> {
        let id = join_request_image
            .get(RM::JOIN_REQUEST_IDENTITY..RM::JOIN_REQUEST_IDENTITY + RM::IDENTITY_SIZE)
            .ok_or(GroupError::ShortJoinRequest(join_request_image.len()))?;
        let props = join_request_image
            .get(RM::JOIN_REQUEST_PROPERTIES..RM::JOIN_REQUEST_PROPERTIES + RM::PROPERTIES_PREFIX_SIZE)
            .ok_or(GroupError::ShortJoinRequest(join_request_image.len()))?;
        let g = self.entry(host);
        let slot = match g.members.values().find(|m| m.conn == conn).map(|m| m.slot) {
            Some(s) => s,
            None => g
                .reserved
                .iter()
                .find(|(_, r)| r[..8] == id[..8])
                .map(|(s, _)| *s)
                .or_else(|| g.free_slot())
                .ok_or(GroupError::Full { host })?,
        };
        g.reserved.remove(&slot);
        let joined = match g.members.get(&slot) {
            Some(m) => m.joined,
            None => {
                g.next_join += 1;
                g.next_join
            }
        };
        // On the same connection: a new load, and nothing of the old one is his any more.
        g.release_slots(slot);
        g.members.insert(slot, Member { conn, slot, identity: id.try_into().unwrap(), properties: props.to_vec(), joined, in_world: false, step_kills: Vec::new(), request_token: 0, area: None });
        let (epoch, entities) = g.slots.join(slot, entity_range(slot));
        let migration = if g.physics_host.is_none() { Some(g.elect_earliest()) } else { None };
        g.generation += 1;
        Ok(Joined { slot, physics_host: g.physics_host, generation: g.generation, migration, epoch, entities })
    }

    /// Hold a place for each of `peers` that has none. `fresh` (a new startup of `host`) first drops
    /// the places an earlier startup held.
    pub fn reserve(&mut self, host: u64, peers: &[Identity], fresh: bool) {
        let g = self.entry(host);
        if fresh {
            g.reserved.clear();
        }
        for id in peers {
            let known = g.members.values().any(|m| m.identity[..8] == id[..8]) || g.reserved.values().any(|r| r[..8] == id[..8]);
            if let Some(slot) = (!known).then(|| g.free_slot()).flatten() {
                g.reserved.insert(slot, *id);
                g.generation += 1;
            }
        }
    }

    /// Give up the place held for the machine id `peer`. A peer that joined keeps its slot.
    pub fn release(&mut self, host: u64, peer: [u8; 8]) {
        if let Some(g) = self.groups.get_mut(&host) {
            let before = g.reserved.len();
            g.reserved.retain(|_, r| r[..8] != peer);
            g.generation += u64::from(g.reserved.len() != before);
        }
    }

    /// `conn` left `host`. Returns the migration if it was the physics host. An emptied instance
    /// is forgotten (its scripts' state belongs to the instance, which reconciles a new arrival).
    pub fn leave(&mut self, host: u64, conn: u64) -> Option<Migration> {
        let g = self.groups.get_mut(&host)?;
        let (slot, area) = g.members.values().find(|m| m.conn == conn).map(|m| (m.slot, m.area))?;
        g.members.remove(&slot);
        g.views.remove(&slot);
        g.generation += 1;
        let migration = (g.physics_host == Some(slot)).then(|| g.elect_earliest());
        // Each area it had: for one who is there. (Without one, the next member's: `runner`, `owner`.)
        if g.runner() == Some(slot) || g.runner == Some(slot) {
            g.runner = g.home.and_then(|home| g.heir(home, Some(slot)));
        }
        for area in g.owners.iter().filter(|(_, m)| **m == slot).map(|(a, _)| *a).collect::<Vec<_>>() {
            match g.heir(area, Some(slot)) {
                Some(next) => g.owners.insert(area, next),
                None => g.owners.remove(&area),
            };
        }
        g.settle_runner();
        g.release_slots_of(slot, area);
        if g.members.is_empty() {
            self.groups.remove(&host);
        }
        // The bots go with the console that plays them.
        let gone = |machine: [u8; 8]| !self.groups.values().any(|g| g.members.values().any(|m| m.identity[..8] == machine));
        if let Some((_, machine)) = self.bots.filter(|b| gone(b.1)) {
            self.set_bots(0, machine);
        }
        migration
    }

    /// A member claims the physics host role. Granted only when no member holds it.
    pub fn claim_physics_host(&mut self, host: u64, conn: u64) -> bool {
        let Some(g) = self.groups.get_mut(&host) else { return false };
        let Some(slot) = g.members.values().find(|m| m.conn == conn).map(|m| m.slot) else { return false };
        match g.physics_host {
            Some(s) if s == slot => true,
            Some(s) if g.members.contains_key(&s) => false,
            _ => {
                g.physics_host = Some(slot);
                g.generation += 1;
                true
            }
        }
    }

    /// From now on bots, played by the console `machine`, fill its fireteam to `seats` (0: none), in every instance there is and
    /// every one that comes: a fireteam in the open world is in several at once, and goes from one to the next. Returns whether
    /// that changed something.
    pub fn set_bots(&mut self, seats: usize, machine: [u8; 8]) -> bool {
        let bots = (seats > 0).then_some((seats, machine));
        self.bots = bots;
        let mut changed = false;
        for g in self.groups.values_mut().filter(|g| g.bots != bots) {
            g.bots = bots;
            g.generation += 1;
            changed = true;
        }
        changed
    }

    /// The activity host moves the role (a migration it decided, e.g. the host's link degraded).
    pub fn elect(&mut self, host: u64, slot: usize) -> Option<Migration> {
        let g = self.groups.get_mut(&host)?;
        if !g.members.contains_key(&slot) || g.physics_host == Some(slot) {
            return None;
        }
        let from = g.physics_host.replace(slot);
        g.generation += 1;
        Some(Migration { from, to: Some(slot) })
    }

    pub fn compose(&self, host: u64, image: &mut [u8]) -> bool {
        self.groups.get(&host).is_some_and(|g| g.compose(image))
    }

    pub fn generation(&self, host: u64) -> u64 {
        self.groups.get(&host).map_or(0, |g| g.generation)
    }

    /// The peer list: `(slot, conn, account, is physics host)`.
    pub fn peers(&self, host: u64) -> Vec<(usize, u64, u64, bool)> {
        self.groups
            .get(&host)
            .map(|g| g.members.values().map(|m| (m.slot, m.conn, m.account(), g.physics_host == Some(m.slot))).collect())
            .unwrap_or_default()
    }
}

/// ⭐ **The hook**: one connection's link to the shared instances. Leaving happens on drop, so a
/// closed connection always leaves its instance.
#[derive(Debug)]
pub struct GroupLink {
    groups: SharedGroups,
    conn: u64,
    host: Option<u64>,
    slot: Option<usize>,
    seen_generation: u64,
}

impl GroupLink {
    pub fn new(groups: SharedGroups, conn: u64) -> Self {
        Self { groups, conn, host: None, slot: None, seen_generation: 0 }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, InstanceGroups> {
        self.groups.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Join the instance the request names (else `own_host`). Returns the host joined.
    pub fn join(&mut self, own_host: u64, join_request_image: &[u8]) -> Result<(u64, Joined), GroupError> {
        let host = requested_host(join_request_image).unwrap_or(own_host);
        // The old instance is left after the join (a console that only moves on keeps its bots), and after a refused one too.
        let joined = self.lock().join(host, self.conn, join_request_image);
        if let Some(old) = self.host.filter(|h| *h != host) {
            self.lock().leave(old, self.conn);
            (self.host, self.slot) = (None, None);
        }
        let j = joined?;
        self.host = Some(host);
        self.slot = Some(j.slot);
        self.seen_generation = j.generation;
        Ok((host, j))
    }

    pub fn host(&self) -> Option<u64> {
        self.host
    }

    /// The players of this member's fireteam in the instance, this one included (the Discord status).
    pub fn fireteam_size(&self) -> usize {
        let Some(host) = self.host else { return 1 };
        let groups = self.lock();
        let Some(g) = groups.get(host) else { return 1 };
        let team = g.members().find(|m| m.conn == self.conn).map_or(0, Member::fireteam);
        let n = g.members().filter(|m| team != 0 && m.fireteam() == team).count();
        n.max(1)
    }

    /// The startup request for `host` announced these peers ([`InstanceGroups::reserve`]).
    pub fn reserve_startup(&self, host: u64, peers: &[Identity]) {
        self.lock().reserve(host, peers, true);
    }

    /// What the startup request for `host` launched: an activity and the map named beside it.
    pub fn launch(&self, host: u64, activity: u16, map: u16) {
        let mut groups = self.lock();
        let g = groups.entry(host);
        g.launched = Some((activity, map));
        g.launched_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        g.cinematic_over = None;
    }

    /// This member finished or skipped the scene that step `step` of the cinematic `activity` waits for.
    pub fn end_cinematic(&self, activity: u32, step: usize) {
        let Some(host) = self.host else { return };
        if let Some(g) = self.lock().groups.get_mut(&host) {
            if !matches!(g.cinematic_over, Some((a, s)) if a == activity && s >= step) {
                g.cinematic_over = Some((activity, step));
            }
        }
    }

    /// Whether a member finished or skipped that scene, or a later one.
    pub fn cinematic_over(&self, activity: u32, step: usize) -> bool {
        self.host.is_some_and(|h| {
            self.lock().get(h).and_then(|g| g.cinematic_over).is_some_and(|(a, s)| a == activity && s >= step)
        })
    }

    /// The activity the startup request for `host` launched.
    pub fn launched_activity(&self, host: u64) -> Option<u16> {
        self.lock().get(host)?.launched.map(|l| l.0)
    }

    /// What the startup request for `host` says was chosen in the lobby ([`crate::native::Startup::options`]).
    pub fn choose(&self, host: u64, options: Vec<(u16, u16)>) {
        self.lock().entry(host).options = options;
    }

    pub fn chosen(&self, host: u64) -> Vec<(u16, u16)> {
        self.lock().get(host).map(|g| g.options.clone()).unwrap_or_default()
    }

    /// When the startup request for `host` came (unix seconds).
    pub fn launched_at(&self, host: u64) -> Option<u64> {
        self.lock().get(host).filter(|g| g.launched.is_some()).map(|g| g.launched_at)
    }

    /// The map the startup request for `host` named beside `activity`.
    pub fn launched_map(&self, host: u64, activity: u16) -> Option<u16> {
        self.lock().get(host)?.launched.filter(|l| l.0 == activity).map(|l| l.1)
    }

    /// udt 12 `request_peer_reservation` (`{u32, u32, i32 count @8, identity[20] @0x10}`,
    /// `0x29A760`) and udt 13 `release_peer_reservation` (the machine id at `+8`, `0x29A990`).
    pub fn on_reservation_message(&self, udt: u32, image: &[u8]) {
        let Some(host) = self.host else { return };
        if udt == crate::protocol::UDT_REQUEST_PEER_RESERVATION {
            self.lock().reserve(host, &identities(image, 8, 0x10), false);
        } else if let Some(peer) = image.get(8..16) {
            self.lock().release(host, peer.try_into().unwrap());
        }
    }

    pub fn slot(&self) -> Option<usize> {
        self.slot
    }

    /// Bots fill the fireteam of the console that holds this instance's simulation to `seats` ([`InstanceGroups::set_bots`]).
    pub fn set_bots(&self, seats: usize) -> bool {
        let mut groups = self.lock();
        let lead = self.host.and_then(|h| groups.get(h)).and_then(|g| g.members.get(&g.physics_host?));
        let machine: Option<[u8; 8]> = lead.and_then(|m| m.identity[..8].try_into().ok());
        match machine {
            Some(machine) => groups.set_bots(seats, machine),
            None => seats == 0 && groups.set_bots(0, [0; 8]),
        }
    }

    /// Only the current simulation host publishes this match's capacity.
    pub fn pvp_seats(&self, seats: usize) {
        self.with_group(|g, slot| {
            if g.physics_host == Some(slot) && g.pvp_seats != Some(seats) {
                g.pvp_seats = Some(seats);
                g.generation += 1;
            }
        });
    }

    /// Rewrite a membership image with the whole instance.
    pub fn compose(&self, image: &mut [u8]) -> bool {
        self.host.is_some_and(|h| self.lock().compose(h, image))
    }

    /// Whether the instance changed since this connection last published its membership.
    pub fn take_changed(&mut self) -> bool {
        let Some(h) = self.host else { return false };
        let g = self.lock().generation(h);
        let changed = g != self.seen_generation;
        self.seen_generation = g;
        changed
    }

    /// udt 22 `client_identity_update`: this member's identity again. A game joins a shared area
    /// before its fireteam id is known (zero in the join) and sends it here. The session host's
    /// player watcher (56578 `0xBA6830`) takes back a fireteam member only once that id, at properties
    /// `+0xA0`, is set (`0x75F210`); until then the member stays "left" there.
    pub fn on_identity_update(&self, image: &[u8]) {
        let (Some(host), Some(slot), Some(id)) = (self.host, self.slot, image.get(..RM::IDENTITY_SIZE)) else { return };
        let mut groups = self.lock();
        let Some(g) = groups.groups.get_mut(&host) else { return };
        if let Some(m) = g.members.get_mut(&slot).filter(|m| m.identity[..8] == id[..8] && m.identity != *id) {
            if m.identity[0x18..0x20] != id[0x18..0x20] {
                m.step_kills.clear();
            }
            m.identity.copy_from_slice(id);
            m.properties[0xA0..0xA8].copy_from_slice(&id[0x20..0x28]);
            g.generation += 1;
        }
    }

    /// This member reported an area it is in. The live hosts set its bit in the membership's
    /// in-world mask with their next update after that report (nine joins in four captured
    /// sessions, 0.4 to 1.7 s later); the games send each other entities only then.
    pub fn arrived(&self) {
        let (Some(host), Some(slot)) = (self.host, self.slot) else { return };
        let mut groups = self.lock();
        let Some(g) = groups.groups.get_mut(&host) else { return };
        if let Some(m) = g.members.get_mut(&slot).filter(|m| !m.in_world) {
            m.in_world = true;
            g.generation += 1;
        }
    }

    /// This member's own instance group, while it is in one.
    fn with_group<T>(&self, f: impl FnOnce(&mut InstanceGroup, usize) -> T) -> Option<T> {
        let (host, slot) = (self.host?, self.slot?);
        let mut groups = self.lock();
        Some(f(groups.groups.get_mut(&host)?, slot))
    }

    /// This member is in slice set `region` now.
    pub fn in_area(&self, region: u32, now: Instant) {
        let area = region as usize >> 3;
        self.with_group(|g, slot| {
            if let Some(m) = g.members.get_mut(&slot) {
                m.area = Some(area);
            }
            g.settle_areas(now);
            g.slots.walked_out(slot, area);
        });
    }

    /// udt 32: this member's game let go of `slots` in `area`, because its player is walking out of it, a film ended there, or the
    /// area was taken away from it.
    pub fn let_go(&self, area: usize, slots: &EntitySlotMask, now: Instant) {
        self.with_group(|g, slot| {
            let there = g.members.get(&slot).is_some_and(|m| m.area == Some(area));
            let who = match g.owner(area) == Some(slot) {
                true if there => LetsGo::Leaving,
                true => LetsGo::Away,
                false => LetsGo::Guest,
            };
            if slots.count() > 0 {
                tracing::info!("⭐ shared instance: peer slot {slot} lets go of {} entities in area {area} ({who:?}): {slots}", slots.count());
            }
            g.slots.let_go(slot, area, slots, who, now);
        });
    }

    /// What is due by `now` ([`SlotLedger::tick`]).
    pub fn tick(&self, now: Instant) {
        self.with_group(|g, slot| g.slots.tick(slot, now));
    }

    /// Whether the games of this instance hand over what one leaves behind: they share a fight.
    pub fn set_hands_over(&self, on: bool) {
        self.with_group(|g, _| g.hands_over = on);
    }

    pub fn hands_over(&self) -> bool {
        self.with_group(|g, _| g.hands_over).unwrap_or(false)
    }

    /// Whether steps of the handover are due, or another game has to let go first: a grant waits for them.
    pub fn slot_orders_due(&self) -> bool {
        self.with_group(|g, slot| g.slots.due(slot)).unwrap_or(false)
    }

    /// The instance is slice set `region`'s public instance.
    pub fn set_home(&self, region: u32) {
        self.with_group(|g, _| {
            g.home = Some(region as usize >> 3);
            g.settle_runner();
        });
    }

    /// Whether this member's game runs the area of its public instance ([`InstanceGroup::runner`]). One in no instance has
    /// nobody else who could.
    pub fn runs_the_area(&self) -> bool {
        self.with_group(|g, slot| g.runner() == Some(slot)).unwrap_or(true)
    }

    /// udt 25: this member's game left `slots` behind in `area`. The earliest other member there carries on with them.
    /// Returns who.
    pub fn abandon_slots(&self, area: usize, slots: &EntitySlotMask) -> Option<usize> {
        self.with_group(|g, slot| {
            let heir = g.heir(area, Some(slot)).unwrap_or(slot);
            g.slots.abandon(slot, heir, slots);
            heir
        })
    }

    /// udt 26: nothing is left in `slots`.
    pub fn purge_slots(&self, slots: &EntitySlotMask) {
        self.with_group(|g, _| g.slots.purge(slots));
    }

    /// udt 19 and 20: more entity slots for this member, and some it gave back.
    pub fn more_slots(&self, count: u32) -> Option<EntitySlotMask> {
        self.with_group(|g, slot| g.slots.more(slot, count))
    }

    pub fn give_back_slots(&self, slots: &EntitySlotMask) {
        self.with_group(|g, slot| g.slots.give_back(slot, slots));
    }

    /// The handover's steps this connection has to send, in order.
    pub fn take_slot_orders(&self) -> Vec<SlotOrder> {
        self.with_group(|g, slot| g.slots.take(slot)).unwrap_or_default()
    }

    /// This member's game took up a slice-set request: every member's list says so.
    pub fn answered_request(&self, token: u8) {
        let (Some(host), Some(slot)) = (self.host, self.slot) else { return };
        let mut groups = self.lock();
        let Some(g) = groups.groups.get_mut(&host) else { return };
        if let Some(m) = g.members.get_mut(&slot).filter(|m| m.request_token != token) {
            m.request_token = token;
            g.generation += 1;
        }
    }

    /// Share this member's area with the others, who re-publish when it changed.
    pub fn share_region(&self, view: Option<RegionView>) {
        let (Some(host), Some(slot)) = (self.host, self.slot) else { return };
        let mut groups = self.lock();
        let Some(g) = groups.groups.get_mut(&host) else { return };
        if g.views.get(&slot) == view.as_ref() {
            return;
        }
        match view {
            Some(v) => g.views.insert(slot, v),
            None => g.views.remove(&slot),
        };
        g.generation += u64::from(g.members.len() > 1);
    }

    pub fn compose_regions(&self, image: &mut [u8]) {
        let ambassadors = std::env::var("D1_AH_PUBLIC_AMBASSADOR").is_ok_and(|v| v == "1");
        let groups = self.lock();
        if let Some(g) = self.host.and_then(|h| groups.get(h)) {
            g.compose_regions(image, ambassadors);
        }
    }

    /// Only the member who runs the area reports another member's kills. Resolve
    /// under the membership lock so a migration or slot reuse cannot redirect XP.
    /// Whether a member took them.
    pub(crate) fn report_step_kill(&self, player: [u8; 8], of: Vec<u32>) -> bool {
        let mut groups = self.lock();
        let Some(g) = self.host.and_then(|h| groups.groups.get_mut(&h)) else { return false };
        if self.slot.is_none() || g.runner() != self.slot { return false; }
        let Some(m) = g.members.values_mut().find(|m| m.conn != self.conn
            && crate::scoreboard_rows::native_identity(&m.identity) == Some(player))
        else { return false };
        m.step_kills.push(of);
        true
    }

    pub(crate) fn take_step_kills(&self, player: [u8; 8]) -> Vec<Vec<u32>> {
        let mut groups = self.lock();
        let Some(g) = self.host.and_then(|h| groups.groups.get_mut(&h)) else { return Vec::new() };
        self.slot.and_then(|s| g.members.get_mut(&s))
            .filter(|m| m.conn == self.conn && crate::scoreboard_rows::native_identity(&m.identity) == Some(player))
            .map_or_else(Vec::new, |m| std::mem::take(&mut m.step_kills))
    }

    pub fn is_physics_host(&self) -> bool {
        match (self.host, self.slot) {
            (Some(h), Some(s)) => self.lock().get(h).and_then(InstanceGroup::physics_host) == Some(s),
            _ => false,
        }
    }

    pub fn peers(&self) -> Vec<(usize, u64, u64, bool)> {
        self.host.map(|h| self.lock().peers(h)).unwrap_or_default()
    }
}

impl Drop for GroupLink {
    fn drop(&mut self) {
        if let Some(h) = self.host {
            let m = self.lock().leave(h, self.conn);
            tracing::info!("shared instance {h:#018x}: connection {} left{}", self.conn,
                m.map(|m| format!(", physics host {:?} -> {:?}", m.from, m.to)).unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic join request: identity `{machine, player, account, character, fireteam}` at
    /// `+0x10`, properties at `+0x38` with the fireteam id at `+0xA0`, the host at `+0x08`.
    fn join_request(host: u64, account: u64, fireteam: u64) -> Vec<u8> {
        let mut b = vec![0u8; 0x100];
        b[0..4].copy_from_slice(&(account as u32).to_le_bytes());
        b[8..16].copy_from_slice(&host.to_le_bytes());
        b[0x10..0x18].copy_from_slice(&(account ^ 0x5555).to_le_bytes()); // machine
        b[0x18..0x20].copy_from_slice(&(account ^ 0xAAAA).to_le_bytes()); // player
        b[0x20..0x28].copy_from_slice(&account.to_le_bytes());
        b[0x28..0x30].copy_from_slice(&(account + 0x100).to_le_bytes());
        b[0x30..0x38].copy_from_slice(&fireteam.to_le_bytes());
        b[0x38] = 3;
        b[0x38 + 0xA0..0x38 + 0xA8].copy_from_slice(&fireteam.to_le_bytes());
        b
    }

    const HOST: u64 = 0xD1A0_0000_0000_0001;

    fn solo_image(req: &[u8]) -> Vec<u8> {
        RM::solo(req).unwrap().image
    }

    fn member_account(image: &[u8], slot: usize) -> u64 {
        let o = RM::MEMBERS + slot * RM::MEMBER_STRIDE + 0x10;
        u64::from_le_bytes(image[o..o + 8].try_into().unwrap())
    }

    fn mask(image: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(image[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn pvp_fill_includes_other_fireteams_and_stays_inside_one_host() {
        let groups = InstanceGroups::shared();
        let mut lead = GroupLink::new(groups.clone(), 1);
        let mut guest = GroupLink::new(groups.clone(), 2);
        let mut other = GroupLink::new(groups.clone(), 3);
        lead.join(1, &join_request(HOST, 1, 11)).unwrap();
        guest.join(1, &join_request(HOST, 2, 22)).unwrap();
        other.join(2, &join_request(HOST + 1, 3, 33)).unwrap();
        guest.pvp_seats(12);
        assert_eq!(lead.with_group(|g, _| g.bot_seats().len()), Some(0));
        lead.pvp_seats(6);
        assert_eq!(guest.with_group(|g, _| g.bot_seats().len()), Some(4));
        assert_eq!(other.with_group(|g, _| g.bot_seats().len()), Some(0));
    }

    #[test]
    fn bots_are_members_of_the_console_that_holds_the_simulation() {
        let groups = InstanceGroups::shared();
        let (mut a, mut b) = (GroupLink::new(groups.clone(), 1), GroupLink::new(groups, 2));
        let (ra, rb) = (join_request(HOST, 0xA1, 0xF1), join_request(HOST, 0xB2, 0xF1));
        a.join(1, &ra).unwrap();
        b.join(1, &rb).unwrap();
        let mut image = solo_image(&ra);
        assert!(a.compose(&mut image));
        let before = image.clone();
        assert!(a.set_bots(4) && !a.set_bots(4), "two people and two bots");
        assert!(b.take_changed(), "the others are told");
        assert!(a.compose(&mut image));
        assert_eq!(mask(&image, RM::OCCUPANCY_MASK), 1 << 18 | 1 << 17 | 0b11);
        assert_eq!(mask(&image, RM::SIMULATION_OCCUPANCY_MASK), 1 << 18 | 1 << 17 | 0b11);
        let member = |image: &[u8], s: usize| image[RM::MEMBERS + s * RM::MEMBER_STRIDE..][..RM::MEMBER_STRIDE].to_vec();
        assert_eq!((member(&image, 0), member(&image, 1)), (member(&before, 0), member(&before, 1)), "the players are listed as before");
        for (slot, n) in [(18, 0), (17, 1)] {
            let (m, lead) = (member(&image, slot), member(&image, 0));
            assert_eq!(m[..8], lead[..8], "the machine of the console that plays it");
            for (k, id) in bot_ids(n).into_iter().enumerate() {
                assert_eq!(m[8 + 8 * k..16 + 8 * k], id.to_le_bytes());
            }
            assert_eq!(m[0x20..], lead[0x20..], "its fireteam and what else that member says");
        }
        assert_eq!(a.fireteam_size(), 2, "a bot is nobody who could launch something or be waited for");
        a.answered_request(3);
        assert!(a.compose(&mut image));
        for slot in [0, 17, 18] {
            assert_eq!(member(&image, slot)[RM::MEMBER_PROPERTIES + RM::MEMBER_REQUEST_TOKEN], 3, "member {slot}");
        }
        drop(a);
        assert!(b.compose(&mut image));
        assert_eq!(mask(&image, RM::OCCUPANCY_MASK), 0b10, "the bots left with the console that played them");
    }

    #[test]
    fn a_public_area_is_run_by_somebody_who_is_in_it() {
        let groups = InstanceGroups::shared();
        let (mut a, mut b, mut c) = (GroupLink::new(groups.clone(), 1), GroupLink::new(groups.clone(), 2), GroupLink::new(groups.clone(), 3));
        for (l, n) in [(&mut a, 0xA1), (&mut b, 0xB2), (&mut c, 0xC3)] {
            l.join(1, &join_request(HOST, n, 0xF1)).unwrap();
        }
        let now = Instant::now();
        let runs = |l: [&GroupLink; 3]| l.map(|l| l.runs_the_area());
        a.set_home(56);
        b.in_area(56, now);
        assert_eq!(runs([&a, &b, &c]), [true, false, false], "the first is still on its way");
        a.in_area(56, now);
        c.in_area(104, now);
        a.in_area(104, now);
        assert_eq!(runs([&a, &b, &c]), [false, true, false], "it walked on, the second stays");
        assert_eq!(groups.lock().unwrap().get(HOST).unwrap().physics_host(), a.slot(), "the session's host stays who it was");
        a.in_area(56, now);
        assert_eq!(runs([&a, &b, &c]), [false, true, false], "back: the other keeps it");
        b.in_area(104, now);
        assert_eq!(runs([&a, &b, &c]), [true, false, false]);
        a.in_area(104, now);
        assert_eq!(runs([&a, &b, &c]), [true, false, false], "nobody there: as it was");
        b.in_area(56, now);
        assert_eq!(runs([&a, &b, &c]), [false, true, false]);
        drop(b);
        assert_eq!(runs([&a, &a, &c]), [true, true, false], "it left");
    }

    #[test]
    fn what_a_member_leaves_behind_goes_to_one_who_is_there() {
        let groups = InstanceGroups::shared();
        let (mut a, mut b, mut c) = (GroupLink::new(groups.clone(), 1), GroupLink::new(groups.clone(), 2), GroupLink::new(groups, 3));
        for (l, n) in [(&mut a, 0xA1), (&mut b, 0xB2), (&mut c, 0xC3)] {
            l.join(1, &join_request(HOST, n, 0xF1)).unwrap();
        }
        let now = Instant::now();
        let later = |s| now + std::time::Duration::from_secs(s);
        a.set_hands_over(true);
        let mut left = EntitySlotMask::empty();
        left.set(9);
        a.in_area(104, now);
        b.in_area(56, now);
        a.let_go(7, &EntitySlotMask::empty(), now); // it had every area
        c.in_area(104, now);
        assert_eq!(a.abandon_slots(13, &left), c.slot(), "not the earlier one elsewhere");
        let none = EntitySlotMask::empty();
        let claims = |l: &GroupLink| match &l.take_slot_orders()[..] {
            [SlotOrder::Claim { epoch, slots }] => (*epoch, slots.clone()),
            o => panic!("{o:?}"),
        };
        assert_eq!([claims(&a), claims(&b), claims(&c)], [(1, none.clone()), (1, none.clone()), (1, left.clone())]);
        a.in_area(56, now);
        assert!(c.slot_orders_due(), "the first one had the area: his game says first what it had there");
        a.let_go(13, &none, now);
        assert!(!c.slot_orders_due());
        assert_eq!(c.abandon_slots(13, &left), c.slot(), "nobody else there: itself");
        assert_eq!([claims(&a), claims(&b), claims(&c)], [(2, none.clone()), (2, none.clone()), (2, left.clone())]);
        // The enemies of an area are named as it is let go of, a moment before its player is out of it. Nobody else is there:
        // his own game carries on with them, and the next one who comes gets them from it.
        c.let_go(13, &left, now);
        assert!(![&a, &b, &c].iter().any(|l| l.slot_orders_due()));
        c.in_area(56, now);
        assert_eq!([claims(&a), claims(&b), claims(&c)], [(3, none.clone()), (3, none.clone()), (3, left.clone())]);
        b.in_area(104, later(3));
        assert!(b.slot_orders_due() && !c.slot_orders_due(), "not before the other game let go");
        c.let_go(13, &left, later(3));
        assert_eq!([claims(&a), claims(&b), claims(&c)], [(4, none.clone()), (4, left.clone()), (4, none.clone())]);
        assert!(!b.slot_orders_due());
        // Somebody is: he carries on at once.
        a.in_area(104, later(6));
        b.let_go(13, &left, later(6));
        assert!(!a.slot_orders_due(), "its player is still in it");
        b.in_area(56, later(6));
        assert_eq!([claims(&a), claims(&b), claims(&c)], [(5, left), (5, none.clone()), (5, none.clone())]);
        // One leaves the instance: all he had, for one who is where he was.
        a.in_area(56, later(9));
        drop(b);
        assert_eq!([claims(&a), claims(&c)], [(6, entity_mask(1)), (6, none)]);
    }

    #[test]
    fn a_refused_join_still_leaves_the_old_instance() {
        let groups = InstanceGroups::shared();
        for n in 0..MEMBER_CAPACITY as u64 {
            groups.lock().unwrap().join(HOST + 1, 100 + n, &join_request(HOST + 1, 0x100 + n, 0xF1)).unwrap();
        }
        let mut a = GroupLink::new(groups.clone(), 1);
        a.join(HOST, &join_request(HOST, 0xA1, 0xF2)).unwrap();
        assert!(a.join(HOST, &join_request(HOST + 1, 0xA1, 0xF2)).is_err());
        assert!(groups.lock().unwrap().get(HOST).is_none(), "no ghost member");
        assert_eq!((a.host(), a.slot()), (None, None));
        assert!(a.runs_the_area(), "it is served alone");
    }

    #[test]
    fn a_joining_friend_takes_a_bots_place() {
        let groups = InstanceGroups::shared();
        let (mut a, mut b) = (GroupLink::new(groups.clone(), 1), GroupLink::new(groups, 2));
        let ra = join_request(HOST, 0xA1, 0xF1);
        a.join(1, &ra).unwrap();
        assert!(a.set_bots(6));
        let listed = |a: &GroupLink| {
            let mut image = solo_image(&ra);
            assert!(a.compose(&mut image));
            mask(&image, RM::OCCUPANCY_MASK)
        };
        assert_eq!(listed(&a), 0b11111 << 14 | 1);
        b.join(1, &join_request(HOST, 0xB2, 0xF1)).unwrap();
        assert_eq!(listed(&a), 0b1111 << 15 | 0b11);
        assert!(a.set_bots(19));
        assert_eq!(listed(&a).count_ones(), 2 + MOST_BOTS as u32);
    }

    #[test]
    fn a_bot_gives_its_seat_to_a_player() {
        let mut g = InstanceGroups::default();
        for n in 0..18 {
            g.join(HOST, n, &join_request(HOST, 0x100 + n, 0xF1)).unwrap();
        }
        assert!(g.set_bots(19, (0x100u64 ^ 0x5555).to_le_bytes()));
        assert_eq!(g.get(HOST).unwrap().bot_seats(), [(18, 0)]);
        g.join(HOST, 50, &join_request(HOST, 0x500, 0xF1)).unwrap();
        assert!(g.get(HOST).unwrap().bot_seats().is_empty());
        g.join(HOST + 1, 60, &join_request(HOST + 1, 0x600, 0xF2)).unwrap();
        assert!(g.get(HOST + 1).unwrap().bot_seats().is_empty(), "somebody else holds that one");
        g.join(HOST + 2, 61, &join_request(HOST + 2, 0x100, 0xF1)).unwrap();
        assert_eq!(g.get(HOST + 2).unwrap().bot_seats().len(), MOST_BOTS, "an instance that comes later has them too");
    }

    #[test]
    fn two_clients_in_one_instance_see_the_same_membership() {
        let groups = InstanceGroups::shared();
        let ra = join_request(HOST, 0xA, 0xF17E_0000_0000_0001);
        let rb = join_request(HOST, 0xB, 0xF17E_0000_0000_0001);
        let mut a = GroupLink::new(groups.clone(), 1);
        let mut b = GroupLink::new(groups.clone(), 2);
        let (ha, ja) = a.join(0x1111, &ra).unwrap();
        let (hb, jb) = b.join(0x2222, &rb).unwrap();
        assert_eq!((ha, hb), (HOST, HOST), "both named the same host, so they share it");
        assert_eq!((ja.slot, jb.slot), (0, 1));
        assert!(a.is_physics_host() && !b.is_physics_host());
        let mut ia = solo_image(&ra);
        let mut ib = solo_image(&rb);
        assert!(a.compose(&mut ia) && b.compose(&mut ib));
        assert_eq!(ia, ib, "one membership, the same bytes for every member");
        assert_eq!((member_account(&ia, 0), member_account(&ia, 1)), (0xA, 0xB));
        assert_eq!(mask(&ia, RM::OCCUPANCY_MASK), 0b11);
        assert_eq!(mask(&ia, RM::SIMULATION_OCCUPANCY_MASK), 0b11);
        assert_eq!(&ia[RM::ACKNOWLEDGED_SESSION_HOST..RM::ACKNOWLEDGED_SESSION_HOST + 8], &ra[0x10..0x18], "A's identity: the physics host");
        // Each member's own fireteam id travels in its own properties.
        let fo = RM::MEMBERS + RM::MEMBER_STRIDE + RM::MEMBER_PROPERTIES + 0xA0;
        assert_eq!(u64::from_le_bytes(ia[fo..fo + 8].try_into().unwrap()), 0xF17E_0000_0000_0001);
        // A saw B arrive.
        assert!(a.take_changed());
        assert!(!a.take_changed());
        assert_eq!(a.peers().len(), 2);
    }

    #[test]
    fn an_identity_update_fills_in_the_fireteam_id_for_everyone() {
        let groups = InstanceGroups::shared();
        let (ra, rb) = (join_request(HOST, 0xA, 0), join_request(HOST, 0xB, 0));
        let (mut a, mut b) = (GroupLink::new(groups.clone(), 1), GroupLink::new(groups.clone(), 2));
        a.join(0, &ra).unwrap();
        b.join(0, &rb).unwrap();
        a.take_changed();
        let update = join_request(HOST, 0xB, 0xF17E)[0x10..0x38].to_vec();
        b.on_identity_update(&update);
        let mut image = solo_image(&ra);
        assert!(a.take_changed() && a.compose(&mut image));
        let member = &image[RM::MEMBERS + RM::MEMBER_STRIDE..];
        assert_eq!(member[..RM::IDENTITY_SIZE], update[..]);
        let fo = RM::MEMBER_PROPERTIES + 0xA0;
        assert_eq!(member[fo..fo + 8], 0xF17E_u64.to_le_bytes());
        // Sent again, short, or naming another machine: nothing changes.
        b.on_identity_update(&update);
        b.on_identity_update(&update[..8]);
        b.on_identity_update(&join_request(HOST, 0xC, 1)[0x10..0x38]);
        assert!(!a.take_changed());
    }

    #[test]
    fn a_member_is_in_the_world_once_it_reports_its_area() {
        let groups = InstanceGroups::shared();
        let (ra, rb) = (join_request(HOST, 0xA, 1), join_request(HOST, 0xB, 1));
        let (mut a, mut b) = (GroupLink::new(groups.clone(), 1), GroupLink::new(groups.clone(), 2));
        a.join(0, &ra).unwrap();
        b.join(0, &rb).unwrap();
        a.take_changed();
        let mut image = solo_image(&ra);
        a.arrived();
        assert!(a.take_changed() && a.compose(&mut image));
        assert_eq!(mask(&image, RM::IN_WORLD_MASK), 0b01);
        a.arrived();
        assert!(!a.take_changed(), "one report is enough");
        b.arrived();
        assert!(a.take_changed() && a.compose(&mut image));
        assert_eq!(mask(&image, RM::IN_WORLD_MASK), 0b11);
        // Joining again starts over.
        b.join(0, &rb).unwrap();
        assert!(a.compose(&mut image));
        assert_eq!(mask(&image, RM::IN_WORLD_MASK), 0b01);
    }

    #[test]
    fn an_announced_peer_is_listed_before_it_joins_and_takes_its_place() {
        let groups = InstanceGroups::shared();
        let (ra, rb) = (join_request(HOST, 0xA, 1), join_request(HOST, 0xB, 1));
        let id = |r: &[u8]| -> Identity { r[0x10..0x38].try_into().unwrap() };
        let mut a = GroupLink::new(groups.clone(), 1);
        a.reserve_startup(HOST, &[id(&ra), id(&rb)]);
        a.launch(HOST, 410, 131);
        let other = GroupLink::new(groups.clone(), 9);
        assert_eq!((other.launched_map(HOST, 410), other.launched_map(HOST, 401)), (Some(131), None), "every member learns the map");
        assert_eq!(a.join(0, &ra).unwrap().1.slot, 0);
        let mut image = solo_image(&ra);
        assert!(a.compose(&mut image));
        assert_eq!(mask(&image, RM::OCCUPANCY_MASK), 0b11, "B is listed");
        assert_eq!(mask(&image, RM::SIMULATION_OCCUPANCY_MASK), 0b01, "and not simulated yet");
        assert_eq!(member_account(&image, 1), 0xB);
        // A stranger does not take B's place; B does.
        let mut c = GroupLink::new(groups.clone(), 3);
        assert_eq!(c.join(0, &join_request(HOST, 0xC, 2)).unwrap().1.slot, 2);
        let mut b = GroupLink::new(groups.clone(), 2);
        assert_eq!(b.join(0, &rb).unwrap().1.slot, 1);
        // udt 12 holds another place, udt 13 gives it up again.
        let d = id(&join_request(HOST, 0xD, 1));
        let mut ask = vec![0u8; 0x330];
        ask[8] = 1;
        ask[0x10..0x38].copy_from_slice(&d);
        a.on_reservation_message(12, &ask);
        assert!(a.compose(&mut image));
        assert_eq!(mask(&image, RM::OCCUPANCY_MASK), 0b1111);
        let mut release = vec![0u8; 0x10];
        release[8..].copy_from_slice(&d[..8]);
        a.on_reservation_message(13, &release);
        assert!(a.compose(&mut image));
        assert_eq!(mask(&image, RM::OCCUPANCY_MASK), 0b111);
    }

    #[test]
    fn members_share_one_region_table_with_a_token_each() {
        let groups = InstanceGroups::shared();
        let (mut a, mut b) = (GroupLink::new(groups.clone(), 1), GroupLink::new(groups.clone(), 2));
        let ra = join_request(HOST, 0xA, 1);
        a.join(0, &ra).unwrap();
        let session = vec![7u8; RM::PAH_ADVERTISED_SESSION_LEN];
        let mut view = RegionView { region: 56, token: 3, standing: None, public: true, threshold: true, sessions: vec![(56, session.clone(), 0x33)] };
        a.share_region(Some(view.clone()));
        let untouched = solo_image(&ra);
        let mut image = untouched.clone();
        a.compose_regions(&mut image);
        assert_eq!(image, untouched, "a player alone keeps the record their connection built");

        b.join(0, &join_request(HOST, 0xB, 1)).unwrap();
        assert!(a.take_changed());
        b.share_region(Some(RegionView { region: 56, token: 1, standing: None, public: true, threshold: false, sessions: vec![] }));
        assert!(a.take_changed(), "A re-publishes when B's area changes");
        groups.lock().unwrap().get(HOST).unwrap().compose_regions(&mut image, true);
        let record = |image: &[u8], i: usize| image[RM::PAH_REGIONS + i * RM::PAH_REGION_STRIDE..][..RM::PAH_REGION_STRIDE].to_vec();
        let id = |r: &[u8]| u32::from_le_bytes(r[..4].try_into().unwrap());
        let r = record(&image, 0);
        assert_eq!((id(&r), &r[RM::PAH_PEER_TOKENS..RM::PAH_PEER_TOKENS + 2]), (56, &[3u8, 1][..]));
        assert_eq!((r[RM::PAH_AMBASSADOR_PEER], r[RM::PAH_REGION_PUBLIC], r[RM::PAH_REGION_THRESHOLD]), (0, 1, 1));
        assert_eq!(r[RM::PAH_ADVERTISED_SESSION..][..session.len()], session[..], "B is told the session A opened");
        assert_eq!(r[RM::PAH_ADVERTISED_HOST], 0x33);
        assert_eq!(id(&record(&image, 1)), u32::MAX);

        // A heads for 48 and still stands in 56: 56 keeps both tokens and the session.
        a.share_region(Some(RegionView { region: 48, token: 4, standing: Some((56, 3)), ..view.clone() }));
        groups.lock().unwrap().get(HOST).unwrap().compose_regions(&mut image, true);
        let (first, second) = (record(&image, 0), record(&image, 1));
        assert_eq!((id(&first), id(&second)), (48, 56));
        assert_eq!((first[RM::PAH_PEER_TOKENS], first[RM::PAH_PEER_TOKENS + 1]), (4, 0));
        assert_eq!(second[RM::PAH_PEER_TOKENS..][..2], [3, 1]);
        assert_eq!((second[RM::PAH_REGION_PUBLIC], second[RM::PAH_ADVERTISED_HOST]), (1, 0x33));

        // A moves on: two records, and B's area keeps the session A left open.
        view.region = 48;
        a.share_region(Some(view));
        groups.lock().unwrap().get(HOST).unwrap().compose_regions(&mut image, true);
        let (first, second) = (record(&image, 0), record(&image, 1));
        assert_eq!((id(&first), id(&second), id(&record(&image, 2))), (48, 56, u32::MAX));
        assert_eq!((second[RM::PAH_PEER_TOKENS], second[RM::PAH_PEER_TOKENS + 1], second[RM::PAH_AMBASSADOR_PEER]), (0, 1, 1));
        assert_eq!(second[RM::PAH_ADVERTISED_HOST], 0x33);
    }

    #[test]
    fn a_leaving_physics_host_migrates_to_the_earliest_member_and_the_slot_is_reused() {
        let groups = InstanceGroups::shared();
        let mut a = GroupLink::new(groups.clone(), 1);
        let mut b = GroupLink::new(groups.clone(), 2);
        let mut c = GroupLink::new(groups.clone(), 3);
        a.join(0, &join_request(HOST, 0xA, 1)).unwrap();
        b.join(0, &join_request(HOST, 0xB, 1)).unwrap();
        c.join(0, &join_request(HOST, 0xC, 2)).unwrap();
        let before = groups.lock().unwrap().generation(HOST);
        drop(a);
        assert_eq!(groups.lock().unwrap().get(HOST).unwrap().physics_host(), Some(1), "B joined next");
        assert!(groups.lock().unwrap().generation(HOST) > before);
        assert!(b.is_physics_host() && b.take_changed() && c.take_changed());
        // A reconnects: a new connection, the free slot 0, and no host change.
        let mut a2 = GroupLink::new(groups.clone(), 4);
        let (_, j) = a2.join(0, &join_request(HOST, 0xA, 1)).unwrap();
        assert_eq!((j.slot, j.physics_host, j.migration), (0, Some(1), None));
        let mut img = solo_image(&join_request(HOST, 0xA, 1));
        a2.compose(&mut img);
        assert_eq!(mask(&img, RM::OCCUPANCY_MASK), 0b111);
        assert_eq!(&img[RM::ACKNOWLEDGED_SESSION_HOST..RM::ACKNOWLEDGED_SESSION_HOST + 8], &join_request(HOST, 0xB, 1)[0x10..0x18]);
        drop((b, c, a2));
        assert!(groups.lock().unwrap().get(HOST).is_none(), "an empty instance is forgotten");
    }

    #[test]
    fn claims_are_granted_only_to_an_unheld_role_and_the_host_may_elect() {
        let mut g = InstanceGroups::default();
        g.join(HOST, 1, &join_request(HOST, 0xA, 1)).unwrap();
        g.join(HOST, 2, &join_request(HOST, 0xB, 1)).unwrap();
        assert!(!g.claim_physics_host(HOST, 2), "A holds it");
        assert!(g.claim_physics_host(HOST, 1));
        assert_eq!(g.elect(HOST, 1), Some(Migration { from: Some(0), to: Some(1) }));
        assert_eq!(g.elect(HOST, 1), None);
        assert_eq!(g.leave(HOST, 2), Some(Migration { from: Some(1), to: Some(0) }));
        assert!(!g.claim_physics_host(0x9, 1));
    }

    #[test]
    fn different_hosts_are_different_instances_and_capacity_is_twenty() {
        let mut g = InstanceGroups::default();
        g.join(HOST, 1, &join_request(HOST, 0xA, 1)).unwrap();
        g.join(HOST + 1, 2, &join_request(HOST + 1, 0xB, 2)).unwrap();
        assert_eq!(g.peers(HOST).len(), 1);
        assert_eq!(g.peers(HOST + 1)[0].0, 0, "slot 0 of its own instance");
        for c in 3..3 + 19 {
            g.join(HOST, c, &join_request(HOST, c, 1)).unwrap();
        }
        assert_eq!(g.join(HOST, 99, &join_request(HOST, 99, 1)), Err(GroupError::Full { host: HOST }));
        assert!(matches!(g.join(HOST, 100, &[0u8; 0x20]), Err(GroupError::ShortJoinRequest(0x20))));
        // A re-join on the same connection keeps its slot.
        let j = g.join(HOST, 1, &join_request(HOST, 0xA, 1)).unwrap();
        assert_eq!(j.slot, 0);
    }

    #[test]
    fn entity_ranges_follow_the_peer_slot() {
        assert_eq!(entity_range(0), 0..500);
        assert_eq!(entity_range(1), 500..1000);
        assert_eq!(entity_range(19), 9500..10000);
        assert_eq!(entity_mask(1).count(), 500);
        assert!(entity_mask(1).get(500) && !entity_mask(1).get(499));
        assert_eq!(requested_host(&join_request(HOST, 1, 1)), Some(HOST));
        assert_eq!(requested_host(&join_request(0, 1, 1)), None);
    }

    /// ⭐ The hook end to end: two activity instances (two connections) whose clients name the
    /// same host get one membership with both members, each its own entity range, and the first
    /// sees the second arrive and leave through its own membership re-publish.
    #[test]
    fn two_connections_through_activity_instances_share_membership() {
        use crate::messages::{AhMessage, ClientMessage};
        use crate::state::ActivityInstance;
        use std::time::{Duration, Instant};
        let groups = InstanceGroups::shared();
        let now = Instant::now();
        let mut a = ActivityInstance::new(HOST, "d1ah-a", now);
        let mut b = ActivityInstance::new(HOST + 7, "d1ah-b", now);
        a.set_group(GroupLink::new(groups.clone(), 0));
        b.set_group(GroupLink::new(groups.clone(), 1));
        let join = |i: &mut ActivityInstance, account: u64| {
            i.on_connect(now);
            i.on_client_message(&ClientMessage::JoinRequest { struct_image: join_request(HOST, account, 0xF17E_0000_0000_0001) }, now)
        };
        let membership = |pushes: &[crate::push::AhPush]| pushes.iter().find_map(|p| match &p.message {
            AhMessage::ReplicateMembership(m) => Some(m.image.clone()),
            _ => None,
        });
        let grant = |pushes: &[crate::push::AhPush]| pushes.iter().find_map(|p| match &p.message {
            AhMessage::EntitySlotsAllocated(m) => Some(m.clone()),
            _ => None,
        });
        let pa = join(&mut a, 0xA);
        let pb = join(&mut b, 0xB);
        assert_eq!(b.ah_id(), HOST, "B presents the host it joined");
        assert!(pb.iter().all(|p| p.recipient_id == HOST));
        assert_eq!(grant(&pa).unwrap().count(), 500);
        let gb = grant(&pb).unwrap();
        assert!(gb.get(500) && gb.get(999) && !gb.get(0) && !gb.get(1000), "B's range is its slot's");
        let mb = membership(&pb).unwrap();
        assert_eq!(mask(&mb, RM::OCCUPANCY_MASK), 0b11);
        assert_eq!((member_account(&mb, 0), member_account(&mb, 1)), (0xA, 0xB));
        // A's next membership poll re-publishes with B in it.
        let later = now + Duration::from_millis(10);
        let ma = match a.membership_due(later).expect("A re-publishes").message {
            AhMessage::ReplicateMembership(m) => m.image,
            _ => unreachable!(),
        };
        assert_eq!(&ma[RM::MEMBERS..RM::SIMULATION_OCCUPANCY_MASK + 8], &mb[RM::MEMBERS..RM::SIMULATION_OCCUPANCY_MASK + 8]);
        assert!(a.membership_due(later).is_none(), "nothing changed since");
        // B's connection closes: A is alone again and still the physics host.
        drop(b);
        let ma = match a.membership_due(later).expect("A re-publishes").message {
            AhMessage::ReplicateMembership(m) => m.image,
            _ => unreachable!(),
        };
        assert_eq!(mask(&ma, RM::OCCUPANCY_MASK), 0b01);
        assert!(a.group().unwrap().is_physics_host());
    }

    /// What a game does with the enemies of one area, as read in the 56578 executable (slot_handover.rs has the places): enough of
    /// it to walk players in and out of that area at random.
    mod doors {
        use super::*;
        use std::collections::{BTreeMap, BTreeSet, VecDeque};

        const DOOR: usize = 7;
        const TICK: u64 = 50;
        const ENEMIES: usize = 3;

        #[derive(Clone, Copy, PartialEq, Debug)]
        enum Run {
            Mine,
            Nobody,
            Other(usize),
        }

        enum Says {
            Area(usize),
            LetGo(BTreeSet<usize>),
            Abandons(BTreeSet<usize>),
            Purge(BTreeSet<usize>),
        }

        enum Hears {
            Order(SlotOrder),
            Authority(bool),
        }

        struct Game {
            link: GroupLink,
            area: usize,
            loaded: Option<u64>, // since when he is out of it
            granted: bool,
            linked: bool,
            guest: bool,
            renew: Option<u64>,
            epoch: u8,
            pool: VecDeque<usize>,
            sees: BTreeMap<usize, Run>,
            up: VecDeque<(u64, Says)>,
            down: VecDeque<(u64, Hears)>,
        }

        fn slots(m: &EntitySlotMask) -> BTreeSet<usize> {
            (0..crate::entity::ENTITY_INDEX_COUNT).filter(|i| m.get(*i)).collect()
        }

        fn mask(s: &BTreeSet<usize>) -> EntitySlotMask {
            let mut m = EntitySlotMask::empty();
            s.iter().for_each(|i| {
                m.set(*i);
            });
            m
        }

        struct Dice(u64);
        impl Dice {
            fn roll(&mut self, n: u64) -> u64 {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                self.0 % n
            }
        }

        impl Game {
            fn new(groups: &SharedGroups, n: u64) -> Self {
                let mut link = GroupLink::new(groups.clone(), n);
                let (_, joined) = link.join(HOST, &join_request(HOST, 0xA0 + n, 0xF1)).unwrap();
                link.set_home((DOOR << 3) as u32);
                let pool = slots(&joined.entities).into_iter().collect();
                Self {
                    link, area: 1, loaded: None, granted: false, linked: false, guest: true, renew: None, epoch: joined.epoch, pool,
                    sees: BTreeMap::new(), up: VecDeque::new(), down: VecDeque::new(),
                }
            }

            fn mine(&self) -> BTreeSet<usize> {
                self.sees.iter().filter(|(_, r)| **r == Run::Mine).map(|(s, _)| *s).collect()
            }

            fn say(&mut self, now: u64, wait: u64, what: Says) {
                let at = self.up.back().map_or(0, |u| u.0).max(now + wait);
                self.up.push_back((at, what));
            }

            /// udt 32: only by a game that has the area.
            fn lets_go(&mut self, now: u64, wait: u64) {
                if std::mem::take(&mut self.granted) {
                    let mine = self.mine();
                    mine.iter().for_each(|s| {
                        self.sees.insert(*s, Run::Nobody);
                    });
                    self.linked = false;
                    self.say(now, wait, Says::LetGo(mine));
                }
            }

            fn walks(&mut self, to: usize, now: u64, wait: u64, report: u64) {
                if self.area == DOOR {
                    self.lets_go(now, wait);
                    self.loaded = Some(now);
                } else if to == DOOR {
                    self.loaded = None;
                }
                self.area = to;
                self.say(now, wait + report, Says::Area(to));
            }

            fn hears(&mut self, now: u64, wait: u64, what: Hears, mission: bool) {
                match what {
                    Hears::Authority(true) => self.granted = true,
                    Hears::Authority(false) => self.lets_go(now, wait),
                    Hears::Order(SlotOrder::Claim { epoch, slots: named }) => {
                        assert_eq!(epoch, self.epoch.wrapping_add(1));
                        self.epoch = epoch;
                        let mut gone = BTreeSet::new();
                        for s in slots(&named) {
                            match self.sees.get_mut(&s) {
                                Some(Run::Mine) => {}
                                Some(r) if mission || self.area == DOOR => *r = Run::Mine,
                                _ if self.pool.contains(&s) => {}
                                _ => {
                                    gone.insert(s);
                                }
                            }
                        }
                        if !gone.is_empty() {
                            self.say(now, wait, Says::Purge(gone));
                        }
                    }
                    Hears::Order(SlotOrder::Purge { epoch, slots: named }) => {
                        assert_eq!(epoch, self.epoch.wrapping_add(1));
                        self.epoch = epoch;
                        for s in slots(&named) {
                            self.sees.remove(&s);
                            self.pool.retain(|p| *p != s);
                        }
                    }
                }
            }
        }

        /// Every enemy that somebody in the area sees is run by the one game that has the area, and there are as many as asked for.
        fn walk(seed: u64, players: u64, mission: bool, dropouts: bool) -> Result<(), String> {
            let start = Instant::now();
            let at = |ms: u64| start + std::time::Duration::from_millis(ms);
            let groups = InstanceGroups::shared();
            let mut dice = Dice(seed * 0x9E37_79B9 + 1);
            let mut games: Vec<Option<Game>> = (0..players).map(|n| Some(Game::new(&groups, n + 1))).collect();
            let mut back = vec![0u64; players as usize];
            let end = 60_000;
            // The last ones to walk stay in the area, long enough for everything to arrive.
            for now in (0..end + 6000).step_by(TICK as usize) {
                for n in 0..games.len() {
                    let wait = dice.roll(3) * TICK;
                    if games[n].is_none() && (now >= back[n] || now >= end) {
                        games[n] = Some(Game::new(&groups, n as u64 + 1));
                    }
                    let Some(g) = games[n].as_mut() else { continue };
                    if now < end {
                        if dropouts && dice.roll(600) == 0 {
                            games[n] = None;
                            back[n] = now + dice.roll(8000);
                            let slot = n;
                            games.iter_mut().flatten().for_each(|o| o.sees.values_mut().filter(|r| **r == Run::Other(slot)).for_each(|r| *r = Run::Nobody));
                            continue;
                        }
                        if dice.roll(if g.area == DOOR { 60 } else { 40 }) == 0 {
                            let to = if g.area == DOOR { 1 } else { DOOR };
                            g.walks(to, now, wait, dice.roll(11) * TICK);
                        }
                    } else if now == end && g.area != DOOR {
                        g.walks(DOOR, now, wait, 0);
                    }
                    // The area is unloaded some time after he left it.
                    if g.loaded.is_some_and(|t| now > t + 3000 + dice.roll(6000)) {
                        g.loaded = None;
                        let mine = g.mine();
                        g.sees.clear();
                        if !mine.is_empty() {
                            g.say(now, wait, Says::Abandons(mine));
                        }
                    }
                    // The host.
                    while g.up.front().is_some_and(|u| u.0 <= now) {
                        match g.up.pop_front().unwrap().1 {
                            Says::Area(a) => g.link.in_area((a << 3) as u32, at(now)),
                            Says::LetGo(s) => {
                                g.link.let_go(DOOR, &mask(&s), at(now));
                                g.renew = Some(now + 400);
                            }
                            Says::Abandons(s) => {
                                g.link.abandon_slots(DOOR, &mask(&s));
                            }
                            Says::Purge(s) => g.link.purge_slots(&mask(&s)),
                        }
                    }
                    g.link.set_hands_over(true);
                    g.link.tick(at(now));
                    let push = |g: &mut Game, h| {
                        let t = g.down.back().map_or(0, |d| d.0).max(now + wait);
                        g.down.push_back((t, h));
                    };
                    for o in g.link.take_slot_orders() {
                        push(g, Hears::Order(o));
                    }
                    if !g.link.slot_orders_due() {
                        let runs = g.link.runs_the_area();
                        if runs && g.guest {
                            (g.guest, g.renew) = (false, None);
                            push(g, Hears::Authority(true));
                        } else if !runs && !g.guest {
                            (g.guest, g.renew) = (true, None);
                            push(g, Hears::Authority(false));
                        } else if g.renew.is_some_and(|t| t <= now) {
                            g.renew = None;
                            if !g.guest {
                                push(g, Hears::Authority(true));
                            }
                        }
                    }
                    // The game.
                    while g.down.front().is_some_and(|d| d.0 <= now) {
                        let what = g.down.pop_front().unwrap().1;
                        g.hears(now, wait, what, mission);
                    }
                    if g.area == DOOR && g.granted && !g.linked {
                        g.linked = true;
                        if g.pool.len() < 20 {
                            g.pool.extend(slots(&g.link.more_slots(50).unwrap()));
                        }
                        for _ in g.mine().len()..ENEMIES {
                            let s = g.pool.pop_front().unwrap();
                            g.sees.insert(s, Run::Mine);
                        }
                    }
                }
                // Between the games at the same epoch: what one runs, the others see, unless they run it themselves.
                for n in 0..games.len() {
                    let Some((mine, epoch)) = games[n].as_ref().map(|g| (g.mine(), g.epoch)) else { continue };
                    for (_, o) in games.iter_mut().enumerate().filter(|(o, _)| *o != n) {
                        let Some(o) = o.as_mut().filter(|o| o.epoch == epoch && (o.area == DOOR || o.loaded.is_some())) else { continue };
                        for s in &mine {
                            if o.sees.get(s) != Some(&Run::Mine) {
                                o.sees.insert(*s, Run::Other(n));
                            }
                        }
                    }
                }
            }
            for (n, g) in games.iter().enumerate() {
                let g = g.as_ref().unwrap();
                let runs = |s: &usize, o: usize| games[o].as_ref().unwrap().sees.get(s) == Some(&Run::Mine);
                let frozen = g.sees.iter().filter(|(s, r)| match r {
                    Run::Mine => !g.link.runs_the_area(),
                    Run::Nobody => true,
                    Run::Other(o) => !runs(s, *o),
                });
                if frozen.clone().count() > 0 || g.sees.len() != ENEMIES {
                    return Err(format!("seed {seed}, {players} players, mission {mission}: player {n} sees {:?}", g.sees));
                }
            }
            Ok(())
        }

        #[test]
        fn nobody_stands_still_whoever_walks_in_and_out() {
            for (players, mission, dropouts) in [(1, false, false), (1, true, false), (2, false, false), (2, true, false), (3, false, false), (3, true, false), (3, false, true), (3, true, true)] {
                let bad: Vec<_> = (1..=SEEDS).filter_map(|seed| walk(seed, players, mission, dropouts).err()).collect();
                assert!(bad.is_empty(), "{} of {SEEDS}: {}", bad.len(), bad[0]);
            }
        }

        const SEEDS: u64 = 150;
    }
}
