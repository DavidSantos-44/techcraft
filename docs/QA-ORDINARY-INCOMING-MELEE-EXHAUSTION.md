# Ordinary incoming melee exhaustion diagnostic

Exact dual-final parent 73e5bf7d47b96a582b13fbe4f7863bf6909c6622. Public factual [Food](https://minecraft.wiki/w/Food) documents 0.1 exhaustion for each distinct incoming attack normally mitigated by armor, [Melee attack](https://minecraft.wiki/w/Melee_attack) describes ordinary mob melee, and the [official Java 1.19.4 release](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-19-4) documents the damage-type-specific exhaustion attribute. These do not establish exact Java 1.21.1 source type values, damage acceptance phase, multi-hit aggregation, absorption, shield, or immunity ordering. No protected code or assets are accessed.

The current native App consumes the shield-filtered ordinary MobOutcome total through damage_reduced with no exhaustion charge. The generic damage route also serves other sources; this test does not change it or claim every damage source should cost the same. PlayerStrike has no explicit source kind/damage-type identity; single Zombie only here, not a general aggregate or owner claim.

Each fresh disposable in-memory fixture has one authored ordinary native Zombie, authored Survival hunger10/saturation0 or1/exhaustion3.9, no armor, stationary player, night, and safe dry platform. One actual App update permits native AI contact/cooldown and actual HP20-to17 damage, or distant no-contact control. It compares same elapsed frame, food state, movement and inventory. Creative and existing shield raised/held rejection controls observe the actual native route; no injected strike/HP or physical OS input claim. The shield control must demonstrate actual native cooldown and shield wear without HP or food change.

Diagnostic only: old behavior is the asserted subject, not a fix or full Java damage policy. Exact prior health recovery/cold/current and old readers, hunger debit/current and prior original diagnostics, native Hard death/totem/partial, old Normal byte controls and eight independent regression targets remain required.

No user saves, product runtime, defaults, main or package changes.
