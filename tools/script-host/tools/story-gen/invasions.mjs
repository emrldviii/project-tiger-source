// SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
// SPDX-License-Identifier: GPL-2.0-or-later
//
// The Taken's invasions of the patrol areas (ambient.mjs writes them beside the squad groups): in each such area a bundle of its own with
// three to six parties (`taken_invasion_party[n]`: a Lieutenant, small ones and a tough one, the darkness over the place, and five spots
// where an orb can form) and a middle (`mini_taken_invasion_core`: the zealot, his spots and the darkness over the area). When they come
// is the host's to say (event_times.rs). What happens is ours, from the names of the rows, from three recorded invasions nobody won
// (notes/d1-live-captures-patrol-tower-2026-11-06.md: the line as it begins, a Lieutenant's every 30 s, one as he is slain, the end after
// 177 s), from the recorded positions of the darkness (strike-gen/recorded_positions.mjs) and from what players wrote of them in 2015 and
// 2016: orbs of darkness that burst into Taken, three Lieutenants 30 s apart, and for whoever slays all three in time a zealot, who has to
// fall before they leave.
import { HDR, comment } from "../strike-gen/lib.mjs";
import { FADES, FADING } from "./events.mjs";

export const LASTS = 177; // capture: 177 to 178 s from the first line to the last one
export const APART = 30; // capture and players' notes: seconds to the first Lieutenant, and from one to the next
export const LIEUTENANTS = 3; // players' notes
export const ZEALOT_STAYS = 177; // open value (ours): as long again for the zealot
export const DARKER = [0.4, 0.6, 0.9]; // recorded, in this order; ours: as they come, with the second Lieutenant, with the zealot
export const FORMS = 2; // ours: an orb stands this long before somebody is in its place (recorded: it plays one to three seconds)
export const BURSTS = 1; // ours: and this long after
export const SMALL = [4, 2]; // open values (ours): how many small ones come out of an orb where a party has one squad of them, and where two
export const AGAIN = 10; // open value (ours): seconds from the last of a party's small ones to the next, while its Lieutenant stands
// The names' hashes of the game's own lines (content: a text of the game's is filed under the hash of the incident that shows it).
export const SAYS = { begins: "0x156F21DC", lieutenant: "0x5000E1BE", slain: "0x717FC4BA", ends: "0x23AECBA0", zealot: "0x371DA691", won: "0xF8EB6CF2", lost: "0x8EB2AABE" };
// The names' hashes of a squad's spawn points, in order (content: the same six names in every squad here, a party's the five that lie at its
// five spots, the zealot's those at the middle's).
const POINTS = ["0x353AC951", "0x353AC950", "0x353AC953", "0x353AC952", "0x353AC955", "0x353AC954"];
// By world and bundle (content): the parties, each one's squads of small ones that have a place in the area (on Earth a third has none), and
// the zealot's spots. The zealot's nth lies at the nth party.
export const INVASIONS = {
  ambient_cosmo: { ee6dd1f3: [3, 2, 3], c5394763: [4, 2, 4], dc9b54a6: [4, 2, 4] },
  ambient_venus: { "9d12f3f2": [4, 1, 4], f800f659: [4, 1, 4], "278551ae": [4, 1, 4], "3b2db6dc": [3, 1, 3], "416e3453": [4, 1, 4] },
  ambient_mars: { "2ab11093": [6, 1, 6], "0a00b9c2": [3, 2, 3], "8cd866f0": [5, 2, 5], a56f41a7: [4, 1, 4], "73f53631": [4, 2, 4], efd4fbad: [4, 2, 6] },
};

const head = (world, name) => `${HDR}#\n# es\\${world}\\${name}\n#\n`;
const OURS = "Generated (tools/script-host/tools/story-gen/invasions.mjs). Row: the names. The order of things is ours. Not Bungie's script.";
const party = (world, small) => `${world}_taken_party_${small}`;
const core = (world, spots) => `${world}_taken_core_${spots}`;

export const isInvasion = (world, hex, group) => INVASIONS[world]?.[hex] !== undefined && /^(taken_invasion_party\[\d\]|mini_taken_invasion_core)$/.test(group);

function spotText(world) {
  return `${head(world, `${world}_taken_spot.esu`)}${comment(`A spot where an orb of darkness can form (rows <party>.taken_invasion_spawn[..].*). ${OURS}`)}

sequence _sequence
nav_point _navpoint

def forms():
    _sequence.start(_navpoint)

def is_gone():
    _sequence.stop()
`;
}

function partyText(world, small) {
  const squads = [...Array.from({ length: small }, (_, i) => `fodder_squad[${i}]`), "lieutenant_squad", "tough_squad"];
  const n = SMALL[small - 1];
  // A Lieutenant and his tough one come out of the two orbs across from the small ones'.
  const orbs = Array.from({ length: small }, (_, i) => i);
  return `${head(world, `${world}_taken_party_${small}.esu`)}${comment(`A party of the Taken (rows <name>.*): small ones, who come again as long as its Lieutenant is not slain, and the Lieutenant with a tough one. Content: the squads, the five spots, where they fight, and the name of each spot's place in every squad. ${OURS}`)}

squad lieutenant_squad
static_array<squad, ${small}> fodder_squad
squad tough_squad
object taken_area_fx_object
static_array<${world}_taken_spot, 5> taken_invasion_spawn
bool on = false
bool called = false  # its Lieutenant is to come
bool out = false  # he came
int turn = 0

def arm():
    taken_area_fx_object.create()
    taken_area_fx_object.set_device_position(0)
    for sq in [${squads.join(", ")}]:
        sq.set_firing_areas(sq)  # without it they stand where they came in
    sc_small_ones.wake()
    sc_lieutenant.wake()

def darken(position):
    taken_area_fx_object.set_device_position(position)

def begins(first):
    turn = first
    on = true

def calls_lieutenant():
    called = true

def is_slain():
    return out and lieutenant_squad.count_lost() > 0

# The \`nth\` spot from the one whose turn it is, and the name of its place.
def spot(nth):
    return (turn + nth) % 5

def place_of(nth):
    places = [${POINTS.slice(0, 5).map((p) => `"${p}"`).join(", ")}]
    return places[spot(nth)]

script sc_small_ones():
    while true:
        sleep_until(on)
        while on and not is_slain():
${orbs.map((i) => `            taken_invasion_spawn[spot(${i})].forms()\n`).join("")}            sleep(${FORMS})
${orbs.map((i) => `            fodder_squad[${i}].place_at(place_of(${i}), ${n})\n`).join("")}            sleep(${BURSTS})
${orbs.map((i) => `            taken_invasion_spawn[spot(${i})].is_gone()\n`).join("")}            sleep_until(not on or is_slain() or ${orbs.map((i) => `fodder_squad[${i}].count_lost() >= ${n}`).join(" and ")})
            sleep_until_timeout(not on, ${AGAIN})
            turn = turn + ${small}
        sleep_until(not on)

script sc_lieutenant():
    while true:
        sleep_until(called)
        taken_invasion_spawn[spot(3)].forms()
        taken_invasion_spawn[spot(4)].forms()
        his = place_of(3)
        its = place_of(4)
        orbs = [spot(3), spot(4)]
        sleep(${FORMS})
        lieutenant_squad.place_at(his, 1)
        out = true
        tough_squad.place_at(its, 1)
        sleep(${BURSTS})
        for orb in orbs:
            taken_invasion_spawn[orb].is_gone()
        sleep_until(not called)

# Whoever is left fades away.
def ends():
    on = false
    called = false
    out = false
    for sq in [${squads.join(", ")}]:
        if not sq.held_down(1):
            sq.activate_temperament("${FADES}")

def is_over():
    for sq in [${squads.join(", ")}]:
        sq.remove()
        sq.deactivate_temperament("${FADES}")
`;
}

function coreText(world, spots) {
  return `${head(world, `${world}_taken_core_${spots}.esu`)}${comment(`The middle of an invasion (rows <name>.*): the darkness over the area, the game's lines and the zealot. ${OURS}`)}

squad lieutenant_squad  # the zealot
sequence _sequence
object taken_area_fx_object
static_array<nav_point, ${spots}> spawn_navpoints

def arm():
    taken_area_fx_object.create()
    taken_area_fx_object.set_device_position(0)

def is_due():
    return lieutenant_squad.is_due()

def says(line):
    lieutenant_squad.announce(line)

def darken(position):
    taken_area_fx_object.set_device_position(position)

def zealot(spot, beside):
    places = [${POINTS.slice(0, spots).map((p) => `"${p}"`).join(", ")}]
    _sequence.start(spawn_navpoints[spot])
    sleep(${FORMS})
    lieutenant_squad.set_firing_areas(beside)
    lieutenant_squad.place_at(places[spot], 1)
    sleep(${BURSTS})
    _sequence.stop()

def zealot_is_slain():
    return lieutenant_squad.count_lost() > 0

def ends():
    if not lieutenant_squad.held_down(1):
        lieutenant_squad.activate_temperament("${FADES}")

def is_over():
    lieutenant_squad.remove()
    lieutenant_squad.deactivate_temperament("${FADES}")
`;
}

function bundleText(world, place, hex, regions) {
  const [parties, small, spots] = INVASIONS[world][hex];
  return `${head(world, `${world}\\bundle_${hex}.es`)}${comment(`${place[0].toUpperCase()}${place.slice(1)}, slice set ${regions.join(", ")}: the Taken invade (bundle 0x${hex}). ${LIEUTENANTS} of its ${parties} parties come; ${APART} s apart each has its Lieutenant. If all are slain within ${LASTS} s of the beginning a zealot comes, if not they leave. Nobody takes part in it and nothing is paid, beyond what they drop. The patrol's enemies stay. When it comes is the host's to say (event_times.rs). Not written: the rifts in the sky over the neighbouring areas (mega_schism_object[..]) and the _timer. ${OURS}`)}

@activity_bundle(0x${hex})
static_array<${party(world, small)}, ${parties}> taken_invasion_party
${core(world, spots)} mini_taken_invasion_core

def darken(position):
    mini_taken_invasion_core.darken(position)
    for party in taken_invasion_party:
        party.darken(position)

# He comes where the last Lieutenant stood.
def zealot(spot):
    sleep(3)
    darken(${DARKER[2]})
    mini_taken_invasion_core.says("${SAYS.zealot}")
    mini_taken_invasion_core.zealot(spot, taken_invasion_party[spot].lieutenant_squad)
    sleep_until_timeout(mini_taken_invasion_core.zealot_is_slain(), ${ZEALOT_STAYS})
    if mini_taken_invasion_core.zealot_is_slain():
        mini_taken_invasion_core.says("${SAYS.won}")
    else:
        mini_taken_invasion_core.says("${SAYS.lost}")

def invasion(first):
    mini_taken_invasion_core.says("${SAYS.begins}")
    darken(${DARKER[0]})
    who = [first, (first + 1) % ${parties}, (first + 2) % ${parties}]
    for i in who:
        taken_invasion_party[i].begins(i)
    slain = [false, false, false]
    fallen = 0
    called = 0
    seconds = 0
    last = first
    while seconds < ${LASTS} and fallen < ${LIEUTENANTS}:
        sleep(1)
        seconds = seconds + 1
        if called < ${LIEUTENANTS} and seconds >= ${APART} * (called + 1):
            mini_taken_invasion_core.says("${SAYS.lieutenant}")
            taken_invasion_party[who[called]].calls_lieutenant()
            called = called + 1
            if called == 2:
                darken(${DARKER[1]})
        for i in range(called):
            if not slain[i] and taken_invasion_party[who[i]].is_slain():
                mini_taken_invasion_core.says("${SAYS.slain}")
                slain[i] = true
                fallen = fallen + 1
                last = who[i]
    if fallen == ${LIEUTENANTS}:
        zealot(last)
    else:
        mini_taken_invasion_core.says("${SAYS.ends}")
    darken(0)
    mini_taken_invasion_core.ends()
    for i in who:
        taken_invasion_party[i].ends()
    sleep(${FADING})
    mini_taken_invasion_core.is_over()
    for i in who:
        taken_invasion_party[i].is_over()

@startup()
script sc_taken():
    mini_taken_invasion_core.arm()
    for party in taken_invasion_party:
        party.arm()
    while true:
        sleep(1)
        if mini_taken_invasion_core.is_due():
            invasion(mathlib.random_int_inclusive(0, ${parties - 1}))
`;
}

// The files of a world's invasions, as eventFiles() in events.mjs.
export function invasionFiles(world, place, regions) {
  const all = Object.entries(INVASIONS[world] ?? {});
  const kinds = (i) => [...new Set(all.map(([, a]) => a[i]))];
  return all.length === 0 ? [] : [
    [`${world}_taken_spot.esu`, spotText(world)],
    ...kinds(1).map((n) => [`${party(world, n)}.esu`, partyText(world, n)]),
    ...kinds(2).map((n) => [`${core(world, n)}.esu`, coreText(world, n)]),
    ...all.map(([hex]) => [`${world}/bundle_${hex}.es`, bundleText(world, place, hex, regions(hex))]),
  ];
}
