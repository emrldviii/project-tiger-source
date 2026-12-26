# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_moon\ambient_moon\bundle_e95e66c4.es
#
# The Moon, slice set 16: its public events (bundle 0xe95e66c4), one after the other: the
# extraction crews, 1 variation. Capture: the first comes 465 s after the area's start. Ours: the
# order, and 480 s from one's end to the next. Not written: the bundle's other events. Generated
# (tools/script-host/tools/story-gen/events.mjs). Row: the names. The order of things is ours. Not
# Bungie's script.

@activity_bundle(0xe95e66c4)
static_array<ambient_moon_event_crews_4, 1> pf_event_dropship_multipoint_fallen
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
