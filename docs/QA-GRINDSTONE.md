# Rebolo (Grindstone) ordinary subset, Java 1.21.1

Primary evidence: official version metadata
https://piston-meta.mojang.com/v1/packages/467f556e32880aa59b8eb2d209e83d96202cf94a/1.21.1.json.
Server SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c, mappings
03f8985492bda0afc0898465341eb0acef35f570. Audited mapped menu and item
metadata/bytecode in RAM, retained no original archive, client assets or classes.

GrindstoneMenu input coordinates (49,19), (49,40), output (129,34);
player inventory (8,84) rows, hotbar y142 on 176x166 panel. Input slot
checks damageable or any enchant, result requires count<=1. Single
input must have at least one enchant; two inputs must have same Item.
For durable items, copy first identity/name and set remaining durability
to min(max,left+right+floor(max*5/100)). Max damage is max of both
originals; existing standard TechCraft registry has fixed max per Item.
Non-durable merger requires same item/components and max stack>=2;
enchanted books are max1, so two books do not combine. Single no-curse
enchanted book converts to ordinary book with copied other components.

Official standard tool tiers 59/131/250/1561/2031 and armor multipliers
(head11/chest16/legs15/feet13, material5/15/15/7/33/37), fishing rod64,
bow384, shield336 verified. 52 existing IDs admitted; special tools/aliases
unverified, not assumed. No new ItemId/BlockId: existing ITEM_GRINDSTONE425,
GRINDSTONE181 ordinary world block unchanged.

Noncurse XP cost uses both original item enchantments (duplicates count
twice), not merged final enchant levels. Original six represented min
costs base/step: efficiency1/10, unbreaking5/8, fortune15/9, silk15/0,
sharpness1/11, protection1/11. If sum>0, XP minimum=ceil(sum/2), draw
uniform [0,min-1] then add minimum. Zero sum emits zero XP/no draw.
The output consumes inputs once, no player level charge or grindstone
wear. Original XP is emitted as orbs at the block. Independent unbiased
local QA RNG, not vanilla random sequence. Save keeps existing native
orb archive, no new schema. Official ExperienceOrb denominations
2477/1237/617/307/149/73/37/17/7/3/1 are used only within this station;
previously approved global splitter remains byte unchanged. Native orb
capacity is checked for the worst legal amount before drawing/debit.
Java nearby orb merge counting is not represented; values are separate
native orbs with exact summed XP.

Original curse tag includes binding and vanishing; original removes
only noncurses and resets work penalty according to count of remaining
curse components. Neither curse nor prior-work cost has a normal
TechCraft representation. Current packed EnchantSet is six ordinary
slots plus separately scoped Astra/trim bits, no free curse slot or
preserved unknown external NBT. This candidate never fabricates a
curse, does not claim cursed input parity, and refuses any represented
private typed Feather/Rod, trim, hive, shulker, fish metadata and Astra
extras rather than discard them. Only six known noncurse levels on
ordinary standard gear or enchanted book are supported. Unknown external
raw data is outside scope (no change to native reader). No command-only
non-durable enchanted stack merge or special tool behavior claimed.

Core tests: 52 verified family IDs, 468 repair combinations, 21 levels,
216 possible XP rolls, named first item and book conversion, full inventory
and occupied cursor refusal before draws, no duplicate, plain repair XP0.
Actual test-only App opens existing block via right click, exact layout,
selects/takes from two inputs, successful shift output, full shift
refusal, cursor refusal, Q output refusal (unimplemented), returns
unclaimed transient inputs on close/save. Native save/title/reopen
preserves ordinary output, XP orbs and exact pending drop once. No
persistent grindstone inventory or new save version.

UI uses original grindstone panel only when available in the authorized
local installation, no embedded art. Procedural fallback is test support,
not original visual certification. No normal activation: App interaction
exists only in disposable test build and explicit test trial field.
Original facing/placement, model, audio, curses, unsupported carriers and
full menu action parity remain outside this proof. No package or G31
source branch modification.
