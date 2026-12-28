# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_cosmo\ambient_cosmo\bundle_dc9b54a6.es
#
# The Cosmodrome, slice set 160: the Taken invade (bundle 0xdc9b54a6). 3 of its 4 parties come; 30
# s apart each has its Lieutenant. If all are slain within 177 s of the beginning a zealot comes,
# if not they leave. Nobody takes part in it and nothing is paid, beyond what they drop. The
# patrol's enemies stay. When it comes is the host's to say (event_times.rs). Not written: the
# rifts in the sky over the neighbouring areas (mega_schism_object[..]) and the _timer. Generated
# (tools/script-host/tools/story-gen/invasions.mjs). Row: the names. The order of things is ours.
# Not Bungie's script.

@activity_bundle(0xdc9b54a6)
static_array<ambient_cosmo_taken_party_2, 4> taken_invasion_party
ambient_cosmo_taken_core_4 mini_taken_invasion_core

def darken(position):
    mini_taken_invasion_core.darken(position)
    for party in taken_invasion_party:
        party.darken(position)

# He comes where the last Lieutenant stood.
def zealot(spot):
    sleep(3)
    darken(0.9)
    mini_taken_invasion_core.says("0x371DA691")
    mini_taken_invasion_core.zealot(spot, taken_invasion_party[spot].lieutenant_squad)
    sleep_until_timeout(mini_taken_invasion_core.zealot_is_slain(), 177)
    if mini_taken_invasion_core.zealot_is_slain():
        mini_taken_invasion_core.says("0xF8EB6CF2")
    else:
        mini_taken_invasion_core.says("0x8EB2AABE")

def invasion(first):
    mini_taken_invasion_core.says("0x156F21DC")
    darken(0.4)
    who = [first, (first + 1) % 4, (first + 2) % 4]
    for i in who:
        taken_invasion_party[i].begins(i)
    slain = [false, false, false]
    fallen = 0
    called = 0
    seconds = 0
    last = first
    while seconds < 177 and fallen < 3:
        sleep(1)
        seconds = seconds + 1
        if called < 3 and seconds >= 30 * (called + 1):
            mini_taken_invasion_core.says("0x5000E1BE")
            taken_invasion_party[who[called]].calls_lieutenant()
            called = called + 1
            if called == 2:
                darken(0.6)
        for i in range(called):
            if not slain[i] and taken_invasion_party[who[i]].is_slain():
                mini_taken_invasion_core.says("0x717FC4BA")
                slain[i] = true
                fallen = fallen + 1
                last = who[i]
    if fallen == 3:
        zealot(last)
    else:
        mini_taken_invasion_core.says("0x23AECBA0")
    darken(0)
    mini_taken_invasion_core.ends()
    for i in who:
        taken_invasion_party[i].ends()
    sleep(6)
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
            invasion(mathlib.random_int_inclusive(0, 3))
