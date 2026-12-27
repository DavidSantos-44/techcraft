# Selected skeleton horse direct spawn egg — source and scope
## Exact existing evidence (no new server/JAR/mapping fetch)
- Base G78 delivered: `05b72b4ec4f5d018978511b19dd2764f443f4295`.
- Detached native body core parent: `bf4d15b1f6b085398400f8f5a66dcb31ad4f9889`.
- Catalog `d3276e53f34e76c2d2e6a19ba8eaf207797c9926`, successful run [52045242776](https://github.com/DavidSantos-44/techcraft/actions/runs/52045242776): `skeleton_horse_spawn_egg`, index 53 (sheep 49), tint [6842447,15066584]. Item 5011 is engine-owned and registry uniqueness is tested under both feature sets.
- Source factual audit `075c20f8aeec8246daf851ca367d62fead14a928`, successful run [52038620627](https://github.com/DavidSantos-44/techcraft/actions/runs/52038620627), job 160901857339:
  - `EQUINE_BODY_FACT`: skeleton horse adult width 1.3964844, height 1.6.
  - `EQUINE_METHOD_FACT SkeletonHorse createAttributes`: MAX_HEALTH 15.0d; MOVEMENT_SPEED 0.20000000298023224d; base Horse attributes.
  - `EQUINE_PRECISE_FACT SkeletonHorse randomizeAttributes`: only native generated jump strength.
  - `EQUINE_METHOD_FACT AbstractHorse finalizeSpawn`: group chance 0.2f; selected solitary adult route only, not group offspring.
  - `SPAWN_EGG_ROUTE_FACT SpawnEggItem useOn`: actual EntityType.spawn, MobSpawnType.SPAWN_EGG, clicked face/relative position and stack shrink.
  - `SKELETON_TRAP_METHOD_FACT`: trap state is explicit. Direct selected body is not armed and cannot invent a trap.
  - Existing factual generic finalizeSpawn records follow-range modifier and left-handed random; not represented by this horse carrier. No complete Java RNG/navigation/initialization parity claimed.
- No external assets, music, code or JAR/mapping downloads. Existing authorized local texture pipeline can compose source catalog tints; fallback remains engine-owned.

## Selected scope and archive
- Feature `qa-skeleton-egg-core` holds the native adult admission, exact open full-cube top only; refuses unknown/sides/slabs/fluid/obstructions/offspring/machines. No item registration in core.
- Feature `qa-skeleton-egg-app` registers id 5011 as typed Equine(Skeleton) in CatalogEgg, not a MobKind alias. Mob-only Egg/by_item remains farm/cage/dispenser contract; dispenser explicitly refuses equine egg without debit.
- Signed separate room, seed 9876511, root `equine-egg-bancada.cfg` / scene `equine-egg-cena.cfg`, no normal-world/cross-dimension/city/trap/farm/cargo/other QA authority.
- EGE1 -> EQE1 -> EQC1 -> HLF1 for positive living horse. EQE1 is a new typed egg-origin witness of seed, persisted use_counter and exact living/dead minted Horse IDs and species; requires EGE1's transient owning read authority. EGE1 also matches canonical equine egg stacks. Zero-stack positive remains owned; old EQC1 bytes outside scope unchanged. Historical raw parsers do not know EGE1 or EQE1. The feature-off gate verifies both actual EGE1 and its one-layer-stripped EQE1. Further intentional double stripping to bare EQC1 is refused by current typed reader; a historic raw EQC1 parser may still accept arbitrary bare legacy data, and its App refuses an unsigned foreign scene.
- No whole-world Java RNG parity; deterministic local primitive draws use existing Java48. No normal-world registration, source model beyond native carrier, offspring or machine claims.

## Planned gates (no CI until separately authorized)
1. Exact core feature on, full G78 base without typed registry, Windows/Linux: actual native body/attributes, atomic invalid-ID/obstruction/random, cold EQC1 and prospective id vacancy.
2. Typed application feature on, Windows/Linux: source catalog/registry and local art regression, core, fresh signed native room actual title Play / Worlds selection / OpenWorld loading with no preseeded current_world, real Save and Exit, cold paused clock and 12 unpaused world ticks with exact native IDs/counter no replay (real survival click/debit and creative tab/free click; same-body and slab refused; two cold EQC1 identities; no stacks/positive body still EGE1; stripped EGE1 and double-stripped current reader refusal; foreign marker and normal creative hidden).
3. After actual positive process, same exact candidate feature-off build tests actual witness and one-layer stripped unknown origin; no special seed/prefix or item read guard added to pretend feature-off is historical.
