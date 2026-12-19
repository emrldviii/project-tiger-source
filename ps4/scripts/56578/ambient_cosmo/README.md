# ambient_cosmo

Ambient squads of the Cosmodrome (world `ambient_cosmo`), the world a public instance of Earth runs when
`D1_AH_PUBLIC_AMBIENT=1` (see `public_host.rs`, `ambient_world_of`). Authored for this project from the row names of
the content export; it is not Bungie's script.

Region 48 (slice set 48), bundle `0xa2f66e1a`:

| What | Label |
| --- | --- |
| The nine groups `amb_smpl_<place>01` (cave_domea, cave_drysea, cave_entrance_domea, cluster_mid, cluster_mound, cluster_north, domea, lonemid_deltas, lonetail_drysea) and their squad counts (1 or 2) | row |
| Each group: squads take the group's objective, a player in its volume (monitor) opens it | inferred from row names |
| Placing a group's squads once, on a player or after 20 seconds | ours |
| the 20 seconds to wait for a player | open value (ours; no capture) |
| Not placing a group again once dead | ours |
| Firing areas, squad groups, `pm_domea_*` monitors, Sparrow pod cage, vehicle grid, `patrol_beacons[0..2]` | not written |

Other regions of this world (56, 88, 96, 160, ...) have no script yet, and neither do `ambient_moon`, `ambient_venus`,
`ambient_mars` or `ambient_hiveship`.

Checked offline only: `lab/script-runner/simgame.py` against a synthetic export built from the row names (all nine
groups, 14 squads, place at 20 s). Nothing here is seen in the game yet.
