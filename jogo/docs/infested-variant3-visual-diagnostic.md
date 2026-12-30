# Infested variant-3 visual material and menu capacity — diagnosis only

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
