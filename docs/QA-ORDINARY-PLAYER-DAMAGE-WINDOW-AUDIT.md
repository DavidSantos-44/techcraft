# Ordinary player hurt-window ownership audit (candidate-only)

Base exact `4d9d4a14e1e8c376382f862a0a0c3472e3d7a9b5` receiver readiness, itself G78. No new source downloads; no native ordinary terminal, manual ignition, default behavior or save codec activated.

## Identified actual player damage producers in this base

The central `SurvivalState::damage` in `survival.rs` applies positive post-reduction damage directly to absorption and health, calls totem on death, and has no ordinary generic hurt-window admission. `damage_reduced`, `damage_reduced_blast`, `damage_reduced_direct_arrow`, typed armor/fire variants, and `damage_reduced_accepted_source` feed it after their respective gear reductions; a source that already accepted a window may use the latter. The following inventory records actual calls, not just MobKind names:

| Actual producer family | Code verified in exact base | Existing authority |
|---|---|---|
| Ordinary hostile melee/contact, multiple contacts aggregated into MobOutcome, cave spider/husk effects, guardian thorns | render/mod.rs update, attack/guardian branch and mobs.rs outcome | Legacy reduction, ordinary shield branch may suppress hit before damage. Aggregate cannot reconstruct per-source source order. |
| Creeper autonomous old blast, TNT, crystal, Wither blasts | render/mod.rs creeper_explosion, detonation, crystal and wither explosion branches | Legacy damage_reduced_blast and different impulse/terrain policies. |
| Ordinary skeleton/player/dispenser arrows, tipped arrow effects, blaze/ghast fireball, Wither skull, drowned thrown trident | render/mod.rs tick_projectiles_with_loot | Legacy direct-arrow/reduced path; shield may reflect/consume before damage. Selected signed contact intercepted separately. |
| Fall from movement, legacy pearl impact, void | render/mod.rs update and tick_projectiles | Direct legacy damage; special typed Feather Falling route is signed only. |
| Shulker bolt, Dragon/Wither contact and breath | render/mod.rs shulker update and boss update | Legacy reduced/direct magic. |
| Silverfish, Warden, pufferfish, Bee sting, ordinary phantom | render/masmorra.rs, render/cidade.rs, render/cod_ui.rs, render/mod.rs bee tick, render/phantom_qa.rs | Legacy direct/reduced. |
| Lava/fire, cactus, berry, drowning, suffocation, campfire | survival.rs environment/contact ticks, render/mod.rs update | Legacy timers/armor/bypass variants, not generic window. |
| Poison, wither, starvation | survival.rs tick | Legacy direct damage; hunger/regen/absorption expiry also write state without being generic damage. |
| Ordinary instant potion, drink, splash, lingering/cloud and tipped arrow | alchemy.rs direct health/effect application and render/mod.rs contexts | Ordinary legacy direct damage/heal/effects; signed magic separately. |
| Native ordinary pearl fall | pearl_ordinary_app.rs ordinary_pearl_impact | Private Runtime.damage passed to apply_fall_damage_qa, actual accepted raw 5, reduction/absorption and no generic sharing. |
| Signed pearl trial, Feather Falling, magic trial, goat run-up | render/pearl_qa_app.rs, render/feather_runtime_room_app.rs, magic_combat_qa.rs, render/goat_native_app.rs | Separate private windows; explicitly not ordinary global owners. |
| Signed Creeper blast plus authenticated zombie/skeleton contact | render/creeper_terminal_app.rs, render/player_contact_app.rs | One selected signed TerminalEffects.window, shared only within its explicit source/receiver scope. |
| Unclassified public HP writes or new damage producers | public SurvivalState.health, any unaudited path | Explicit unknown, not zero history. Actual fully absorbed legacy damage can reduce absorption without changing HP. |

Source owner timing: render/mod.rs RedrawRequested passes raw dt into update_world_if_playing. ordinary_pearl_tick executes under tick_projectiles within update, before end-of-frame advance_native_world_clock. Pearl Clock (pearl_ordinary_core.rs) uses archived f64 phase and dt clamp0.25, native WorldClock uses integer phase and dt clamp0.1; actual 200ms App update therefore ages the current private pearl hurt window four ticks while world advances only two. This is not an interchangeable owner. Signed Feather room uses its own fractional tick, signed goat/native Creeper follows completed native world ticks, signed magic/pearl trials own their own counters. Existing legacy hit/cooldown clocks have their own semantics and were not converted.

Source transient lifecycle: exact existing DamageWindow audit resets invulnerableTime/lastHurt at NBT reload; G78 ordinary pearl Runtime reset on load/owner death, view reset on dimension transfer (not a new generic player window). Actual proof preserves health and already consumed pearl on cold with fresh window, no replay.

## Read-only adapter, no ordinary shared readiness

The adapter observes the *actual existing private pearl window*, live pearl and native world phases and signed owner presence. It can compare a hypothetical source geometry-selected raw explosion amount after existing difficulty scaling, and an explicit hypothetical shield decision, using a copy of the real pearl window. It cannot authorize a new hit or compare unknown legacy histories. No shield/armor/HP/inventory/world/loot/damage-window mutation; no terminal hook. At actual raw5 pearl impact, lower raw4 is refused, higher raw8 would admit difference3, blocked hypothetical zero is refused during same window. Actual process still proves ray, debit, impact, cold and hanging behavior. Actual App update + legacy direct/fully absorbed bypass test demonstrates why this comparison does not prove ordinary shared parity.

Next: choose a single authoritative completed player clock only with exact source-order migration, retain load/respawn/dimension semantics, migrate or explicitly authenticate every actual ordinary hit/zero-blocked source and legacy aggregate contacts, then integrate with all ordinary receiver, terrain, item and loot state. No claimed readiness until then.
