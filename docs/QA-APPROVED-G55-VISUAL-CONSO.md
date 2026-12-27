# G51–G55 and 170–185 reviewed consolidation candidate

Parent: 5300dfbee4a7babec69df17b86b480794b4325ab (all sixteen approved visual rigs + exact G51 native candidate; main is untouched).

G55 source: cf36a7afa5074cac9b046327e2ab1e97dc132ed7 (the approved ordinary preview with recovery compass), with 137 copied exact Git blobs. The four explicit merges are Cargo feature profiles, render integration, mob definitions, and save wrapper ordering. Scope: ordinary hopper/composter, brewing and dispenser automation, swamp/lily, hut resident cat/vines/world clock for new worlds, grindstone/stonecutter, recovery death record and actual compass item. Existing signed QA gates are not enabled by default. G56 onward and separate remaining feedback are outside this candidate.

The G50 and G51 prior profiles remain available, plus G55 recovery-off reference for exact feature-off witness. Brasa remains the outer archive envelope, with G55 NWC1/HCT1/HPC1/CMP1 inside only when actual records require it. The existing mixed G51 archive test is retained and a five-layer exact reencode test added. No installed or external Mojang files are required; CI disables external data for process/smoke paths. Full dual matrix and Linux isolated GPU portraits must pass before the candidate qualifies. No Acer FPS or new screen approval is inferred.

Source and profile gates are documented in the workflow. The pinned prior tree and each exact copied/merged blob are checked before compiling. Old profile references are intentionally kept for byte equality and refusal evidence. No changes to main, old user saves, updater or release are made here.

## R2 correction

The original candidate 0fda326181761a0aad58076a5ea4e06b0daf454a failed two strict upstream local atlas integration tests (4→9 and 77→82 applied textures). The issue was always adding the five procedural recovery atlas pages to every external texture pack after its import counters had been computed. R2 preserves loader fallback and exact prior atlas layout: only a page containing valid local art is imported and counted; fallback pixels remain in the generated atlas, including missing frames within a partially imported page. No existing test assertion is changed; a new independent partial/no-art test verifies counts, exact untouched pages, and retained HUD fallback. R2 is a separate direct child of the original G51+16 candidate, not a rewrite of the failed branch. Prior G55 source tree identity for the two corrected paths is recorded in the manifest; the other 135 remain exact.
