# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_cosmo\ambient_cosmo\bundle_0eac8b67.es
#
# The Cosmodrome, slice set 88: its public events (bundle 0x0eac8b67), one after the other: the
# extraction crews, 2 variations. Capture: the first comes 465 s after the area's start. Ours: the
# order, and 480 s from one's end to the next. Not written: the bundle's other events. Generated
# (tools/script-host/tools/story-gen/events.mjs). Row: the names. The order of things is ours. Not
# Bungie's script.

@activity_bundle(0x0eac8b67)
static_array<ambient_cosmo_event_crews_3, 2> pf_event_dropship_multipoint_fallen
int first_event = 465
int next_event = 480

@startup()
script sc_public_events():
    for event in pf_event_dropship_multipoint_fallen:
        event.arm()
    sleep(first_event)
    while true:
        for event in pf_event_dropship_multipoint_fallen:
            event.run()
            sleep(next_event)
