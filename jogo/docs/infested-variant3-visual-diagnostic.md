# Infested variant-3 visual material and menu capacity — historical diagnosis and isolated correction

Exact parent `d0aeb8cdfa2e98ec9ca3a6ca60652529227f16cb`: the isolated
native hiding correction (run52790950378 both final green) makes
actual ordinary mossy stone bricks (Block1602/Item1602) the matching
variant3 host (Block3614/Item3614). It does not change any artwork.
Main and release remain unchanged.

Current `masmorra::textura(3)` returns the existing mossy
*cobblestone* tile (168), although the registered item and
matching native host are mossy *stone bricks*, whose existing
tile is `TILE_MOSSY_STONE_BRICKS`. The native BlockRegistry sets all
three faces from this array and ItemRegistry copies the same
tile into the item. Existing terrain meshes, inventory meshes,
ground cube, held cube and procedural HUD seed use these
identities. Local `texpack.rs` already imports the two independent
material slots through existing local paths `block/mossy_cobblestone`
and `block/mossy_stone_bricks`. The four reserved masmorra layers
come from unrelated `texturas` and importer paths, not this mapping.
No external resource is fetched; no Java visual assets are read.

A proposed one-line replacement of the array entry is **not
implemented** here. The two registry helpers are cfg(test) only;
they clone/dispose test copies, assert all other definitions intact
and project just the proposed tile. Actual current native terrain,
inventory, drop and held vertex producers run against original
and projected registries with real identities. Existing geometry
and every nonvariant3 mesh control must remain identical. The
procedural hotbar consumes `SlotView.tile` only as a speckle seed:
this is not a local texture image or a claim about David's actual
hotbar art. The infested item remains a full block category (no
extra SpriteAtlas layer), the existing base atlas slots are distinct.

Four tiny synthetic solid-color local texture directories contain
an unrelated stone control and either both mossy materials,
neither, cobble-only, or brick-only. The actual existing importer
runs on each source. The exact full base atlas bytes are checked
against the currently defined importer slots, variants and
fallback-copy rules. No existing local model or explicit item
icon maps infested variant3; the actual personal/creative
placement fallback rasterizes its native inventory mesh when
one of its face materials is present locally. Missing material
keeps the existing procedural fallback. The projected route uses
the real private placement rasterizer with the test-only projected
registry and substitutes only that one raw item model in a second
ordinary bake. This is **an isolated projection**, not a modified
global importer or actual user art. The ordinary raw bake/packer
must exactly reproduce the real current importer atlas first.
Every unrelated per-name raster, local placement route and
packed cell pixel is compared; full/both and neither preserve UVs,
while partial packs may relocate unrelated packed UVs because
the one infested icon membership changes. Base terrain and sprite
allocation remain separate; no runtime atlas or shader change.

A second independent boundary fixture exercises the **actual**
sorted 512-name menu packer using synthetic placeholder raster
inputs, and inserts the real projected bricks-only variant3
raster as a 513th name. The earlier-sorting real name can shift
511 packed unrelated UVs and displace the last unrelated packed
entry. Its original native per-item fallback raster remains
available; no assumption of identical visible fallback filtering
is made. Thus a one-line material change is semantically obvious
but unrelated full-capacity menu displacement is a separately
identified release concern, not silently waived here. Synthetic
colors and placeholder names are not a reconstruction of user
art; they exercise the normal implementation only.

Only six paths: four append-only test source suffixes, isolated
workflow and this document. No terrain/sprite/menu runtime,
mapping, gameplay, assets, default, main or package changes.
Success reproduces the existing material error and records the
projected consequences; it does not approve a correction.

## Actual narrow correction after the green original diagnostic

Exact historical diagnostic `2e138ad9cc9a1ba7c294d234176f7e7fd7457e51`,
run 52797552902, both final green. Current tile168 and projected
existing tile998, native 24/24/36/36 terrain/inventory/drop/held
vertices changed only tile; fourteen other mesh controls unchanged;
terrain layers1330 and sprites1956; both/neither local source maps
preserved other UVs, partial local packs shifted six other UVs with
per-name raster pixels preserved. Actual 512/513 packer boundary
displaced one unrelated packed name and shifted511. It did not prove
user-local pixels or approve a fix.

The isolated revision changes only the variant3 `textura` array
entry from existing mossy cobblestone to existing mossy stone bricks,
and the actual local inventory packer entry point. Shared pure
eligibility (48×48 nontransparent atlas raster) and capacity (16×32)
are byte-equivalent to the original packer; normal sorting, padding,
sizing, truncation and pixel copying are unchanged. Targeted guard:
only the native placement fallback of the exact variant3 name,
correct local stone-brick tile present, old cobble tile absent,
target eligible, at least512 other eligible names and fewer than512
eligible names preceding the target. This is exactly the case where
the newly eligible target would enter the packed subset and displace
an unrelated existing name. Drop only that target's temporary
`atlas_image`, never its actual local 16px raster, placement
classification, dense-grid fallback, texture, or item identity.
Both/neither/cobble-only and non-trigger conditions use the original
packer behavior. No new slot, budget increase or generic priority rule.

The actual personal and creative fallback draw the retained local
16×16 native mesh raster via `push_baked_hud_sprite` (ordinary RGBA
rect geometry), whereas the packed route uses the 48×48 textureLoad
atlas with six vertices. The target can therefore have less detail
than a hypothetical packed entry at capacity; this is deliberate,
not a claim of equivalent quality, filtering, GPU pixels or
David's actual local art. No unrelated packed entry may fall back
due to this change. Hotbar still uses its existing procedural icon
seed, not local texture image.

## Corrected proof without external art

The exact original diagnostic is rerun verbatim on its detached
source, preserving the previous observed wrong material and cap
evidence. The current native registry and renderer produce the
actual correct existing tile; only disposable test clones reverse
it for the historical comparison. Four synthetic local directories
again exercise the **actual corrected importer**, an independently
rebaked actual menu result, native placement rasterization, and
the raw/dynamic menu routes (target-only historical projection).
An actual high-frequency synthetic local source provides the
current target and an unrelated native raster for the real guard
and packer at 511/512/513 other names and preceding511/512 sort
boundary. The protected cases require exact full prior unrelated
atlas pixels, UVs, subset and fallback raster geometry; the
ordinary under-cap case retains all previously packed names.
Both-present cap behavior and missing-material/nonplacement/
ineligible negatives must not trigger. Actual unguarded
displacement exposes unrelated 48→16 detail loss on the synthetic
native raster; actual local fallback target at protected capacity
uses both native personal and creative HUD paths, with the exact
local 16px raster rect vertices and positive ordinary alpha.
No fake GPU activation, texture repacking outside the normal
path, procedural art substitute, user pack or protected asset.

Separate disposable examples compile the exact original and
current production libraries (no test projection), generate full
terrain and sprite atlas layer bytes with all external loaders off,
and compare both complete streams byte-for-byte and SHA-256.
Expected 1330 terrain and 626 additional sprite layers (1956
total); no binary or raw texture fixture is uploaded. All test
outputs are logs only. Nine paths include the two narrow production
loci, existing four test-only suffixes, new test-only HUD suffix,
workflow and ledger. Main, defaults and player package remain
unchanged. A later user preview is a separate decision.
