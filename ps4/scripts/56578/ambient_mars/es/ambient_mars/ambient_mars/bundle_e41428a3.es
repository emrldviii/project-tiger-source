# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_mars\ambient_mars\bundle_e41428a3.es
#
# Mars, slice set 192: ambient bundle 0xe41428a3, 11 groups, 14 squads, 3 patrol beacons.
# Generated (tools/script-host/tools/story-gen/ambient.mjs). Row: the names, groups and squad
# counts. Inferred from the row names: a group's squads take its objective and its monitor opens
# it. Ours: place on a player or after 20 s, and again once the whole group has been dead 120 s (a
# group with a monitor row: and no player is in its volume). Open: both numbers. Not Bungie's
# script. The beacons are there from the start, as the original's were in recorded missions of
# these areas (act_mars_m01_valley). They are the posts alone: what a player uses at one is the
# patrol's own (patrol_*).

@activity_bundle(0xe41428a3)
ambient_mars_group_1 bus_simple_encounter
ambient_mars_group_1 corner_simple_encounter
ambient_mars_group_1 corner_simple_encounter2
ambient_mars_group_2 lobby_bouncers_simple_encounter
ambient_mars_group_1 lobby_bouncers_simple_encounter2
ambient_mars_group_2 office_simple_encounter_wave1
ambient_mars_group_1 office_simple_encounter_wave2
ambient_mars_group_2 pipe_room_simple_encounter_wave1
ambient_mars_group_1 pipe_room_simple_encounter_wave2
ambient_mars_group_1 plaza_simple_encounter
ambient_mars_group_1 plaza_simple_encounter2
static_array<object, 3> patrol_beacons

@startup()
script sc_patrol_beacons():
    patrol_beacons[0].create()
    patrol_beacons[1].create()
    patrol_beacons[2].create()

@startup()
script sc_ambient():
    bus_simple_encounter.arm()
    corner_simple_encounter.arm()
    corner_simple_encounter2.arm()
    lobby_bouncers_simple_encounter.arm()
    lobby_bouncers_simple_encounter2.arm()
    office_simple_encounter_wave1.arm()
    office_simple_encounter_wave2.arm()
    pipe_room_simple_encounter_wave1.arm()
    pipe_room_simple_encounter_wave2.arm()
    plaza_simple_encounter.arm()
    plaza_simple_encounter2.arm()
    sc_bus_simple_encounter.wake()
    sc_corner_simple_encounter.wake()
    sc_corner_simple_encounter2.wake()
    sc_lobby_bouncers_simple_encounter.wake()
    sc_lobby_bouncers_simple_encounter2.wake()
    sc_office_simple_encounter_wave1.wake()
    sc_office_simple_encounter_wave2.wake()
    sc_pipe_room_simple_encounter_wave1.wake()
    sc_pipe_room_simple_encounter_wave2.wake()
    sc_plaza_simple_encounter.wake()
    sc_plaza_simple_encounter2.wake()

script sc_bus_simple_encounter():
    sleep_until_timeout(bus_simple_encounter.reached(), 20)  # open value, ours
    bus_simple_encounter.start()
    while true:
        sleep_until(bus_simple_encounter.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        bus_simple_encounter.start()

script sc_corner_simple_encounter():
    sleep_until_timeout(corner_simple_encounter.reached(), 20)  # open value, ours
    corner_simple_encounter.start()
    while true:
        sleep_until(corner_simple_encounter.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        corner_simple_encounter.start()

script sc_corner_simple_encounter2():
    sleep_until_timeout(corner_simple_encounter2.reached(), 20)  # open value, ours
    corner_simple_encounter2.start()
    while true:
        sleep_until(corner_simple_encounter2.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        corner_simple_encounter2.start()

script sc_lobby_bouncers_simple_encounter():
    sleep_until_timeout(lobby_bouncers_simple_encounter.reached(), 20)  # open value, ours
    lobby_bouncers_simple_encounter.start()
    while true:
        sleep_until(lobby_bouncers_simple_encounter.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        lobby_bouncers_simple_encounter.start()

script sc_lobby_bouncers_simple_encounter2():
    sleep_until_timeout(lobby_bouncers_simple_encounter2.reached(), 20)  # open value, ours
    lobby_bouncers_simple_encounter2.start()
    while true:
        sleep_until(lobby_bouncers_simple_encounter2.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        lobby_bouncers_simple_encounter2.start()

script sc_office_simple_encounter_wave1():
    sleep_until_timeout(office_simple_encounter_wave1.reached(), 20)  # open value, ours
    office_simple_encounter_wave1.start()
    while true:
        sleep_until(office_simple_encounter_wave1.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        office_simple_encounter_wave1.start()

script sc_office_simple_encounter_wave2():
    sleep_until_timeout(office_simple_encounter_wave2.reached(), 20)  # open value, ours
    office_simple_encounter_wave2.start()
    while true:
        sleep_until(office_simple_encounter_wave2.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        office_simple_encounter_wave2.start()

script sc_pipe_room_simple_encounter_wave1():
    sleep_until_timeout(pipe_room_simple_encounter_wave1.reached(), 20)  # open value, ours
    pipe_room_simple_encounter_wave1.start()
    while true:
        sleep_until(pipe_room_simple_encounter_wave1.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        pipe_room_simple_encounter_wave1.start()

script sc_pipe_room_simple_encounter_wave2():
    sleep_until_timeout(pipe_room_simple_encounter_wave2.reached(), 20)  # open value, ours
    pipe_room_simple_encounter_wave2.start()
    while true:
        sleep_until(pipe_room_simple_encounter_wave2.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        pipe_room_simple_encounter_wave2.start()

script sc_plaza_simple_encounter():
    sleep_until_timeout(plaza_simple_encounter.reached(), 20)  # open value, ours
    plaza_simple_encounter.start()
    while true:
        sleep_until(plaza_simple_encounter.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        plaza_simple_encounter.start()

script sc_plaza_simple_encounter2():
    sleep_until_timeout(plaza_simple_encounter2.reached(), 20)  # open value, ours
    plaza_simple_encounter2.start()
    while true:
        sleep_until(plaza_simple_encounter2.back())  # dead 120 s (open value, ours); monitored: no player in its volume
        plaza_simple_encounter2.start()
