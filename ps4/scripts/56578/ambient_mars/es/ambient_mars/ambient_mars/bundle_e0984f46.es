# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_mars\ambient_mars\bundle_e0984f46.es
#
# Mars, slice set 48: its public events (bundle 0xe0984f46), one after the other: the target, 1
# variation. Capture: the first comes 465 s after the area's start. Ours: the order, and 480 s
# from one's end to the next, 60 of them until the patrol's enemies come back. Not written: the
# bundle's other events. Generated (tools/script-host/tools/story-gen/events.mjs). Row: the names.
# The order of things is ours. Not Bungie's script.

@activity_bundle(0xe0984f46)
encounter_handle bundle_4b13d95c
static_array<ambient_mars_event_target, 1> pf_event_patrol
int first_event = 465
int next_event = 420

@startup()
script sc_public_events():
    pf_event_patrol[0].goes_to(5, true)
    for event in pf_event_patrol:
        event.arm()
    sleep(first_event)
    while true:
        pf_event_patrol[0].gets_away_by(bundle_4b13d95c.pf_encounter_dropship_bunker._objective)
        bundle_4b13d95c.make_room()
        pf_event_patrol[0].run()
        sleep(60)
        bundle_4b13d95c.event_is_over()
        sleep(next_event)
