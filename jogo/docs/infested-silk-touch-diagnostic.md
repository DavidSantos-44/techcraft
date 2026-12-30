# Infested block Silk Touch discrepancy — ledger only

Exact original parent: `c1a911cecaddf2100b9d3c090b7474e89445091d`.
This branch adds observations, not a correction. Do not merge, activate,
or distribute as a player build.

## Factual reference and exact current behavior

[Mojang, Block of the Month: Infested Block (26 Jan 2023)](https://www.minecraft.net/en-us/article/block-month--infested-block)
describes the regular matching block as the result of Silk Touch and no
silverfish spawning. This is a public behavioral fact, not source code
or an art/data import. No Java JAR, pack, image, music or external media is
read or bundled by this diagnostic.

At the exact parent `survival.rs:block_drops_with` handles the entire
infestation family before loot tables. With Silk Touch it returns the
infested BlockId interpreted as an ItemId. `item.rs` actually registers
the six entries as placeable infested items. The expected counterpart
IDs are taken from this project's ItemRegistry and their actual
`places`: stone, cobblestone, stone bricks, mossy stone bricks,
cracked stone bricks and chiseled stone bricks. Block and item IDs are
not assumed equal. For each the diagnostic prints both identities,
count, actual placement metadata and break time. It tests the raw
fallback and the production `block_drops` wrapper, including no-held and
plain tool controls. It explicitly asserts **observed historical mismatch**
rather than asserting the desired result passed.

`render/mod.rs:break_tick` creates the physical drop, then invokes the
native silverfish carrier only for non-Silk Survival in the Overworld
outside Peaceful. An independent authored ordinary fixture uses actual
selection, held-left mining, native durability mutation and native
`masmorra.peixes` admission. Six Silk variants, one ordinary noninfested
stone and four separate hand/plain/Peaceful/Creative controls are
checked. We record a representative Silk/ordinary-Survival plain
native save via App's existing save_game, direct current reader and a
fresh App load, comparing item, count, wear, carrier, removed block
and unchanged archive. This does not claim that physical OS input,
menu SaveAndTitle, natural worldgen, independently compiled previous
reader, Java RNG or all silverfish behavior have been verified.

## Inherited test status and scope

The original `tests/masmorra.rs` assertion for Silk explicitly expects
the infested item ID. It remains untouched, including its misleading
historical expectation. Prior full-matrix candidate runs on the same
base showed existing compiler errors in that integration target, so
this append-only isolated unit diagnostic must not be conflated with
a green full project suite. There is no compiler fix, suppression,
migration, new feature, runtime change, atlas change or test weakening.
Only two existing source prefixes are appended under test scope, plus
this document and the read-only dual CI workflow. No main/default
change or package. CI logs must explicitly show native measurements;
success means that the current mismatch was reproduced, not corrected.
