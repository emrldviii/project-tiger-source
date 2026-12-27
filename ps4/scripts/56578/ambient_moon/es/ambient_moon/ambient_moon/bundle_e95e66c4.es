# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_moon\ambient_moon\bundle_e95e66c4.es
#
# The Moon, slice set 16: its public events (bundle 0xe95e66c4), one after the other: the Warsat,
# 1, the extraction crews, 1, and the target, 2 variations. Capture: the first comes 465 s after
# the area's start. Ours: the order, and 480 s from one's end to the next, 60 of them until the
# patrol's enemies come back. Not written: the bundle's other events. Generated
# (tools/script-host/tools/story-gen/events.mjs). Row: the names. The order of things is ours. Not
# Bungie's script.

@activity_bundle(0xe95e66c4)
encounter_handle bundle_bb01bfea
static_array<ambient_moon_event_warsat_2factions, 1> pf_event_countdown_2factions
static_array<ambient_moon_event_crews_4, 1> pf_event_dropship_multipoint_fallen
static_array<ambient_moon_event_target, 2> pf_event_patrol
int first_event = 465
int next_event = 420

@startup()
script sc_public_events():
    pf_event_patrol[0].goes_to(9, false)
    pf_event_patrol[1].goes_to(4, false)
    for event in pf_event_countdown_2factions:
        event.arm()
    for event in pf_event_dropship_multipoint_fallen:
        event.arm()
    for event in pf_event_patrol:
        event.arm()
    sleep(first_event)
    while true:
        bundle_bb01bfea.make_room()
        pf_event_countdown_2factions[0].run()
        sleep(60)
        bundle_bb01bfea.event_is_over()
        sleep(next_event)
        bundle_bb01bfea.make_room()
        pf_event_dropship_multipoint_fallen[0].run()
        sleep(60)
        bundle_bb01bfea.event_is_over()
        sleep(next_event)
        bundle_bb01bfea.make_room()
        pf_event_patrol[0].run()
        sleep(60)
        bundle_bb01bfea.event_is_over()
        sleep(next_event)
        bundle_bb01bfea.make_room()
        pf_event_patrol[1].run()
        sleep(60)
        bundle_bb01bfea.event_is_over()
        sleep(next_event)
