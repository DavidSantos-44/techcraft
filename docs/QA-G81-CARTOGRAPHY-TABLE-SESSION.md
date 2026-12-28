# G81 — detached cartography-table transaction model (QA only)

Base exact `c56b9bb05ea5a463320cbd6c12882c4c86c77d8d`. This is not a
playable map feature, not the G43 craft test repeated, and not a save or
item-component migration. All four modules require `cfg(test)` and the
isolated `qa-cartography-table-session` feature.

Immutable prior source from `4eb815418e0611c3ece0419d937ea0a92404a4fe`,
previous dual-OS run 51756196336:
- core `f232d43d757fc70b4c52c72c321fd203b0a35c98` (24,399 bytes)
- numeric sampling `3635b0384a20695de9fae1a50fe0e25f1bc4d2a0` (6,439)
- RGBA palette subset `a4bf3236629a5e1b729ca03f61f18dafc812d985` (5,467)

Source-backed Java 1.21.1 facts are the prior G41 center/zoom audit
(`docs/QA-G41-CARTOGRAPHY-JAVA-CENTER-ZOOM.md` on the prior branch):
ordinary map grid `128*(1<<scale)`, floor center including negatives,
scale 0–4, pointer tracking flags true/false, clone shares existing MapId,
lock makes independent raster snapshot; zoom paper creates a new identity
and fresh blank pixels with old center re-snapped, retaining dimension/
tracking. Locked maps can clone, cannot lock or zoom. Core preview never
allocates/debits; core commit consumes one map and one material.
The bounded 512 store is a QA limit, not a Java limit. MPC2 remains
a standalone technical byte codec, not DVXL.

New technical session owns two typed input slots and cursor; result is
an ephemeral lease, not an allocated third stack. Explicit exchange
with a caller-owned slot, validated typed input click, checked cursor
destination, all-or-none close return; stale source, stale session,
allocation lease, capacity, incompatible cursor/slot, unknown map ID,
scale cap, revision overflow and partial close plan are tested for
exact unchanged state and encoded store. A close with insufficient space
refuses and retains every item. The ordering/close return policy is
a conservative internal contract, NOT a claim about Java ScreenHandler
quick-move, right-click splitting, drag, inventory ordering, dropping
on close, creative clone, block interruption or reachability. Those
require additional source-backed audit and actual UI entry testing.

No actual cartography-table block, pane, registry definitions, MapItem,
ItemComponents, App, normal recipe, save projection, texture/asset, local
JAR, generated visual or old-reader version assigned. Legacy treasure
1809 remains a static map icon/loot and is excluded by the recipe import
guard. Old proposed 4200–4202 overlap current hay/mycelium block/item IDs;
G43 component tag4 overlaps current skeleton bow tag4 (helmet tag5).
The test-only registry absence assertion is not a reservation or a
full-profile/branch vacancy guarantee. Normal `write_slot` rejects
non-empty typed components; `slot` restores EMPTY and does not inherently
reject every arbitrary new ItemId. A future live carrier needs independent
namespace, structural scoped all-porters projection, atomic new version
and old-reader/stripped-envelope proof before any delivery. Legacy
headless MCQ1 source and local synthetic catalogs are not proof of a
runtime save. No authorized real JAR was checked in prior CI.
