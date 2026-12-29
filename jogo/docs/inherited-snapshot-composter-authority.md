# Inherited snapshots and native composter authority diagnostic (QA only)

Exact parent: `c1a911cecaddf2100b9d3c090b7474e89445091d`.
This is a separate, append-only test investigation. It does not change any
production logic, `PartialEq`, feature, atlas, block ID, renderer, save,
integration fixture or old expectation.

The prior candidate A R6 actual GPU/native/cold/reader tests passed on
Linux. Its all-target regression classifier remained red. Three inherited
integration tests also failed on the exact prior checkout (not caused by
the visual adapters): `dot_agua_cpu`, `dot_rio_proveniencia`,
`dot_voo_streaming`. The question is whether native composter authority
alone accounts for the snapshot difference, or whether meaningful water,
lighting, boundary or mesh differences exist.

Source evidence on the exact parent:
- `ChunkSnapshot` derives equality including `composter_levels`.
  Callback legacy capture initializes it to None. The world-aware
  capture explicitly copies common native rows; it produces Some(empty)
  even if there is no nonzero composter state in that chunk.
- The distinction is intentional at mesh selection: Some(empty) still
  supplies the correct native level-zero shape for a real composter,
  whereas None uses the old unscoped fallback. It must **not** be erased.
- Diagnostic compares every other field independently (position, tint,
  blocks, both light channels, summaries, river, furnaces, barrel,
  candle, copper). It reports the first actual field difference and
  fails rather than normalizing it away. Plain controls require
  None vs Some(empty), exact real section meshes including transparent
  vertices/indices, then exact full snapshot/mesh equality only after
  calling the existing authority-aware metadata refresh on the legacy
  snapshot. No global equality relaxation.
- Recreate exact halo matrix seed17, 3 dimensions x ocean/no-ocean x
  loaded/removed/restored (18); cold-river seed10972397103727567392
  at world(-3592,-753), exact current-flow tile+code checks; and native
  planner/worker Normal arrival prefix of the original seed61 route
  until the original failed ChunkPos(5,2). This is not a replacement for
  the original full two-seed/three-arrival streaming regression.
- The real native common-composter control uses a block at actual
  resident coordinates, native use/debit of pumpkin pie and maturation
  ticks. Levels 0..8, exact native rows, distinct native ready geometry
  from legacy None, 4 surface vertices and fallback fill height, native
  ready tile, existing synthetic catalog and no-local fallback. Each
  refreshed reference must match the full native snapshot/mesh.
- The original native composter unit test runs unchanged first as an
  independent prior control. No external assets or player saves used.

Dual runner, exact existing `main-consolidada`, gated unit diagnostics.
No performance or user-screen claim; no gameplay fix or release promotion.
Any unanticipated field/mesh/native control difference remains red and
goes back to diagnosis. Existing integration tests are intentionally
unchanged and retain their full historical assertions.
