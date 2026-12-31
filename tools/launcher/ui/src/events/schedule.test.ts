// SPDX-FileCopyrightText: Copyright 2026 Project Tiger contributors
// SPDX-License-Identifier: GPL-2.0-or-later
import { describe, expect, it } from "vitest";
import sample from "./sample.json";
import { eventsFrom, PLANETS } from "./schedule";

describe("the patrols' events", () => {
  it("are the ones the servers have", () => {
    const events = eventsFrom(sample.from, sample.seconds).filter((e) => e.at >= sample.from);
    expect(events.length).toBeGreaterThan(100);
    expect(events.map((e) => [e.at, e.area, e.kind])).toEqual(sample.events);
  });

  it("stay in the list until nobody can have them any more", () => {
    const [first] = eventsFrom(sample.from, 3600);
    const has = (now: number) => eventsFrom(now, 60).some((e) => e.at === first.at && e.area === first.area);
    expect([has(first.at - 59), has(first.at), has(first.until - 1), has(first.until)]).toEqual([true, true, true, false]);
  });

  it("are on a planet, and of a sort", () => {
    const events = eventsFrom(sample.from, sample.seconds);
    expect(events.every((e) => PLANETS.includes(e.planet))).toBe(true);
    expect(new Set(events.map((e) => e.sort))).toEqual(new Set(["public", "moves", "taken"]));
  });
});
