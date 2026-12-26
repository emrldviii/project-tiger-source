// SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
// SPDX-License-Identifier: GPL-2.0-or-later
//
// The public events of the ambient worlds (ambient.mjs writes them beside the squad groups). An event is a prefab: the same
// rows below `pf_event_<kind>[n].` in every area that has it, so one script a kind does for all. Written so far: the
// extraction crews (`pf_event_dropship_multipoint_fallen`). What an event does is ours, from the names of its rows, what a
// recorded patrol shows of one (notes/d1-live-captures-patrol-tower-2026-11-06.md: how long after the area's start it comes,
// its first half minute, its tiers) and what players wrote down of it in 2014 (the crews, their clocks).
import { HDR, comment } from "../strike-gen/lib.mjs";

export const FIRST = 465; // capture: an instance's first event was announced 463 and 472 s after the instance started
export const NEXT = 480; // open value (ours): from an event's end to the next one; no recording has a second event
export const COMING = 20; // capture: 13 and 31 s from the announcement to the start
export const MEET = 60; // players' notes: a minute to get to the first drill
export const CREWS = [90, 60, 60]; // players' notes: a minute and a half for the first crew, a minute for each after it
export const LATE = 15; // open value (ours): seconds left when the Ghost says that time is running out
export const BODIES = 7; // players' notes: 6 to 8 at a drill; the content has no count
export const SHOWN = 8; // open value (ours): seconds the result stays on the screen
export const LEAVE = 10; // open value (ours): seconds an object has for its way out before it is deleted
// Recorded (strike-gen/recorded_positions.mjs): what the event's objects are told. A drill is made at 0 and works at 0.2; it and
// its cover leave at 0.4, and at 0.3 from the event's last site. Which of the two a lost event has is ours, and so is the Ketch's
// one position being its way out. An object keeps its position when it is made again, so each goes back to 0 once it is deleted.
export const WORKS = 0.2;
export const PACKS_UP = 0.4;
export const LAST_PACKS_UP = 0.3;
export const BEACON_OUT = 1;
export const KETCH_OUT = 0.1;

// The extraction crews' sites by world, bundle and variation: the last marker of a site's way in and of its way out (content).
const three = [[1, 5], [1, 5], [1, 5]];
export const DRILLS = {
  ambient_cosmo: { "358ebae1": [three, three], ed3c5b0a: [three, three], "0eac8b67": [three, three] },
  ambient_moon: { "25211add": [[[1, 1], [1, 1], [2, 1]]], e95e66c4: [[[3, 1], [1, 1], [1, 1], [3, 1]]] },
  ambient_venus: { "5617fd19": [three] },
};
const PREFAB = "pf_event_dropship_multipoint_fallen";

const head = (world, name) => `${HDR}#\n# es\\${world}\\${name}\n#\n`;
const OURS = "Generated (tools/script-host/tools/story-gen/events.mjs). Row: the names. The order of things is ours. Not Bungie's script.";

// Whether a group of a bundle's squads is an event written here (ambient.mjs says so in its README).
export function isWritten(world, hex, group) {
  const at = new RegExp(`^${PREFAB}\\[(\\d+)\\]$`).exec(group);
  return at !== null && Number(at[1]) < (DRILLS[world]?.[hex]?.length ?? 0);
}
const kind = (world, sites) => `${world}_event_crews_${sites.length}`;

function presetText(world) {
  return `${head(world, `${world}_event_crews_preset.esu`)}${comment(`What is said and shown of the extraction crews (rows <event>.pf_preset.*): the objective, the Ghost's lines and the music. ${OURS}`)}

player_objective po_event_dropship_multipoint
sequence seq_glimmer_announce
sequence seq_glimmer_engage
sequence seq_glimmer_update_wave_generic
sequence seq_glimmer_ending_time_generic
sequence seq_glimmer_complete_gold
sequence seq_glimmer_complete_silver
sequence seq_glimmer_complete_bronze
sequence seq_glimmer_complete_failure
sequence seq_glimmer_music1

def announce():
    po_event_dropship_multipoint.set_incoming()
    seq_glimmer_announce.start()

def clock(seconds):
    po_event_dropship_multipoint.timer_activate(seconds)
    po_event_dropship_multipoint.timer_start()

# The original's tiers: all of it gold, less of it silver and bronze (0 none, 1 bronze, 2 silver, 3 gold; the split is ours).
def result(crews):
    seq_glimmer_music1.stop()
    po_event_dropship_multipoint.set_public_event_tier(crews)
    if crews == 0:
        po_event_dropship_multipoint.set_failed()
        seq_glimmer_complete_failure.start()
    else:
        po_event_dropship_multipoint.set_complete()
        if crews == 3:
            seq_glimmer_complete_gold.start()
        elif crews == 2:
            seq_glimmer_complete_silver.start()
        else:
            seq_glimmer_complete_bronze.start()
`;
}

function siteText(world) {
  return `${head(world, `${world}_event_crews_site.esu`)}${comment(`One drill site of the extraction crews (rows <event>.pf_point[n].*): its crew, its drill, the beacon over it, the cover around it and the volume that tells who came. ${OURS}`)}

squad sq_event_dropship_troops
objective obj_event_dropship_pt
object o_event_dropship_beacon_pt
object o_event_fiction_device_temp
static_array<object, 7> o_dropship_cov
trigger_volume cv_event_dropship_pt
player_trigger pt_event_dropship bind(cv_event_dropship_pt)
control_point_set cps_dropship_point_enter
control_point_set cps_dropship_point_exit

bool leaving = false

def arm():
    sq_event_dropship_troops.set_objective(obj_event_dropship_pt)
    sc_gone.wake()

# The objective has two orders, by name (content): "task" holds the crew at its drill, "exit" sends it away.
def hold():
    sq_event_dropship_troops.set_task("task")

def mark():
    o_event_dropship_beacon_pt.create()
    pt_event_dropship.reset()

def set_up():
    o_event_fiction_device_temp.create()
    for cover in o_dropship_cov:
        cover.create()

def work():
    o_event_fiction_device_temp.set_device_position(${WORKS})

def met():
    return pt_event_dropship.is_triggered()

def beaten():
    return sq_event_dropship_troops.held_down(1)

# A crew that was not beaten leaves; the drill and the cover around it pack up at once (recorded: the positions).
def over(last):
    way = ${PACKS_UP}
    if last:
        way = ${LAST_PACKS_UP}
    if not beaten():
        sq_event_dropship_troops.set_task("exit")
    o_event_dropship_beacon_pt.set_device_position(${BEACON_OUT})
    o_event_fiction_device_temp.set_device_position(way)
    for cover in o_dropship_cov:
        cover.set_device_position(way)
    pt_event_dropship.disable()
    leaving = true

script sc_gone():
    while true:
        sleep_until(leaving)
        leaving = false
        sleep(${LEAVE})  # open value, ours
        o_event_dropship_beacon_pt.delete_object()
        o_event_dropship_beacon_pt.set_device_position(0)
        o_event_fiction_device_temp.delete_object()
        o_event_fiction_device_temp.set_device_position(0)
        for cover in o_dropship_cov:
            cover.delete_object()
            cover.set_device_position(0)

# The next event may use the place again: whoever is still there goes.
def clear():
    sq_event_dropship_troops.remove()
`;
}

function eventText(world, sites) {
  const name = kind(world, sites);
  const hops = (set, from, last, stop) => Array.from({ length: Math.max(0, last - from + 1) }, (_, i) => `    move_to(${set}, ${from + i}, ${stop && from + i === last})\n`).join("");
  const ways = sites.map(([enter, exit], i) => `command_script cs_comes_${i}():
    snap_to(pf_point[${i}].cps_dropship_point_enter, 0)
    ability("dropship", "enter_45")
${hops(`pf_point[${i}].cps_dropship_point_enter`, 1, enter, true)}    set_channel_scalar("doors", 1)

command_script cs_goes_${i}():
    set_channel_scalar("doors", 0)
${hops(`pf_point[${i}].cps_dropship_point_exit`, 0, exit, false)}    ability("dropship", "exit_25")
`).join("\n");
  const pick = (what) => sites.map((_, i) => `    ${i ? "elif" : "if"} site == ${i}:\n        sq_event_dropship_pilot__pilot.execute(${what}_${i}())`).join("\n");
  return `${head(world, `${name}.esu`)}${comment(`"Defeat the extraction crews" (rows <event>.*), ${sites.length} sites${sites.length > 3 ? ", three of them used, the first one a different one each time" : ""}. A Ketch passes and its Skiffs look for Glimmer; then a Skiff sets a crew down at one site after the other, and each crew has to be beaten before its clock runs out. Players' notes of 2014: a minute to get there, ${CREWS.join(", ")} s for the crews, ${BODIES - 1} to ${BODIES + 1} enemies each. Capture: about ${COMING} s from the announcement to the start, the tiers. The markers of the Skiffs' ways are the content's. ${OURS}`)}

${world}_event_crews_preset pf_preset
static_array<${world}_event_crews_site, ${sites.length}> pf_point
static_array<${world}_event_crews_skiff, 7> pf_skiffs
squad_member sq_event_dropship_pilot__pilot
object o_ketch_intro
sequence seq_intro

int site = 0
int turn = 0
bool passing = false
bool ship_here = false
bool ship_goes = false

def arm():
    for point in pf_point:
        point.arm()
    sc_ketch.wake()
    sc_ship.wake()

${ways}
def comes():
${pick("cs_comes")}

def goes():
${pick("cs_goes")}

def flying():
    return sq_event_dropship_pilot__pilot.get_command_script_state() == e_command_script_state.executing

script sc_ketch():
    while true:
        sleep_until(passing)
        passing = false
        o_ketch_intro.create()
        seq_intro.start()
        for skiff in pf_skiffs:
            skiff.seq_dropship_skiff.start()
            sleep(1)
        sleep(40)  # open value, ours
        o_ketch_intro.set_device_position(${KETCH_OUT})
        sleep(${LEAVE})
        o_ketch_intro.delete_object()
        o_ketch_intro.set_device_position(0)

script sc_ship():
    while true:
        sleep_until(ship_goes)
        ship_goes = false
        sleep(2)
        goes()
        sleep(2)
        sleep_until_timeout(not flying(), 40)
        sq_event_dropship_pilot__pilot.remove()
        ship_here = false

# The Skiff brings a site's crew. The longest waits (40 s for a flight, 12 s for the drop) are ours.
def land():
    sleep_until_timeout(not ship_here, 60)
    ship_here = true
    sq_event_dropship_pilot__pilot.place()
    comes()
    sleep(2)
    sleep_until_timeout(not flying(), 40)
    pf_point[site].hold()
    sq_event_dropship_pilot__pilot.drop_squad(pf_point[site].sq_event_dropship_troops, ${BODIES})
    pf_point[site].set_up()
    sleep(2)
    sleep_until_timeout(not sq_event_dropship_pilot__pilot.is_dropping(), 12)
    ship_goes = true

# A crew's own time: true when it was beaten in it.
def fight(seconds):
    pf_point[site].work()
    pf_preset.clock(seconds)
    sleep_until_timeout(pf_point[site].beaten(), seconds - ${LATE})
    if not pf_point[site].beaten():
        pf_preset.seq_glimmer_ending_time_generic.start()
        sleep_until_timeout(pf_point[site].beaten(), ${LATE})
    pf_preset.po_event_dropship_multipoint.timer_clear()
    return pf_point[site].beaten()

def run():
    crews = 0
    number = 0
    going = true
    site = turn
    pf_preset.announce()
    passing = true
    sleep(${COMING})
    while going and number < 3:
        pf_point[site].mark()
        land()
        if number == 0:
            pf_preset.po_event_dropship_multipoint.progress_activate(0, 3)
            pf_preset.po_event_dropship_multipoint.set_active()
            pf_preset.clock(${MEET})
            sleep_until_timeout(pf_point[site].met() or pf_point[site].beaten(), ${MEET})
            if pf_point[site].met() or pf_point[site].beaten():
                pf_preset.seq_glimmer_engage.start()
                pf_preset.seq_glimmer_music1.start()
                going = fight(${CREWS[0]})
            else:
                going = false
                number = -1
        else:
            pf_preset.seq_glimmer_update_wave_generic.start()
            going = fight(${CREWS[1]})
        pf_point[site].over(not going or number == 2)
        if going:
            crews = crews + 1
            pf_preset.po_event_dropship_multipoint.progress_update(crews)
            number = number + 1
            if number < 3:
                site = site + 1
                if site == ${sites.length}:
                    site = 0
    if number < 0:  # nobody came: it goes as it came, with no result
        pf_preset.po_event_dropship_multipoint.timer_clear()
    else:
        pf_preset.result(crews)
        sleep(${SHOWN})
    pf_preset.po_event_dropship_multipoint.clear()
    sleep(30)  # open value, ours: whoever is left goes when the fight is long over
    for point in pf_point:
        point.clear()
    turn = turn + 1
    if turn == ${sites.length}:
        turn = 0
`;
}

const skiffText = (world) => `${head(world, `${world}_event_crews_skiff.esu`)}${comment(`One of the seven Skiffs that come out of the Ketch (row <event>.pf_skiffs[n].seq_dropship_skiff). ${OURS}`)}

sequence seq_dropship_skiff
`;

function bundleText(world, place, hex, regions, events) {
  const classes = [...new Set(events.map((s) => kind(world, s)))];
  if (classes.length !== 1) throw new Error(`${world} ${hex}: variations of different sizes`);
  return `${head(world, `${world}\\bundle_${hex}.es`)}${comment(`${place[0].toUpperCase()}${place.slice(1)}, slice set ${regions.join(", ")}: its public events (bundle 0x${hex}), one after the other: the extraction crews, ${events.length} ${events.length > 1 ? "variations" : "variation"}. Capture: the first comes ${FIRST} s after the area's start. Ours: the order, and ${NEXT} s from one's end to the next. Not written: the bundle's other events. ${OURS}`)}

@activity_bundle(0x${hex})
static_array<${classes[0]}, ${events.length}> ${PREFAB}
int first_event = ${FIRST}
int next_event = ${NEXT}

@startup()
script sc_public_events():
    for event in ${PREFAB}:
        event.arm()
    sleep(first_event)
    while true:
        for event in ${PREFAB}:
            event.run()
            sleep(next_event)
`;
}

// The files of a world's public events: [path below es/<world>, text]. `regions(hex)`: the slice sets a bundle is in.
export function eventFiles(world, place, regions) {
  const drills = Object.entries(DRILLS[world] ?? {});
  if (!drills.length) return [];
  const classes = new Map(drills.flatMap(([, events]) => events.map((sites) => [kind(world, sites), eventText(world, sites)])));
  return [
    [`${world}_event_crews_preset.esu`, presetText(world)],
    [`${world}_event_crews_site.esu`, siteText(world)],
    [`${world}_event_crews_skiff.esu`, skiffText(world)],
    ...[...classes].map(([name, text]) => [`${name}.esu`, text]),
    ...drills.map(([hex, events]) => [`${world}/bundle_${hex}.es`, bundleText(world, place, hex, regions(hex), events)]),
  ];
}
