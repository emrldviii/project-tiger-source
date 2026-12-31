// SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
// SPDX-License-Identifier: GPL-2.0-or-later

//! When and where the public events of the patrol areas come (`D1_AH_PUBLIC_AMBIENT`), by the clock on the wall.
//!
//! Bungie never published its schedule. Where this one comes from:
//!
//! - **Players' timers** of 2014 and 2015 (<https://arkahnx.technology/destiny/>, still running; the lists of destinypublicevents.com
//!   and Destinypedia agree with it to some minutes): each area has one or two windows of four minutes in the hour, [`AREAS`]. Their
//!   notes: an event may also not come, and which kind comes changes, also to a fight that is none (two factions, Pikes).
//! - **Ours**: the minute in the window, that one in four stays away ([`COMES`]), that every kind an area has is as likely as the
//!   others, the windows of an area the timers do not have, and how long a late player still finds one ([`STAYS`]).
//!
//! The live captures of 2026 had an instance's first event 463 and 472 s after the instance started, so in them it went by the
//! instance and not by the clock. An instance here starts as its first player walks in, and lives while somebody is in it: by its own
//! age every event would come eight minutes after one's arrival, and never elsewhere.
//!
//! **The Taken invade** ([`INVADED`]) beside all this, more often and with no clock of their own that players knew. Their notes: every five
//! to ten minutes; two of the 2026 captures had them 61 and 27 s after the instance's start, a third one during a public event. Ours: at
//! most one in every twelve minutes, one in four of them stays away, and none while a public event of the area is due (the game has 40
//! enemies out at a time in an area).
//!
//! All of it follows from the hour and the area alone ([`slots`]): every host says the same, before and after a restart, and whoever
//! wants to know what comes where can ask without an instance.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One patrol area: the bundle of its events, its windows (the minute of the hour each opens) and its events by kind, each with the
/// names of its rows and how many there are of them (the content's; a test holds them against the scripts).
#[derive(Debug, PartialEq, Eq)]
pub struct Area {
    pub bundle: u32,
    pub name: &'static str,
    pub windows: &'static [u64],
    pub kinds: &'static [(&'static str, &'static [(&'static str, u32)])],
}

const CREWS: &str = "Defeat the Extraction Crews";
const WARSAT: &str = "Defend the Warsat";
const WALKER: &str = "Destroy the Fallen Walker";
const TARGET: &str = "Eliminate the Target";
const VEX: &str = "Prevent Vex Sacrifices";
/// Not a public event to the players, but it comes in the place of one (their notes).
const FIGHT: &str = "The enemy is moving against each other";
/// Nor is this one.
const PIKES: &str = "A roving band of Pikes";

/// How long a window is open (players' timers).
const WINDOW: u64 = 4 * 60;
/// Open value (ours): of so many windows one stays empty.
const COMES: u64 = 4;
/// Open value (ours): who comes into an area no later than this after its event was due still has it, from its beginning.
const STAYS: u64 = 4 * 60;
/// Open value (ours): how long after an area's start its game has everything an event needs.
const SETTLED: Duration = Duration::from_secs(30);
/// The scripts' own pause after an event, until the patrol's enemies are back (`BACK`, tools/script-host/tools/story-gen/events.mjs).
const BACK: Duration = Duration::from_secs(60);
/// LAB: a fight of two factions and a band of Pikes have no objective to tell their end by, so this is how long they go on at most
/// (`STAGES`, `ROAMS` and what comes before and after them, there).
const FIGHTS: Duration = Duration::from_secs(310);

pub const AREAS: &[Area] = &[
    Area {
        bundle: 0xD2C2_2DCF,
        name: "Skywatch",
        windows: &[28, 58],
        kinds: &[(WARSAT, &[("pf_event_countdown_2factions", 1)]), (FIGHT, &[("pf_event_skirmish", 1)])],
    },
    Area {
        bundle: 0x358E_BAE1,
        name: "Mothyards",
        windows: &[0, 27],
        kinds: &[
            (WARSAT, &[("pf_event_countdown_dropship_only", 2)]),
            (CREWS, &[("pf_event_dropship_multipoint_fallen", 2)]),
            (TARGET, &[("pf_event_patrol", 1)]),
        ],
    },
    Area { bundle: 0xED3C_5B0A, name: "The Steppes", windows: &[13, 44], kinds: &[(CREWS, &[("pf_event_dropship_multipoint_fallen", 2)])] },
    Area {
        bundle: 0x0EAC_8B67,
        name: "Forgotten Shore",
        windows: &[11, 40],
        kinds: &[
            (WARSAT, &[("pf_event_countdown_dropship", 1)]),
            (CREWS, &[("pf_event_dropship_multipoint_fallen", 2)]),
            (TARGET, &[("pf_event_patrol", 2)]),
            (PIKES, &[("pf_event_pike_gang", 1)]),
        ],
    },
    Area { bundle: 0x7C28_45CF, name: "The Divide", windows: &[16, 43], kinds: &[(WALKER, &[("pf_event_tank_drop", 3)])] },
    Area {
        bundle: 0x3D2F_A81A,
        name: "Rocketyard",
        windows: &[26],
        kinds: &[(TARGET, &[("pf_event_patrol", 2)]), (FIGHT, &[("pf_event_skirmish", 1)])],
    },
    Area {
        bundle: 0x2521_1ADD,
        name: "Archer's Line",
        windows: &[26, 46],
        kinds: &[(WARSAT, &[("pf_event_countdown_dropship", 3)]), (CREWS, &[("pf_event_dropship_multipoint_fallen", 1)])],
    },
    Area {
        bundle: 0xE95E_66C4,
        name: "Hellmouth",
        windows: &[37],
        kinds: &[
            (WARSAT, &[("pf_event_countdown_2factions", 1)]),
            (CREWS, &[("pf_event_dropship_multipoint_fallen", 1)]),
            (TARGET, &[("pf_event_patrol", 2)]),
        ],
    },
    Area {
        bundle: 0xC37F_F456,
        name: "Anchor of Light",
        windows: &[7],
        kinds: &[
            (WARSAT, &[("pf_event_countdown_dropship", 1), ("pf_event_countdown_dropship_only", 1)]),
            (WALKER, &[("pf_event_tank_drop", 1)]),
            (TARGET, &[("pf_event_patrol", 1)]),
        ],
    },
    Area {
        bundle: 0x5E4D_227E,
        name: "The Citadel",
        windows: &[15, 42],
        kinds: &[(TARGET, &[("pf_event_patrol", 2)]), (VEX, &[("pf_event_vex_block", 3)])],
    },
    Area {
        bundle: 0x5617_FD19,
        name: "Ember Caves",
        windows: &[34],
        kinds: &[
            (CREWS, &[("pf_event_dropship_multipoint_fallen", 1)]),
            (WALKER, &[("pf_event_tank_drop", 1)]),
            (PIKES, &[("pf_event_pike_gang", 1)]),
        ],
    },
    Area { bundle: 0x900B_8F02, name: "Ishtar Cliffs", windows: &[3, 33], kinds: &[(VEX, &[("pf_event_vex_block", 3)])] },
    Area {
        bundle: 0xA15F_3EAF,
        name: "Scablands",
        windows: &[29, 49],
        kinds: &[(WARSAT, &[("pf_event_countdown_2factions", 1)]), (TARGET, &[("pf_event_patrol", 2)])],
    },
    Area { bundle: 0xE098_4F46, name: "The Hollows", windows: &[52], kinds: &[(TARGET, &[("pf_event_patrol", 1)])] },
    // Not in the players' timers: the windows of these two are ours.
    Area { bundle: 0x6B77_9E60, name: "Ishtar Commons", windows: &[20, 50], kinds: &[(FIGHT, &[("pf_event_skirmish", 1)])] },
    Area { bundle: 0xAD07_6D44, name: "Rubicon Wastes", windows: &[10], kinds: &[(TARGET, &[("pf_event_patrol", 2)])] },
    Area {
        bundle: 0x9F54_29A5,
        name: "The Barrens",
        windows: &[2, 32],
        kinds: &[(WARSAT, &[("pf_event_countdown_dropship", 1)]), (TARGET, &[("pf_event_patrol", 2)]), (FIGHT, &[("pf_event_skirmish", 1)])],
    },
    Area {
        bundle: 0xC46E_75EF,
        name: "Buried City",
        windows: &[21],
        kinds: &[(WARSAT, &[("pf_event_countdown_dropship_only", 1)]), (TARGET, &[("pf_event_patrol", 2)])],
    },
];

/// The name the rows of an invasion's middle begin with, whose scripts hear of it.
const TAKEN_ROWS: &str = "mini_taken_invasion_core";
const TAKEN: &str = "The Taken invade";
/// Open value (ours): at most one invasion of an area in so many seconds of the hour.
const EVERY: u64 = 12 * 60;
/// The longest an invasion goes on, until the last of them have faded away (`LASTS`, `ZEALOT_STAYS` and what comes before and after them,
/// tools/script-host/tools/story-gen/invasions.mjs).
const INVASION: u64 = 380;
/// Ours: who comes into an area no later than this after they were due still has them, from the beginning.
const INVASION_STAYS: u64 = 120;
/// Ours: from a public event's time on, how long none begins: a late player's event ([`STAYS`]) and one of its length.
const EVENT_TAKES: u64 = STAYS + 6 * 60;

/// An area the Taken invade.
#[derive(Debug, PartialEq, Eq)]
pub struct Invaded {
    pub bundle: u32,
    /// The bundle of the area's public events ([`AREAS`]), 0 where it has none.
    pub beside: u32,
    pub name: &'static str,
}

pub const INVADED: &[Invaded] = &[
    Invaded { bundle: 0xEE6D_D1F3, beside: 0xD2C2_2DCF, name: "Skywatch" },
    Invaded { bundle: 0xC539_4763, beside: 0x7C28_45CF, name: "The Divide" },
    Invaded { bundle: 0xDC9B_54A6, beside: 0x3D2F_A81A, name: "Rocketyard" },
    Invaded { bundle: 0x9D12_F3F2, beside: 0x5E4D_227E, name: "The Citadel" },
    Invaded { bundle: 0xF800_F659, beside: 0x5617_FD19, name: "Ember Caves" },
    Invaded { bundle: 0x2785_51AE, beside: 0x900B_8F02, name: "Ishtar Cliffs" },
    Invaded { bundle: 0x3B2D_B6DC, beside: 0x6B77_9E60, name: "Ishtar Commons" },
    Invaded { bundle: 0x416E_3453, beside: 0, name: "Shattered Coast" },
    Invaded { bundle: 0x2AB1_1093, beside: 0xA15F_3EAF, name: "Scablands" },
    Invaded { bundle: 0x0A00_B9C2, beside: 0xE098_4F46, name: "The Hollows" },
    Invaded { bundle: 0x8CD8_66F0, beside: 0xAD07_6D44, name: "Rubicon Wastes" },
    Invaded { bundle: 0xA56F_41A7, beside: 0x9F54_29A5, name: "The Barrens" },
    Invaded { bundle: 0x73F5_3631, beside: 0xC46E_75EF, name: "Buried City" },
    Invaded { bundle: 0xEFD4_FBAD, beside: 0, name: "Valley of the Kings" },
];

/// An event of an area: when it is due (seconds since 1970) and which it is, by the name its rows begin with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub at: u64,
    pub kind: &'static str,
    pub event: String,
}

/// The same numbers for the same area and window anywhere (splitmix64).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}

/// The events of `area` in the clock hour `hour` (hours since 1970), the earlier first.
pub fn slots(area: &Area, hour: u64) -> Vec<Slot> {
    area.windows
        .iter()
        .filter_map(|minute| {
            let mut dice = Dice((u64::from(area.bundle) << 32) ^ (hour * 60 + minute));
            if dice.below(COMES) == 0 {
                return None;
            }
            let at = hour * 3600 + minute * 60 + dice.below(WINDOW);
            let (kind, rows) = area.kinds[dice.below(area.kinds.len() as u64) as usize];
            let mut nth = dice.below(rows.iter().map(|r| u64::from(r.1)).sum()) as u32;
            let (name, _) = rows.iter().find(|(_, n)| nth < *n || { nth -= n; false })?;
            Some(Slot { at, kind, event: format!("{name}[{nth}]") })
        })
        .collect()
}

/// The Taken's invasions of an area in the clock hour `hour`, the earlier first.
pub fn invasions(area: &Invaded, hour: u64) -> Vec<Slot> {
    let events: Vec<u64> = AREAS
        .iter()
        .filter(|a| a.bundle == area.beside)
        .flat_map(|a| (hour.saturating_sub(1)..=hour + 1).flat_map(move |h| slots(a, h)))
        .map(|s| s.at)
        .collect();
    (0..3600 / EVERY)
        .filter_map(|n| {
            let from = hour * 3600 + n * EVERY;
            let mut dice = Dice((u64::from(area.bundle) << 32) ^ (from / 60));
            if dice.below(COMES) == 0 {
                return None;
            }
            // Over before the next one can come, also where a late player has it.
            let at = from + dice.below(EVERY - INVASION - INVASION_STAYS);
            let free = events.iter().all(|e| at + INVASION_STAYS + INVASION < *e || at > e + EVENT_TAKES);
            free.then(|| Slot { at, kind: TAKEN, event: TAKEN_ROWS.to_string() })
        })
        .collect()
}

/// The events of all areas from `from` (seconds since 1970) for `seconds`, in the order they come.
pub fn coming(from: u64, seconds: u64) -> Vec<(&'static Area, Slot)> {
    let hours = (from / 3600).saturating_sub(1)..=(from + seconds) / 3600; // a window can go on into the next hour
    let mut all: Vec<_> = AREAS.iter().flat_map(|a| hours.clone().flat_map(move |h| slots(a, h)).map(move |s| (a, s))).collect();
    all.retain(|(_, s)| (from..from + seconds).contains(&s.at));
    all.sort_by_key(|(_, s)| s.at);
    all
}

/// LAB (`D1_SCRIPTHOST_EVENT_WAIT=60`): an area's events in turn, this many seconds after it starts and after one another; with
/// `D1_SCRIPTHOST_EVENT_KIND=vex` those alone whose rows' name has the word in it.
#[derive(Debug, Clone)]
pub struct Lab {
    pub wait: Duration,
    pub only: String,
}

impl Lab {
    pub fn from_env() -> Option<Self> {
        let set = |k: &str| std::env::var(k).unwrap_or_default().trim().to_string();
        let wait = set("D1_SCRIPTHOST_EVENT_WAIT").parse().ok()?;
        Some(Self { wait: Duration::from_secs(wait), only: set("D1_SCRIPTHOST_EVENT_KIND") })
    }

    /// One of each kind, then the second of each, and so on, and the Taken at the end.
    fn turns(&self, area: Option<&Area>, taken: bool) -> Vec<String> {
        let rows: Vec<_> = area.iter().flat_map(|a| a.kinds).flat_map(|k| k.1).filter(|r| r.0.contains(&self.only)).collect();
        let most = rows.iter().map(|r| r.1).max().unwrap_or(0);
        let mut turns: Vec<_> = (0..most).flat_map(|i| rows.iter().filter(move |r| i < r.1).map(move |r| format!("{}[{i}]", r.0))).collect();
        turns.extend((taken && TAKEN_ROWS.contains(&self.only)).then(|| TAKEN_ROWS.to_string()));
        turns
    }
}

/// When each area last had an event, whichever instance of it that was.
static LAST: Mutex<Option<HashMap<u32, u64>>> = Mutex::new(None);

/// One instance's events: says when its scripts are to begin one, and which.
#[derive(Debug, Clone)]
pub struct EventCalls {
    area: Option<&'static Area>,
    taken: Option<&'static Invaded>,
    lab: Option<Lab>,
    /// The scripts' start: on this process's clock, and the wall's.
    since: Option<(Instant, u64)>,
    /// The last event it called for, and the last invasion.
    called: [u64; 2],
    turn: usize,
    /// LAB: when the next one is due.
    next: Option<Instant>,
}

impl EventCalls {
    pub fn new(bundles: &[u32], lab: Option<Lab>) -> Self {
        let area = AREAS.iter().find(|a| bundles.contains(&a.bundle));
        let taken = INVADED.iter().find(|a| bundles.contains(&a.bundle));
        Self { area, taken, lab, since: None, called: [0; 2], turn: 0, next: None }
    }

    /// Whether `bundle` is the one of this area's events or of its invasions.
    pub fn is_its_own(&self, bundle: u32) -> bool {
        self.area.is_some_and(|a| a.bundle == bundle) || self.taken.is_some_and(|a| a.bundle == bundle)
    }

    /// The event or the invasion that is to begin now (`unix`: the wall's clock, seconds since 1970), once. To be asked from the scripts'
    /// start on.
    pub fn due(&mut self, now: Instant, unix: u64) -> Option<Slot> {
        if self.area.is_none() && self.taken.is_none() {
            return None;
        }
        let (since, came) = *self.since.get_or_insert((now, unix));
        if let Some(lab) = &self.lab {
            if now < *self.next.get_or_insert(since + lab.wait) {
                return None;
            }
            let turns = lab.turns(self.area, self.taken.is_some());
            let event = turns.get(self.turn % turns.len().max(1))?.clone();
            self.turn += 1;
            // The others until this one is over.
            let takes = [("pf_event_skirmish", FIGHTS), ("pf_event_pike_gang", FIGHTS), (TAKEN_ROWS, Duration::from_secs(INVASION))];
            self.next = Some(now + takes.iter().find(|(e, _)| event.starts_with(e)).map_or(Duration::from_secs(86_400), |(_, t)| *t + BACK + lab.wait));
            return Some(Slot { at: unix, kind: "in turn (D1_SCRIPTHOST_EVENT_WAIT)", event });
        }
        if now.saturating_duration_since(since) < SETTLED {
            return None;
        }
        let hours = (unix / 3600).saturating_sub(1)..=unix / 3600;
        let event = self.area.map(|a| (a.bundle, STAYS, hours.clone().flat_map(|h| slots(a, h)).collect()));
        let taken = self.taken.map(|a| (a.bundle, INVASION_STAYS, hours.flat_map(|h| invasions(a, h)).collect::<Vec<_>>()));
        for (which, (bundle, stays, all)) in [event, taken].into_iter().enumerate().filter_map(|(i, x)| Some((i, x?))) {
            let Some(slot) = all.into_iter().find(|s| (s.at..s.at + stays).contains(&unix) && s.at != self.called[which]) else { continue };
            self.called[which] = slot.at;
            let mut last = LAST.lock().ok()?;
            let had = last.get_or_insert_with(HashMap::new).insert(bundle, slot.at);
            // Who comes late to one that others already had does not get it again.
            if slot.at >= came || had != Some(slot.at) {
                return Some(slot);
            }
        }
        None
    }

    /// The event is over.
    pub fn over(&mut self, now: Instant) {
        if let Some(lab) = &self.lab {
            self.next = Some(now + BACK + lab.wait);
        }
    }
}

/// `at` as a time of the day (UTC), for the log.
pub fn clock(at: u64) -> String {
    format!("{:02}:{:02} UTC", at / 3600 % 24, at / 60 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const HOUR: u64 = 500_000;

    #[test]
    fn an_areas_events_are_the_ones_its_scripts_have() {
        let scripts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../scripts/56578");
        let mut theirs = BTreeMap::new();
        for world in ["ambient_cosmo", "ambient_moon", "ambient_venus", "ambient_mars"] {
            for f in std::fs::read_dir(scripts.join(format!("{world}/es/{world}/{world}"))).unwrap() {
                let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
                if !text.contains("script sc_public_events()") {
                    continue;
                }
                let bundle = text.split("@activity_bundle(0x").nth(1).and_then(|t| u32::from_str_radix(&t[..8], 16).ok()).unwrap();
                let events: BTreeSet<_> = text.lines().filter(|l| l.ends_with(".is_due():")).filter_map(|l| l.trim().strip_prefix("if ")?.split_once("].").map(|e| format!("{}]", e.0))).collect();
                theirs.insert(bundle, events);
            }
        }
        let ours: BTreeMap<_, BTreeSet<_>> = AREAS
            .iter()
            .map(|a| (a.bundle, a.kinds.iter().flat_map(|k| k.1).flat_map(|(name, n)| (0..*n).map(move |i| format!("{name}[{i}]"))).collect()))
            .collect();
        assert_eq!(ours, theirs);
    }

    #[test]
    fn events_come_in_their_windows_most_of_the_time_and_any_kind_of_an_area() {
        let hours = 400;
        for a in AREAS {
            let all: Vec<_> = (HOUR..HOUR + hours).flat_map(|h| slots(a, h)).collect();
            let share = all.len() as f64 / (hours as usize * a.windows.len()) as f64;
            assert!((0.65..0.85).contains(&share), "{}: {share}", a.name);
            assert!(all.iter().all(|s| a.windows.iter().any(|w| (s.at % 3600 + 3600 - w * 60) % 3600 < WINDOW)), "{}", a.name);
            let kinds: BTreeSet<_> = all.iter().map(|s| s.kind).collect();
            assert_eq!(kinds.len(), a.kinds.len(), "{}", a.name);
            let events: BTreeSet<_> = all.iter().map(|s| &s.event).collect();
            assert_eq!(events.len(), a.kinds.iter().flat_map(|k| k.1).map(|r| r.1 as usize).sum::<usize>(), "{}: each place", a.name);
        }
        let day = coming(HOUR * 3600, 86_400);
        assert!(day.windows(2).all(|w| w[0].1.at <= w[1].1.at));
        assert_eq!(day, coming(HOUR * 3600, 86_400), "the same whenever one asks");
        assert_ne!(slots(&AREAS[1], HOUR), slots(&AREAS[1], HOUR + 1), "not every hour the same");
    }

    /// The launcher's Events page works the same events out by itself (`tools/launcher/ui/src/events`): from these tables, and with this
    /// sample its own test compares what it makes of them. After a change here: `D1_WRITE_LAUNCHER_EVENTS=1 cargo test -p d1-activity-host
    /// the_launcher_shows`, and a launcher release, as the older ones go on by their own tables.
    #[test]
    fn the_launcher_shows_the_events_that_come() {
        let scripts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../scripts/56578");
        let planets = [("ambient_cosmo", "Earth"), ("ambient_moon", "Moon"), ("ambient_venus", "Venus"), ("ambient_mars", "Mars")];
        let of: BTreeMap<u32, &str> = planets
            .iter()
            .flat_map(|(world, planet)| std::fs::read_dir(scripts.join(format!("{world}/es/{world}/{world}"))).unwrap().map(move |f| (f.unwrap().path(), *planet)))
            .filter_map(|(f, planet)| {
                let text = std::fs::read_to_string(f).unwrap();
                Some((u32::from_str_radix(text.split("@activity_bundle(0x").nth(1)?.get(..8)?, 16).ok()?, planet))
            })
            .collect();
        let rows = |rows: Vec<serde_json::Value>| rows.iter().map(|r| format!("    {r}")).collect::<Vec<_>>().join(",\n");
        let areas = AREAS.iter().map(|a| {
            let kinds: Vec<_> = a.kinds.iter().map(|k| k.0).collect();
            serde_json::json!({ "bundle": a.bundle, "planet": of[&a.bundle], "name": a.name, "windows": a.windows, "kinds": kinds })
        });
        let invaded = INVADED.iter().map(|a| serde_json::json!({ "bundle": a.bundle, "beside": a.beside, "planet": of[&a.bundle], "name": a.name }));
        let table = format!(
            "{{\n  \"window\": {WINDOW},\n  \"comes\": {COMES},\n  \"stays\": {STAYS},\n  \"settled\": {},\n  \"every\": {EVERY},\n  \"invasion\": {INVASION},\n  \
             \"invasionStays\": {INVASION_STAYS},\n  \"eventTakes\": {EVENT_TAKES},\n  \"moves\": {},\n  \"areas\": [\n{}\n  ],\n  \"invaded\": [\n{}\n  ]\n}}\n",
            SETTLED.as_secs(),
            serde_json::json!([FIGHT, PIKES]),
            rows(areas.collect()),
            rows(invaded.collect()),
        );
        let (from, seconds) = (HOUR * 3600 + 1234, 4 * 3600);
        let mut all: Vec<_> = coming(from, seconds).into_iter().map(|(a, s)| (s.at, a.name, s.kind)).collect();
        let hours = from / 3600 - 1..=(from + seconds) / 3600;
        all.extend(INVADED.iter().flat_map(|a| hours.clone().flat_map(|h| invasions(a, h)).map(|s| (s.at, a.name, s.kind))));
        all.retain(|e| (from..from + seconds).contains(&e.0));
        all.sort();
        let sample = format!("{{\n  \"from\": {from},\n  \"seconds\": {seconds},\n  \"events\": [\n{}\n  ]\n}}\n", rows(all.iter().map(|e| serde_json::json!(e)).collect()));
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../tools/launcher/ui/src/events");
        for (name, text) in [("table.json", table), ("sample.json", sample)] {
            if std::env::var_os("D1_WRITE_LAUNCHER_EVENTS").is_some() {
                std::fs::write(ui.join(name), &text).unwrap();
            }
            let theirs = std::fs::read_to_string(ui.join(name)).unwrap_or_default().replace('\r', "");
            assert!(theirs == text, "{name}: the launcher has other events, see above this test");
        }
    }

    #[test]
    fn the_taken_invade_the_areas_that_have_scripts_for_it_and_no_public_event_at_the_time() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut theirs = BTreeSet::new();
        for world in ["ambient_cosmo", "ambient_moon", "ambient_venus", "ambient_mars"] {
            for f in std::fs::read_dir(root.join(format!("scripts/56578/{world}/es/{world}/{world}"))).unwrap() {
                let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
                if text.contains(&format!("{TAKEN_ROWS}.is_due():")) {
                    theirs.insert(text.split("@activity_bundle(0x").nth(1).and_then(|t| u32::from_str_radix(&t[..8], 16).ok()).unwrap());
                }
            }
        }
        assert_eq!(INVADED.iter().map(|a| a.bundle).collect::<BTreeSet<_>>(), theirs);
        // Each is one area with the public events it is named beside.
        let table = std::fs::read_to_string(root.join("fixtures/56578/public/bubbles.tsv")).unwrap();
        let places = |bundle: u32| -> BTreeSet<(&str, &str)> {
            let hex = format!("0x{bundle:08x}");
            table.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|c| c.len() > 2 && c[2] == hex).map(|c| (c[0], c[1])).collect()
        };
        for a in INVADED {
            let here = places(a.bundle);
            assert_eq!(here.len(), 1, "{}", a.name);
            let events: Vec<_> = AREAS.iter().filter(|e| places(e.bundle) == here).collect();
            assert_eq!(events.first().map_or(0, |e| e.bundle), a.beside, "{}", a.name);
            assert!(events.iter().all(|e| e.name == a.name), "{}", a.name);

            let hours = 400;
            let all: Vec<_> = (HOUR..HOUR + hours).flat_map(|h| invasions(a, h)).collect();
            let each = all.len() as f64 / hours as f64;
            assert!(if a.beside == 0 { (3.4..4.1).contains(&each) } else { (1.0..3.4).contains(&each) }, "{}: {each} in an hour", a.name);
            assert!(all.windows(2).all(|w| w[0].at + INVASION_STAYS + INVASION <= w[1].at), "{}: one after another", a.name);
            for e in events.iter().flat_map(|e| (HOUR..HOUR + hours).flat_map(|h| slots(e, h))) {
                assert!(!all.iter().any(|s| s.at < e.at + EVENT_TAKES && e.at < s.at + INVASION), "{}: during a public event", a.name);
            }
        }
    }

    #[test]
    fn an_instance_begins_an_invasion_and_the_areas_public_events() {
        let (zero, a) = (Instant::now(), INVADED.iter().find(|a| a.name == "Ember Caves").unwrap());
        let area = AREAS.iter().find(|e| e.bundle == a.beside).unwrap();
        let calls = || EventCalls::new(&[7, a.bundle, area.bundle], None);
        assert!(calls().is_its_own(a.bundle) && calls().is_its_own(area.bundle) && !calls().is_its_own(7));
        let (from, to) = (HOUR * 3600 + 7200, HOUR * 3600 + 7200 + 6 * 3600);
        let mut want: Vec<_> = (HOUR..HOUR + 9).flat_map(|h| [slots(area, h), invasions(a, h)].concat()).filter(|s| (from + 40..to).contains(&s.at)).map(|s| (s.at, s.event)).collect();
        want.sort();
        let got: Vec<_> = ask(&mut calls(), zero, from, to).into_iter().filter(|(t, _)| *t >= from + 40).collect();
        assert_eq!(got, want);
        assert!(got.iter().any(|(_, e)| e == TAKEN_ROWS) && got.iter().any(|(_, e)| e != TAKEN_ROWS));
        // In the lab: the public events first, and with the word for it the Taken alone, one invasion after the other.
        let lab = |only: &str| {
            let mut calls = EventCalls::new(&[a.bundle, area.bundle], Some(Lab { wait: Duration::from_secs(60), only: only.into() }));
            (0..1200u64).filter_map(|t| calls.due(zero + Duration::from_secs(t), HOUR * 3600 + t).map(|s| (t, s.event))).collect::<Vec<_>>()
        };
        assert_eq!(lab("taken"), [(60, TAKEN_ROWS.to_string()), (560, TAKEN_ROWS.to_string()), (1060, TAKEN_ROWS.to_string())]);
        assert_ne!(lab("")[0].1, TAKEN_ROWS);
    }

    /// Asks `calls` every second from `from` to `to`; the clock of the process is the wall's here.
    fn ask(calls: &mut EventCalls, zero: Instant, from: u64, to: u64) -> Vec<(u64, String)> {
        (from..to).filter_map(|t| calls.due(zero + Duration::from_secs(t - HOUR * 3600), t).map(|s| (t, s.event))).collect()
    }

    #[test]
    fn an_instance_begins_what_is_due_and_a_late_player_finds_what_nobody_had() {
        let (zero, area) = (Instant::now(), &AREAS[0]);
        let s = (HOUR + 1..).find_map(|h| slots(area, h).into_iter().next()).unwrap();
        let calls = || EventCalls::new(&[7, area.bundle], None);
        let there = ask(&mut calls(), zero, s.at - 100, s.at + 600);
        assert_eq!(there, [(s.at, s.event.clone())], "once, when it is due");
        assert_eq!(ask(&mut calls(), zero, s.at + 100, s.at + 600), [], "it was held already");
        // The next one of the area, with nobody there when it was due.
        let next = (s.at / 3600..).flat_map(|h| slots(area, h)).find(|n| n.at > s.at).unwrap();
        assert_eq!(ask(&mut calls(), zero, next.at + STAYS, next.at + 900), [], "too late");
        assert_eq!(ask(&mut calls(), zero, next.at + 60, next.at + 900), [(next.at + 90, next.event)], "as soon as the area stands");
        assert_eq!(ask(&mut EventCalls::new(&[7], None), zero, s.at - 100, s.at + 600), [], "an area without events");
    }

    #[test]
    fn in_the_lab_they_come_in_turn_and_of_one_kind_if_wanted() {
        let zero = Instant::now();
        let area = AREAS.iter().find(|a| a.name == "The Citadel").unwrap();
        let run = |only: &str| {
            let mut calls = EventCalls::new(&[area.bundle], Some(Lab { wait: Duration::from_secs(60), only: only.into() }));
            let mut out = Vec::new();
            for t in 0..1000u64 {
                if let Some(s) = calls.due(zero + Duration::from_secs(t), HOUR * 3600 + t) {
                    out.push((t, s.event));
                    calls.over(zero + Duration::from_secs(t + 100));
                }
            }
            out
        };
        let named = |n: &[(u64, &str)]| n.iter().map(|(t, e)| (*t, e.to_string())).collect::<Vec<_>>();
        assert_eq!(run("")[..3], named(&[(60, "pf_event_patrol[0]"), (280, "pf_event_vex_block[0]"), (500, "pf_event_patrol[1]")]));
        assert_eq!(run("vex")[..2], named(&[(60, "pf_event_vex_block[0]"), (280, "pf_event_vex_block[1]")]));
        assert_eq!(run("walker"), [], "it has none");
        // Nothing says that a fight of two factions or a band of Pikes is over: the next one waits until it is, also if somebody plays
        // another objective.
        let mut calls = EventCalls::new(&[0x6B77_9E60], Some(Lab { wait: Duration::from_secs(60), only: String::new() }));
        let begins: Vec<_> = (0..1000u64).filter(|t| calls.due(zero + Duration::from_secs(*t), HOUR * 3600 + t).is_some()).collect();
        assert_eq!(begins, [60, 60 + 310 + 60 + 60, 60 + 2 * 430]);
    }
}
