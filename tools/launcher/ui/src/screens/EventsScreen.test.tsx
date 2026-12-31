// SPDX-FileCopyrightText: Copyright 2026 Project Tiger contributors
// SPDX-License-Identifier: GPL-2.0-or-later
// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { eventsFrom } from "@/events/schedule";
import sample from "@/events/sample.json";
import { countdown, EventsScreen } from "./EventsScreen";

beforeEach(() => { vi.useFakeTimers(); vi.setSystemTime(sample.from * 1000); });
afterEach(() => { cleanup(); vi.useRealTimers(); });

const rows = (list: string) => within(screen.getByRole("region", { name: list })).queryAllByRole("listitem");
const names = (list: string) => rows(list).map((r) => r.textContent);

describe("EventsScreen", () => {
  it("counts down to an event, and has it under Now until its time is over", () => {
    render(<EventsScreen onBack={vi.fn()} />);
    const next = eventsFrom(sample.from, 3600).find((e) => e.at > sample.from)!;
    expect(names("Coming up")[0]).toContain(`${next.area} ${next.planet}${next.kind}in ${countdown(next.at - sample.from)}`);
    act(() => { vi.advanceTimersByTime((next.at - sample.from + 1) * 1000); });
    const row = `${next.area} ${next.planet}${next.kind}${countdown(next.until - next.at - 1)} left`;
    expect(names("Now").some((n) => n!.startsWith(row))).toBe(true);
    act(() => { vi.advanceTimersByTime((next.until - next.at) * 1000); });
    expect(names("Now").some((n) => n!.startsWith(`${next.area} ${next.planet}${next.kind}`))).toBe(false);
  });

  it("shows one planet, one sort, and further ahead", () => {
    render(<EventsScreen onBack={vi.fn()} />);
    const count = (hours: number, planet?: string, sort?: string) =>
      eventsFrom(sample.from, hours * 3600).filter((e) => e.at > sample.from && (!planet || e.planet === planet) && (!sort || e.sort === sort)).length;
    expect(rows("Coming up")).toHaveLength(count(1));
    fireEvent.click(screen.getByRole("radio", { name: "Venus" }));
    expect(rows("Coming up")).toHaveLength(count(1, "Venus"));
    fireEvent.click(screen.getByRole("radio", { name: "Taken invasions" }));
    fireEvent.click(screen.getByRole("button", { name: "Show another hour" }));
    expect(rows("Coming up")).toHaveLength(count(2, "Venus", "taken"));
  });

  it("goes back", () => {
    const onBack = vi.fn();
    render(<EventsScreen onBack={onBack} />);
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(onBack).toHaveBeenCalledOnce();
  });
});
