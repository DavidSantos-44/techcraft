# Equipped Feather Falling in private T codec

Independent `qa-feather-component-app` test-only feature. No default
enchantment registration, production schema, or new item/block ID.
Extends ICM1 only with equipment tag 4, actual Boots slot 3. Other armor
is existing plain validated armor; nonboots, invalid slot or non-Feather
component refuses before write. Ordinary native core slot is unchanged
(name, durability, existing Protection/Unbreaking), and private
component bytes preserve I–IV exactly. Old DVXL reader rejects ICM1.
The other four carriers retain the prior proof unchanged.

The actual App uses Java inventory hit-testing and equipment route to
equip/unequip. Two real menu save/title/reopens per level plus one
Resistance/EPF/absorption case. The prior arena proof established
minecraft:fall damage source and pearl wall-hit raw5, the existing
DamageWindow admission, Resistance multiplier then Protection + 3*level
EPF cap20, then the real SurvivalState.damage (absorption then HP).
The typed component is read directly from boots, never from a shadow
Probe or identity token. The existing legacy landing and pearl damage
paths remain when no authorized valid equipped component is present.
No armor wear on this source; no gateway/entity/elytra/mount/stalagmite
claim. The private shared window advances by actual App updates at
20 ticks/s (dt bounded like the game), resets on successful load and
is not global combat admission. Hunger is set below the healing
threshold in fixture, so actual measured HP deltas reflect only
the tested damage. No HP value correction after an event.

No rod/Omen gameplay: the previous storage regression runs in its
own child, followed by a fresh disposable T child and raw initial
snapshot for Feather. Normal launcher/marker controls remain denied.
This is a restricted, headless App proof, not Acer FPS or user approval.
