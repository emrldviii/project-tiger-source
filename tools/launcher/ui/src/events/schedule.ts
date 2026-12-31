// SPDX-FileCopyrightText: Copyright 2026 Project Tiger contributors
// SPDX-License-Identifier: GPL-2.0-or-later
// When and where the patrols' events come. They follow from the hour and the area alone, the same on every server, so the page works them
// out as the servers do (ps4/d1-server/crates/d1-activity-host/src/event_times.rs, which says where the times come from) and asks nobody.
// table.json is what that file has; its test the_launcher_shows_the_events_that_come writes it, and sample.json, which holds this file to it.
import table from "./table.json";

export const TAKEN = "The Taken invade";
export const PLANETS = ["Earth", "Moon", "Venus", "Mars"] as const;
export type Planet = (typeof PLANETS)[number];
// public: the game announces it, with an objective and a reward; moves: "enemies are moving against each other"; taken: an invasion.
export type EventSort = "public" | "moves" | "taken";
export interface PatrolEvent {
  at: number;      // unix seconds: who is in the area then has it
  until: number;   // who comes later than this does not, unless others began it
  planet: Planet;
  area: string;
  kind: string;
  sort: EventSort;
}
type Area = (typeof table.areas)[number];
type Invaded = (typeof table.invaded)[number];

// The servers' dice (splitmix64), in whole 64-bit numbers.
function dice(seed: bigint): (n: number) => number {
  const u64 = (x: bigint) => BigInt.asUintN(64, x);
  let state = seed;
  return (n) => {
    state = u64(state + 0x9e3779b97f4a7c15n);
    let z = u64((state ^ (state >> 30n)) * 0xbf58476d1ce4e5b9n);
    z = u64((z ^ (z >> 27n)) * 0x94d049bb133111ebn);
    return Number((z ^ (z >> 31n)) % BigInt(n));
  };
}
const seed = (bundle: number, minute: number): bigint => (BigInt(bundle) << 32n) ^ BigInt(minute);

// `hour` counts from 1970, as the servers do.
function publicEvents(area: Area, hour: number): { at: number; kind: string }[] {
  return area.windows.flatMap((minute) => {
    const below = dice(seed(area.bundle, hour * 60 + minute));
    if (below(table.comes) === 0) return [];
    const at = hour * 3600 + minute * 60 + below(table.window);
    return [{ at, kind: area.kinds[below(area.kinds.length)] }];
  });
}

function invasions(area: Invaded, hour: number): number[] {
  const beside = table.areas.filter((a) => a.bundle === area.beside);
  const events = [hour - 1, hour, hour + 1].flatMap((h) => beside.flatMap((a) => publicEvents(a, h).map((e) => e.at)));
  const ends = table.invasionStays + table.invasion;
  return Array.from({ length: 3600 / table.every }, (_, n) => hour * 3600 + n * table.every).flatMap((from) => {
    const below = dice(seed(area.bundle, from / 60));
    if (below(table.comes) === 0) return [];
    const at = from + below(table.every - ends);
    return events.every((e) => at + ends < e || at > e + table.eventTakes) ? [at] : [];
  });
}

// Every event that can still be had at `from` or comes in the `seconds` after it, the earliest first.
export function eventsFrom(from: number, seconds: number): PatrolEvent[] {
  const all: PatrolEvent[] = [];
  for (let hour = Math.floor(from / 3600) - 1; hour * 3600 < from + seconds; hour++) {
    for (const a of table.areas) {
      for (const e of publicEvents(a, hour)) {
        all.push({ at: e.at, until: e.at + table.stays, planet: a.planet as Planet, area: a.name, kind: e.kind, sort: table.moves.includes(e.kind) ? "moves" : "public" });
      }
    }
    for (const a of table.invaded) {
      for (const at of invasions(a, hour)) all.push({ at, until: at + table.invasionStays, planet: a.planet as Planet, area: a.name, kind: TAKEN, sort: "taken" });
    }
  }
  return all.filter((e) => e.until > from && e.at < from + seconds).sort((x, y) => x.at - y.at || (x.area < y.area ? -1 : 1));
}

export const SETTLED: number = table.settled;  // seconds until an area nobody was in is ready for an event
