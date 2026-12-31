// SPDX-FileCopyrightText: Copyright 2026 Project Tiger contributors
// SPDX-License-Identifier: GPL-2.0-or-later
// Which event comes where and when on patrol: the page needs nothing from the host.
import { useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { eventsFrom, PLANETS, SETTLED, type EventSort, type PatrolEvent, type Planet } from "@/events/schedule";
import { Choices } from "./settingsParts";

const SORTS: { value: EventSort | "all"; label: string }[] = [
  { value: "all", label: "Everything" },
  { value: "public", label: "Public events" },
  { value: "moves", label: "Enemies moving" },
  { value: "taken", label: "Taken invasions" },
];
const ALL_PLANETS: { value: Planet | "all"; label: string }[] = [{ value: "all", label: "All planets" }, ...PLANETS.map((p) => ({ value: p, label: p }))];
const COLORS: Record<EventSort, string> = { public: "bg-accent", moves: "bg-[#e07a5f]", taken: "bg-[#7fb8d6]" };

const clock = (at: number) => new Date(at * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
export function countdown(seconds: number): string {
  const [h, m, s] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60];
  const two = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

function Row({ event, now }: { event: PatrolEvent; now: number }) {
  const on = event.at <= now;
  return (
    <li className="flex items-center gap-4 border-b border-border px-4 py-3 last:border-b-0">
      <span aria-hidden className={`h-8 w-1 shrink-0 rounded-full ${COLORS[event.sort]}`} />
      <span className="min-w-0 flex-1">
        <span className="block font-semibold">{event.area} <span className="font-normal text-muted">{event.planet}</span></span>
        <span className="block text-sm text-muted">{event.kind}</span>
      </span>
      <span className="shrink-0 text-right tabular-nums">
        <span className={on ? "block font-semibold text-accent" : "block font-semibold"}>{on ? `${countdown(event.until - now)} left` : `in ${countdown(event.at - now)}`}</span>
        <span className="block text-sm text-muted">{on ? `since ${clock(event.at)}` : clock(event.at)}</span>
      </span>
    </li>
  );
}

function List({ title, events, now, none }: { title: string; events: PatrolEvent[]; now: number; none: string }) {
  return (
    <section aria-label={title} className="mb-6">
      <h2 className="mb-2 text-lg font-semibold">{title}</h2>
      {events.length ? (
        <ul className="rounded-lg border border-border bg-card">{events.map((e) => <Row key={`${e.at} ${e.area} ${e.kind}`} event={e} now={now} />)}</ul>
      ) : (
        <p className="text-sm text-muted">{none}</p>
      )}
    </section>
  );
}

export function EventsScreen({ onBack }: { onBack: () => void }) {
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));
  const [planet, setPlanet] = useState<Planet | "all">("all");
  const [sort, setSort] = useState<EventSort | "all">("all");
  const [hours, setHours] = useState(1);
  useEffect(() => {
    const timer = setInterval(() => setNow(Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(timer);
  }, []);
  // Worked out once a minute, a minute further than it shows, and cut to the second below.
  const minute = Math.floor(now / 60) * 60;
  const all = useMemo(() => eventsFrom(minute, hours * 3600 + 60), [minute, hours]);
  const shown = all.filter((e) => e.until > now && e.at < now + hours * 3600 && (planet === "all" || e.planet === planet) && (sort === "all" || e.sort === sort));

  return (
    <main className="min-h-screen bg-background p-6 text-foreground">
      <div className="max-w-3xl">
        <div className="flex items-center justify-between gap-4">
          <h1 className="text-xl font-semibold">Patrol events</h1>
          <Button size="sm" variant="outline" onClick={onBack}>Back</Button>
        </div>
        <p className="mb-5 mt-1 text-sm text-muted">
          Be in the area when an event comes, or while it has time left. An area nobody was in needs {SETTLED} seconds before its first one.
        </p>
        <Choices title="Planet" options={ALL_PLANETS} value={planet} onChange={setPlanet} />
        <Choices title="Show" options={SORTS} value={sort} onChange={setSort} />
        <List title="Now" events={shown.filter((e) => e.at <= now)} now={now} none="Nothing right now." />
        <List title="Coming up" events={shown.filter((e) => e.at > now)} now={now} none={hours === 1 ? "Nothing in the next hour." : `Nothing in the next ${hours} hours.`} />
        {hours < 12 ? <Button variant="outline" onClick={() => setHours(hours + 1)}>Show another hour</Button> : null}
        <p className="mt-6 text-xs text-muted">Times go by this computer&apos;s clock.</p>
      </div>
    </main>
  );
}
