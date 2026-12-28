# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_venus\ambient_venus\bundle_5e4d227e.es
#
# Venus, slice set 32: its public events (bundle 0x5e4d227e), one after the other: the target, 2,
# and the Vex's sacrifices, 3 variations. Capture: the first comes 465 s after the area's start.
# Ours: the order, and 480 s from one's end to the next, 60 of them until the patrol's enemies
# come back. Not written: the bundle's other events. Generated
# (tools/script-host/tools/story-gen/events.mjs). Row: the names. The order of things is ours. Not
# Bungie's script.

@activity_bundle(0x5e4d227e)
encounter_handle bundle_e7880c24
static_array<ambient_venus_event_target, 2> pf_event_patrol
static_array<ambient_venus_event_vex, 3> pf_event_vex_block
int first_event = 465
int next_event = 420

@startup()
script sc_public_events():
    pf_event_patrol[0].goes_to(7, false)
    pf_event_patrol[1].goes_to(8, false)
    for event in pf_event_patrol:
        event.arm()
    for event in pf_event_vex_block:
        event.arm()
    sleep(first_event)
    while true:
        bundle_e7880c24.make_room()
        pf_event_patrol[0].run()
        sleep(60)
        bundle_e7880c24.event_is_over()
        sleep(next_event)
        bundle_e7880c24.make_room()
        pf_event_vex_block[0].run()
        sleep(60)
        bundle_e7880c24.event_is_over()
        sleep(next_event)
        bundle_e7880c24.make_room()
        pf_event_patrol[1].run()
        sleep(60)
        bundle_e7880c24.event_is_over()
        sleep(next_event)
        bundle_e7880c24.make_room()
        pf_event_vex_block[1].run()
        sleep(60)
        bundle_e7880c24.event_is_over()
        sleep(next_event)
        bundle_e7880c24.make_room()
        pf_event_vex_block[2].run()
        sleep(60)
        bundle_e7880c24.event_is_over()
        sleep(next_event)
