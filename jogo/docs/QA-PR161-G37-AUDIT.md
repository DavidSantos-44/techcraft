# PR 161: narrow G37 fauna gate, not a blanket merge

Parents: review source Astra c17a950fc62134a1730a3f86f74c8d730dd7e40b; exact destination Muse 970504cd07c735490256c3d7e0761cc3da42a880.
The base contains native cat arena/village occupancy/phantom scaffolding and a native HorseFleet and UI. The proposed FAU1 duplicates cat storage and adds a second equine carrier; arbitrary ID reuse and cargo not acceptable. Existing files for those owners, world, item and block registries, save codec and atlas remain untouched.

## Narrow port

- Bat: independent test-only resident roost beneath real collision/support, disturbance wake, bounded candidate flight without wall passage. No spawn, ordinary MobKind/model, audio, loot or exact Java flight RNG claim.
- Ocelot: separate trust bit, not a cat/pet owner. Real App mouse use ray and native inventory semantics for raw cod/salmon and controlled accepted/rejected trust rolls. No generation, breeding, natural flee/tempt AI or real RNG claimed.
- Existing App::update/use_right are tested with actual temporary native DVXL scene. Save/load while carrying the unarchived diagnostic refuses rather than losing state. Normal App and save files are untouched because the carrier and hook are **test-only AND feature-gated**. No playable preview is generated. Next promotion requires authentic room and native tagged persistence through save/menu plus exact local visual assets/AI evidence.
- Sources: https://www.minecraft.net/en-us/article/meet-bat ; https://www.minecraft.net/it-it/article/bat ; https://www.minecraft.net/en-us/article/minecraft-snapshot-18w44a . These establish ambient roost and disturbance, ocelot trust rather than taming; they do not establish exact frame movement or 1/3 RNG values. The candidate adapter derives from PR 161, not a copied Java implementation.

## Residual / not promoted

- Parrot: five variants, seeds, cookie danger, shoulders, dancing/mimicry, proper local assets, RNG and state persistence. PR uses one shoulder and broadly imitates arbitrary mob audio; need separate carrier and vanilla-specific tests.
- Endermite: 5% pearl outcome, origin and Enderman targeting, lifespan, player damage/source, native pearl integration and persistence; don't hook unrelated G37 projectile paths or synthetic farm_rng.
- Donkey/mule/skeleton/zombie horse: genuinely absent variants, but do not fork the existing fleet or overwrite equipment. Native horse identity and UI must handle chest with 15 indexed slots, correct breeding/offspring age, trap riders and persistence. PR's LIFO cargo, adult mule and single temporary rider are not adequate.
- Cat: existing systems remain original owners; natural occupied-home rules and cat persistence are not bypassed with PR's >0 occupancy, duplicate Cat, donor ownership or approximate gifts. No claim that all cat behavior is complete.
- No FAU1 integration. A real archive design must reconcile all G37 outer save envelopes and resolve carrier identities before accepting additional records.
