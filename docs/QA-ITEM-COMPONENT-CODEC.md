# Authenticated item component snapshot (test-only)

The independent `qa-item-components-codec` feature depends on the
four-byte value prototype, but its adapter exists only in a test
binary with both Astra profiles and authentic T process binding. This
is not a game registration or new DVXL version. The disposable
`mundos/qa-item-components` scene is confined to seed 42, Overworld,
exact marker and path; no method accepts an environment variable alone.
The test package uses a synthetic launch identity only, not game assets.

The first supported set is inventory, active Overworld chests, DPT1
slots and ground rows. Save uses actual App save/title and load. Strict
preflight rejects other dimension inventories/drops and any nonempty
untested container/activity (armor/offhand/ender, craft/cursor, tech,
stations, mobs, frames/stands, campfires, projectiles, optional sessions).
This intentionally excludes equipment and real gameplay effects.
Supported values are temporarily stripped only from the four actual
main-thread storage paths, their exact core is retained, and the
original native save routine runs via one explicitly authorized
projection. No World clone, global save guard bypass or SHK packed
mode. Full values restore after every Result return before control
returns to App. Legacy APIs remain blocked after any test mint.

ICM1 is one atomic private file, not a new DVXL number. It embeds the
unchanged DVXL bytes from the existing serializer plus SHA256 and sorted
canonical path/slot/component rows and CRC. No two-file commit. Read
validates old native reader, exact digest, path/dimension and core slot,
unique ordering, canonical re-encoding, bounded component levels,
and restores detached data only after validation. The external
legacy reader rejects the ICM1 magic, never silently opens bare core.
Ground rows bind only to the immutable snapshot/order, not stable
entity identity. The disk write checks the immediately previous file
hash again before rename; malformed or changed previous data refuses.

Next: broaden audited carrier paths and component/gameplay rule tests;
do not treat test-only projection as production persistence or runtime
activation. No change to world generation or visual quality, no FPS claim.
