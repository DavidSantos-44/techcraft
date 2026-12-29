# Inherited fixed jungle tree profile diagnostic (QA only)

Exact parent `c1a911cecaddf2100b9d3c090b7474e89445091d`. The old
`dot_perfil_arvores::formas_por_bioma_existem_no_mundo_gerado` failed
the same way on candidate A R6 and parent. It expects a seed0 Jungle
giant at x966, base y132, z−814 with 2×2, height27. Its observed failure
was AIR vs JUNGLE_LOG (BlockId203). Do not silently replace the old
coordinate or weaken the original tree test.

Source gates:
- The old anchor is inside ChunkPos(60,−51), local(6,2). Exact SplitMix
  rolls reproduce the historical density/giant decisions and intended
  27-height shape; current root height and other eligibility decisions
  remain to be observed natively.
- Diagnostic reports real terrain heights, biomes, slope, temperature,
  river channel, candidate and spacing-priority competitors; all four
  root same-biome/flat/exclusion conditions and actual block profiles,
  and distinguishes old fixed-base mismatch vs newly denied root.
- Exact current per-output-chunk village/structure predicates copied
  test-locally; no production branch/gate changed. If the root is still
  admitted, actual `generate_chunk` output must prove the native tree
  at current base; a missing/truncated/floating root stays red. An
  unexplained old rejected anchor with native log also remains red.
- Separate bounded deterministic scan centered on the old chunk,
  up to radius16. The first eligible interior, X seam and Z seam giant
  (including four-chunk corner if naturally selected) are selected by
  source predicates only, before observing block geometry. No
  coordinate replacement by searching for passing shapes. If native
  source decisions split among actual touched root chunks, emit exact
  authority and fail even if logs appear compatible.
- Generate native chunks covering the complete root/canopy: require
  all expected logs (4 per layer for giants), each base actual solid
  nonfluid support, non-log above trunk, actual canopy leaf presence
  including top layer, and exact block bytes on reverse regeneration.
  No artificial stamp, structure injection or save mutation.
- Original artificial seam test remains unchanged; it is not proof of
  natural eligibility. Existing integrations remain untouched.

This is append-only test code + isolated dual CI + documentation. No
runtime/equality/atlas/default/main/package changes, no external assets,
no performance or user-screen claim. A diagnostic failure remains
unresolved; the front does not silently change generator behavior.
