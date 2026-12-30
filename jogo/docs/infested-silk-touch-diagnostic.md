# Infested block manual Silk Touch correction — isolated QA

Previous exact diagnostic parent: `87afc950cdd3dc3adfdacb4a1c93c2c5e39a409a`,
directly based on main `c1a911cecaddf2100b9d3c090b7474e89445091d`.
The unmodified historical diagnostic remains separately green on both
Windows and Linux, run 52767457161; it observed all six old infested
item IDs 3611–3616, actual mining, wear, carrier and two cold saves.
It did not pretend the old result was correct. Before any corrected
witness, CI reruns both unchanged historical unit diagnostics in a
detached checkout of that exact parent, recording their full markers.
This branch has no
default/main promotion or package.

[Mojang, Block of the Month: Infested Block (26 Jan 2023)](https://www.minecraft.net/en-us/article/block-month--infested-block)
describes the regular matching block as the result of Silk Touch and no
silverfish spawning. This is a public behavioral fact, not a source
code, art, audio or data import; external resource loaders are
explicitly off in QA.

## Narrow production change

The existing special branch in `survival.rs:block_drops_with` still
precedes every loot table. It now maps the six native infestation
variants to matching regular **item** constants ONLY when Silk Touch
is present, `explosion_radius.is_none()` and `has_entity` is true.
The exact regular item IDs are 3, 11, 440, 1602, 1806, 1603 and their
placement BlockIds are 3, 11, 185, 1602, 1806, 1603; item and block IDs
are not conflated. No-held/plain remain empty and all three old
nonmanual context combinations retain the exact previous infested item
with Silk Touch (not asserted as Java parity; deliberately outside this
scope). This is not a broader loot-table/explosion/entity-source
correction.

The existing native left-break path still gates Peixe emergence by
non-Silk ordinary Survival/Overworld/non-Peaceful. No change to its
implementation, wear, break time, infestation catalog/items, worldgen,
save schema, texture, Peixe AI or hiding rules. In particular the
historical mossy-cobblestone hiding/variant-3 mapping is a separate
unresolved behavior question, not changed here.

## Evidence gates

* Six regular manual item/placement identities in raw fallback and
  actual runtime loot wrapper; no-held/plain, 18 preserved nonmanual
  Silk combinations, no-held/plain under those contexts, existing
  mining-time comparisons and ordinary Stone control.
* Same 11 independent authored, native App held-left selections:
  six regular Silk drops, plain/hand actual Peixe, Peaceful/Creative
  refusal and regular Stone. Actual wear, count, native carrier.
  Collect each actual Silk drop through the existing native pickup
  routine with stationary authored near position and normal delay;
  select the collected slot, aim at real floor support, native
  right-use places the actual regular block and debits the item.
  No scripted creature, fabricated drop or ownership.
* Representative Silk and plain cases each save the post-break,
  pre-pickup state through real App save_game, direct current reader
  and cold fresh App load with exact item/wear/carrier/unchanged bytes.
  A signed-by-content disposable CI witness root retains both actual
  archives only long enough to read with separately compiled
  exact previous native source, from a detached worktree. Only logs
  are uploaded; no executables, art or save fixtures distributed.
  This is native App input and save/load, not physical OS input,
  menu SaveAndTitle, Java source-code parity or all silverfish rules.
* Existing full `survival` integration controls retained. The original
  `tests/masmorra.rs` changed only the obsolete expected Silk ItemId
  assertion. The exact previous AND current masmorra target runs
  retain full logs and exit statuses; any failure remains red,
  including inherited compile errors. No unrelated repairs or waiver.

Only five paths: narrow production branch and existing new test in
survival.rs, existing new test-only render suffix, exact original
erroneous test assertion, this documentation and isolated workflow.

## R3 harness continuation (no runtime or test change)

Exact previous correction `23ba82d918eb42adf273029f7ecc80d593c844b8`,
run 52770958617. Both operating systems passed the detached historical
unit diagnostics, corrected induction/actual mining and native
pickup/right-use, both current cold loads, the independent previous
reader and all 11 existing survival tests. The overall jobs remained
red: previous masmorra target exited 101 (five E0061 stale
`Gerador::ativo` static calls and one E0308 typed-generator assertion).
The wrapper invokes bash with errexit enabled; the earlier script
`set -uo pipefail` did not disable it, so the second target did **not**
execute. No current-target result was established. R3 changes only this
workflow and ledger, explicitly capturing both cargo and tee statuses
with errexit disabled during both pipelines and restoring it afterward.
Both full logs are kept; any nonzero cargo or tee still makes the step
red. No previous or current compiler failure is waived and no tests
are repaired in this revision.

## R4 isolated test-API compatibility repair

R3 exact `529b4135354cca4c2fa7dc3dbf21d655f773994f`,
run 52774800053, both Windows and Linux, captured prior=101/current=101,
prior_tee=0/current_tee=0. The five E0061 calls and one E0308 assertion
were inherited, with current natural-test line numbers shifted by one
because of the approved Silk expectation. All native/reader/survival
checks before these two compiler exits passed. This is not a runtime
failure of the corrected native Silk path.

R4 repairs only the six stale test expressions in
`jogo/tests/masmorra.rs`. Existing type-specific Gerador instances
are used for the pre-existing distance and light assertions; the
torch test uses the same native Zombie instance through both checks.
The real deterministic dungeon plan supplies its native generator
kind for the previsit active predicate. After the ordinary visit,
the test checks the exact position's indexed typed generator and
its actual active predicate, retaining the original chest/loot and
geometry assertions. No broad API shim, fixture replacement, worldgen
or runtime change.

The workflow pins rustc 1.101.0 (4fe83d837, 2026-12-22), the exact R3
compiler. Exact previous R2 and exact raw R3 worktrees rerun the
unrepaired integration tests and preserve both full raw logs. Their
expected historical RED status must reproduce 101/101 and six errors
with exact codes, locations, summary and full 3,874-character SHA-256
payloads; only ANSI and CRLF are normalized, paths remain platform
exact (the historical Actions transport timestamps were removed).
Any extra error, different diagnostic, status, compiler version or
log-write failure is a failed gate, not classified as inherited.
These gates explicitly report RAW_EXPECTED_RED rather than calling
the original unresolved suite green.

After this proof, the previous detached test alone gets exactly the
same six compatibility repairs, with its original infested-Silk item
expectation restored. The current checkout retains the corrected
regular-Silk expectation. The separately executed repaired suites must
both run all nine existing tests and pass, with both cargo/tee statuses
recorded and no skip or waiver. The earlier detached original R2 unit
tests, current native App mining/pickup/right-use, both current cold
saves, previous-reader witness and survival11 continue unchanged.
No binaries, archives or media are published; only logs.
