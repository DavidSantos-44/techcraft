# Silverfish native hiding material discrepancy and narrow correction

Exact R4 parent: `7dfaa730dd917df3746b0d7f3019626d2a9c47a8`
(run 52780396694 both final success; the isolated raw historical red
evidence was retained and both separately repaired nine-test targets
passed). Main remains the older `c1a911cecaddf2100b9d3c090b7474e89445091d`.
This diagnostic adds no correction, main change, package or default.

## Historical diagnostic and factual/native source evidence

[Mojang, Block of the Month: Infested Block (2023)](https://www.minecraft.net/en-us/article/block-month--infested-block)
describes infestation counterparts of stone, cobblestone, deepslate
and stone-brick variants. [Mojang, Caves & Cliffs Java Part 1 (2021)](https://www.minecraft.net/en-us/article/caves---cliffs--part-i-out-today-java)
distinguishes mossy versions of cobblestone and stone bricks. The
official issue tracker indexed MC-167357 as a reported inability
to infest mossy cobblestone, linked from MC-253341. The issue pages
were not readable through the available public interface, and no
authorized exact Java 1.21.1 local run was available. The report is
corroboration, not a source-code/AI timing or complete Java behavior
claim. No protected source, JAR, art or audio is fetched.

Exact `masmorra.rs` blob 3fadaa02 is identical in R4 and main. Its
existing `Estado::esconder` matches stone, cobblestone, stone bricks
and **MOSSY_COBBLESTONE** to infestation indices 0, 1, 2, 3,
respectively. No matching entry exists there for mossy stone bricks.
Base Block212/Item462 places mossy cobblestone; Block1602/Item1602
places mossy stone bricks. Infested variant3 Block3614 is named
"Tijolos musgosos infestados". R4's corrected regular manual Silk
path returns Item1602, so an actual hide followed by Silk can convert
212/462 to a different base block/item. This is a native material
identity discrepancy independently of the external source. Variant3
texture metadata is a separate held visual concern, not modified or
claimed visually validated here. No broader host family, mobGriefing,
spawn rule, attack, timer, deepslate, cracked/chiseled or visual change
is proposed.

## Observation gate

Six separate authored ordinary Survival cases on a contiguous
resident dirt floor. The actual native left-held ray and plain
pickaxe mine a real infested stone and release one real Peixe, with
wear and no drop. No direct carrier insertion, esconder/mover call
or idle injection. Native Player physics moves over the safe corridor
to a stationary position farther than 10 blocks from the carrier.
This controlled relocation is isolated from the subsequent native
App `tick_masmorra` calls: it is not concurrent OS/Redraw play or Java
timing parity. The real App scheduler is then called with twelve
0.25 s samples under Normal Survival. Each actual host, Peixe count
and idle observation is printed before asserting historical behavior.
Only one offered side cell exists, with dirt support and other
eligible positions absent.

* Existing three positive stone/cobblestone/stone-bricks cases.
* Mossy cobblestone actual transition expected 212 → 3614, real
  carrier disappears. Native save/current reader and fresh App cold.
  Native player physics returns, selected pre-authored Silk pickaxe
  mines the actual hidden block. Only the actual Item1602 regular
  stone-bricks drop is expected; no fish, wear one, same old plain
  tool. Thus input material was different, not a desired result.
  A second actual native save preserves this observed drop.
* Mossy stone bricks expected to remain 1602 and carrier persists:
  real save/current reader and fresh App cold preserve exact material
  and carrier.
* Dirt negative remains unchanged, real carrier still resident.
  No claim of total host registry or timing equivalence.

Three actual native witness archive bytes exist only in a fresh
explicit CI root, with exact marker and exclusive new-file writes.
A separately compiled exact c1 native reader reads each actual
archive, verifies block/item/carrier/wear and no rewrites; only logs
are uploaded. No executable/save/user assets are delivered.
The original R4 production and test bytes stay intact; this isolated
workflow also reruns its corrected registry+App tests and nine
current repaired masmorra controls. It does not invoke or relabel
the older raw R4 inherited-red comparison as green. A successful
diagnostic reproduces the historical mismatch, not a corrected AI.

## Exact native variant-3 material correction

Historical diagnostic exact `d243c23d501ccb79dbd36dd15673b79a81f7517a`,
run 52787090547, both operating systems final success. It observed
212→3614→1602, one carrier consumed incorrectly, ordinary mossy bricks
1602 rejected, actual cold witness bytes 1154/1172 and third archive
1196, individually read with the exact c1 native reader. The three
existing positive controls, dirt refusal and R4 registry/App/nine
tests also passed. Historical diagnostic remains verifiably separate.

The only production change is replacing the variant-3 match in
`Estado::esconder` from `MOSSY_COBBLESTONE` to the existing fully
qualified `crate::estruturas_menores::MOSSY_STONE_BRICKS`. No change
to the other host matches, selection order, timing, movement,
Attacks, texture, registry, worldgen, archive format, spawn policy or
global AI rules. In particular no other host family was added and
the historical variant-3 texture remains an independent issue.

The exact unmodified diagnostic is rerun from its detached parent
and its observed legacy mismatch must remain present. The same
current authored six-case test, with only the new expectations and
stock/wear receipts, verifies mossy cobblestone 212 remains 212 with
its native Peixe still resident, while true mossy bricks 1602 change
to infested3614 with the carrier disappearing. Both cases save and
cold load using actual native game methods. After cold the player
uses native physics to return, selects the same originally supplied
Silk pickaxe, performs native mining and receives exactly one
regular Item1602 placing Block1602, no new Peixe or extra inventory
item. Both tools remain, one wear on the original plain tool and one
wear on Silk; actual post-mining save and a separately compiled exact
c1 reader verify the archive. Existing three positive/dirt negative
cases remain unchanged.

A fail-closed baseline comparison parses all 6 exact observed
results, 72 idle observations per original/current run and 7
native physics walks per run. All 66 preterminal idle receipts,
four unaffected terminal receipts, original mining tick counts
and native movement receipts must be identical, only the two
variant-3 terminal outcomes may change. Six current tool/stock
receipts must be exact. Original and current logs are retained
separately, no blind positive classifier or broader Java behavior
claim. The unchanged R4 corrected registry/native App and current
repaired nine masmorra tests are rerun. Original R4's separate
raw inherited-red results retain their original meaning.
No main, default, user package, external media or old fixture edits.
