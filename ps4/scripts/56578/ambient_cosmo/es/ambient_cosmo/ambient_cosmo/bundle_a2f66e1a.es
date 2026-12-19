# SPDX-FileCopyrightText: Copyright 2026 Destiny 1 Preservation Project
# SPDX-License-Identifier: GPL-2.0-or-later
#
# es\ambient_cosmo\ambient_cosmo\bundle_a2f66e1a.es
#
# The Cosmodrome's delta_n region (slice set 48) ambient bundle 0xa2f66e1a (no name found for it; the same group the Dome C
# mission's bundle_a2f66e1a.es declares for its vehicle grid). Written: the nine ambient squad groups (amb_smpl_*01: cave_domea,
# cave_drysea, cave_entrance_domea, cluster_mid, cluster_mound, cluster_north, domea, lonemid_deltas, lonetail_drysea), 14 squads
# in all. Our arrangement, not the original's: each group places its squads once, when a player is in its volume or after
# 20 seconds (an open value of ours), whichever comes first (a public instance's ambient run may not be told where the players are, so the timer
# keeps the groups from never placing); a group is not placed again once its squads are dead. The firing areas, squad groups, the
# Dome A room monitors (pm_domea_large, pm_domea_medium, pm_domea_closet), the Sparrow pod cage, the vehicle grid and the three
# patrol beacons (patrol_beacons[0..2]) are not written. Authored from the row names.

@activity_bundle(0xa2f66e1a)
ambient_cosmo_group_one amb_smpl_cave_domea01
ambient_cosmo_group_one amb_smpl_cave_drysea01
ambient_cosmo_group_one amb_smpl_cave_entrance_domea01
ambient_cosmo_group_two amb_smpl_cluster_mid01
ambient_cosmo_group_one amb_smpl_cluster_mound01
ambient_cosmo_group_one amb_smpl_cluster_north01
ambient_cosmo_group_two amb_smpl_domea01
ambient_cosmo_group_two amb_smpl_lonemid_deltas01
ambient_cosmo_group_one amb_smpl_lonetail_drysea01

@startup()
script sc_ambient():
    amb_smpl_cave_domea01.arm()
    amb_smpl_cave_drysea01.arm()
    amb_smpl_cave_entrance_domea01.arm()
    amb_smpl_cluster_mid01.arm()
    amb_smpl_cluster_mound01.arm()
    amb_smpl_cluster_north01.arm()
    amb_smpl_domea01.arm()
    amb_smpl_lonemid_deltas01.arm()
    amb_smpl_lonetail_drysea01.arm()
    sc_cave_domea.wake()
    sc_cave_drysea.wake()
    sc_cave_entrance_domea.wake()
    sc_cluster_mid.wake()
    sc_cluster_mound.wake()
    sc_cluster_north.wake()
    sc_domea.wake()
    sc_lonemid_deltas.wake()
    sc_lonetail_drysea.wake()

script sc_cave_domea():
    sleep_until_timeout(amb_smpl_cave_domea01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_cave_domea01.start()

script sc_cave_drysea():
    sleep_until_timeout(amb_smpl_cave_drysea01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_cave_drysea01.start()

script sc_cave_entrance_domea():
    sleep_until_timeout(amb_smpl_cave_entrance_domea01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_cave_entrance_domea01.start()

script sc_cluster_mid():
    sleep_until_timeout(amb_smpl_cluster_mid01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_cluster_mid01.start()

script sc_cluster_mound():
    sleep_until_timeout(amb_smpl_cluster_mound01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_cluster_mound01.start()

script sc_cluster_north():
    sleep_until_timeout(amb_smpl_cluster_north01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_cluster_north01.start()

script sc_domea():
    sleep_until_timeout(amb_smpl_domea01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_domea01.start()

script sc_lonemid_deltas():
    sleep_until_timeout(amb_smpl_lonemid_deltas01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_lonemid_deltas01.start()

script sc_lonetail_drysea():
    sleep_until_timeout(amb_smpl_lonetail_drysea01.reached(), 20)  # open value, ours: seconds to wait for a player before placing anyway
    amb_smpl_lonetail_drysea01.start()
