# Fishing treasure: complete candidate selection, exact representable rod subset

Primary 1.21.1 evidence: official version metadata
https://piston-meta.mojang.com/v1/packages/467f556e32880aa59b8eb2d209e83d96202cf94a/1.21.1.json.
Server SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c, mappings
03f8985492bda0afc0898465341eb0acef35f570. Examined loot/enchantment facts and
selected mapped method bytecode in RAM, retained no archive or original classfiles.

The treasure fishing rod and bow each have weight1/6, set_damage uniform
0–0.25 with add=false and enchant_with_levels fixed30, options #on_random_loot.
The tag expands one 35-entry non_treasure tag and four additional entries
(binding, vanishing, frost walker, mending), 39 distinct in insertion order.
TagLoader uses ordered ImmutableSet builder, EnchantmentHelper iterates
filtered stream, descending applicable levels (inclusive min/max).
Rod primary eligibility reduces this complete ordered pool to:

| Candidate | Weight | Level(s) | Min cost base/step | Max cost base/step |
|---|---:|---:|---|---|
| Unbreaking | 5 | 1–3 | 5/8 | 55/8 |
| Luck of the Sea | 2 | 1–3 | 15/9 | 65/9 |
| Lure | 2 | 1–3 | 15/9 | 65/9 |
| Vanishing | 1 | 1 | 25/0 | 50/0 |
| Mending | 2 | 1 | 25/25 | 75/25 |

FishingRodItem enchantability1. Selection adds 1 and two bounded 1
random draws, computes f32 triangular spread from two uniform floats,
multiplies by 0.15, rounds transformed level into 26..36. Therefore all
five candidates are always eligible, Unbreaking III, Luck and Lure II
until power32, III at33+, both other candidates I. Weighted first selection;
subsequent continuation draw in [0,49] enters iff <=current power,
filters previously picked/incompatible enchantments, weights remaining
candidates, halves power after the extra selection; levels stay frozen
from initial power. For these five no pair conflicts; no duplicates.
TechCraft uses independent unbiased bounded draws, not Java RNG sequence.
Independent Java f32/Math.round traces at second sample 0, 2^23 and 2^24−1
cover all first 24-bit samples each, 50,331,648 transformed power values;
FNV digests 5628de992e5b53ba, da5522b06d869171, b4a1832a15f7abc8.

Treasure damage range is separate from ordinary junk. Independent Java
arithmetic over all 2^24 samples for max64 gives remaining0..16, three
zero samples, FNV digest 1204059f55d20c75. Zero cannot persist in current
native stack codec; refuse after completing selection, never clamp/reroll.
Uniform float sample and all candidate draws occur before refusal, preserving
the actual weighted candidate process. Any selected Mending or Vanishing
is explicitly unresolved. Only entirely represented sets return the ordinary
Unbreaking bits and/or exact typed Luck/Lure metadata on a rod, no name
invented or unsupported enchant erased. Existing ICM1 Rod scope handles it.

Only this conditional treasure-rod entry is enlarged. Treasure unconditional
support remains2/6 (saddle and nautilus); 1/6 is conditional, three other
entries unresolved. Fish4/4 and nominal junk73/100 preceding branch intact.
The actual diagnostic App searches an independent seed witness, then catches
and saves the complete rod, equips via actual inventory click, uses it to fish,
checks wear/XP and reopens. Existing TechCraft Unbreaking counter is retained
and not advertised as Java RNG parity. No gameplay seed search.

## Explicit unresolved other enchant loot

- Bow primary pool: Unbreaking5, Power10, Punch2, Flame2, Infinity1,
  Vanishing1, Mending2. Infinity/Mending conflict; BowDraw current source
  pays one wear unconditionally, ignoring even Unbreaking. No enchanted bow
  is awarded in this candidate; metadata-only preservation would misrepresent
  actual use. No bow behavior edits in this branch.
- Enchanted book considers all 39 tag members (plain book bypasses primary
  item restriction). Current EnchantSet stores six ordinary enchantments plus
  separately scoped Astra fields. Typed Feather carrier is boots only and
  typed Luck/Lure carrier rod only; books cannot hold arbitrary combinations.
  Full candidate exclusivities, stored enchantment codec and actual application
  would need independent work. Do not narrow the 39 pool to existing six or
  convert unsupported results into a generic book. Existing ordinary legacy
  book crafting/anvil remains unchanged.
- Armored damaged junk was proven separately for ordinary leather boots; no
  enchanted armor appears in this fishing treasure table. Missing lily pad,
  tripwire hook, name tag require actual registered IDs/behavior; no aliases.

Isolated feature qa-rod-treasure, same signed Rod QA fixture and prior
Feather copy byte identity, no new IDs, versions, normal activation, package
or G31 source edits.
