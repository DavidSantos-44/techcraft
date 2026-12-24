# Opt-in ordinary damaged fishing loot (Java 1.21.1)

Primary evidence: official version metadata from
https://piston-meta.mojang.com/v1/packages/467f556e32880aa59b8eb2d209e83d96202cf94a/1.21.1.json.
Server bytes SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c; mappings
03f8985492bda0afc0898465341eb0acef35f570. Read metadata and selected bytecode
transiently in RAM, retained no server archive, art, audio or classfiles.

The fishing junk table carries leather boots (weight 10) and fishing rod
(weight 2) with uniform set_damage range 0.0–0.9 and add=false.
SetItemDamageFunction uses the f32 sampled fraction, clamps 0–1, then
floors (1−fraction)×max damage. UniformGenerator and Mth.nextFloat use
one float draw followed by multiplication with the range and addition
of minimum. ItemStack.setDamageValue clamps to max (inclusive).
Items registers rod durability64 and leather boots durability 5×13=65
from ArmorItem.Type.BOOTS. Current TechCraft IDs/durabilities match.

Independent Java primitive-arithmetic exhaustive reference over 2^24
uniform samples for each max: max64 distribution FNV-1a
75adbc23cb76da1c; max65 distribution digest 2cad3bc84c852340.
Exactly one sample per item has remaining zero. Existing TechCraft
native save rejects durability zero; exact zero is unresolved, never
clamped/redrawn/rewarded. Remaining values are 1–58 (rod), 1–59 (boots).
Feature qa-rod-junk-damage consumes one independent deterministic
TechCraft 24-bit draw for a selected gear entry. This is a matching
distribution and numeric transform, not Java RNG sequence or seed parity.

Ordinary rewards have existing item IDs, no names, no enchantments,
no new typed components, exact wear. No fake metadata. Existing
typed casting rod retains its own component/name, pays one wear and
XP1–6 only for successful supported catches. Junk supported nominal
weight improves from 61/100 to 73/100 (83/110 Jungle), except the one
zero-remaining sample. Missing lily pad/tripwire hook and name tag,
treasure bow/rod/book random enchant selection remain unresolved.
Treasure bow and rod have different range 0–0.25 and levels30 random
enchantment function; do not reuse the ordinary junk rule for them.

Actual signed Rod-room disposable App probe searches deterministic
TechCraft seed witnesses using the real clock and pool; then uses
actual click/cast/reel, checks ordinary worn result and source-rod
wear/XP, and reopens both. Seed search is diagnostic only, never a
runtime gameplay selection. No new DVXL version, Item/Block IDs,
normal activation, stage/launcher changes or published preview.
