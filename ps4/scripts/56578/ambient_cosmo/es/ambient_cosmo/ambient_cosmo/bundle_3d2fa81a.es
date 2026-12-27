# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_cosmo\ambient_cosmo\bundle_3d2fa81a.es
#
# The Cosmodrome, slice set 160: its public events (bundle 0x3d2fa81a), one after the other: the
# target, 2 variations. Capture: the first comes 465 s after the area's start. Ours: the order,
# and 480 s from one's end to the next, 60 of them until the patrol's enemies come back. Not
# written: the bundle's other events. Generated (tools/script-host/tools/story-gen/events.mjs).
# Row: the names. The order of things is ours. Not Bungie's script.

@activity_bundle(0x3d2fa81a)
encounter_handle bundle_f447f610
static_array<ambient_cosmo_event_target, 2> pf_event_patrol
int first_event = 465
int next_event = 420

@startup()
script sc_public_events():
    pf_event_patrol[0].goes_to(5, true)
    pf_event_patrol[1].goes_to(4, false)
    for event in pf_event_patrol:
        event.arm()
    sleep(first_event)
    while true:
        bundle_f447f610.make_room()
        pf_event_patrol[0].run()
        sleep(60)
        bundle_f447f610.event_is_over()
        sleep(next_event)
        bundle_f447f610.make_room()
        pf_event_patrol[1].run()
        sleep(60)
        bundle_f447f610.event_is_over()
        sleep(next_event)
