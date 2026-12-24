# Java 1.21.1 Lure/Luck typed rod, restricted authenticated QA

Official version metadata:
https://piston-meta.mojang.com/v1/packages/467f556e32880aa59b8eb2d209e83d96202cf94a/1.21.1.json
Server SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c; mapping
03f8985492bda0afc0898465341eb0acef35f570. Examined JSON and class
metadata/bytecode in RAM, retained no original archive or source.

`FishingRodItem.use`: cast captures fishing luck bonus (int) and fishing
time reduction (float seconds) ×20 converted to int ticks.
`FishingHook.catchingFish`: draw inclusive 100..600 ticks then subtract
100 × Lure level; nonpositive repeats draw next tick (not clamped).
Positive wait decrements by weather-dependent factor; approach draws
20..80, bite 20..40, nibble decreases one each tick. This first QA
only admits dry, unobstructed sky (factor1), stationary represented
water; not weather/roof/open-water special blocks or Java RNG sequence.
Actual existing cast movement and real App tick/reel; exact supported
timer stage boundaries. Deterministic unbiased local draws, no claim
of reproducing the original game's full random call sequence.

Fishing root pool rolls1/bonus0, junk10 quality−2, treasure5 quality+2
only if in open water, fish85 quality−1. Effective weight is
max(0,floor(weight+quality*luck)); player luck baseline zero in this
narrow TechCraft reference. No redistribution of ineligible treasure
weight. Fish weights 60 cod,25 salmon,2 tropical,13 puffer. Jungle
conditional bamboo included only in the represented Jungle case.
All root and subtable row selections are weighted including unresolved
rows; no renormalization to only supported results. Resolved junk
61/100 weight (71/110 Jungle), treasure2/6 (saddle, nautilus), fish
4/4. Unsupported random damaged equipment, enchanted loot, missing
items (lily pad, tripwire hook, name tag) explicitly return unresolved
without reward/debit; not completed full loot. Existing water potion ID
and ink sac count10 verified; no invented loot assets or enchant results.
Successful catch XP draw 1..6 and wear1 via existing actual inventory
transaction (Unbreaking uses existing saved TechCraft use-counter);
not an XP orb simulation, not Java RNG sequence. Flight, entity hook,
weather and all unsupported variants remain limited to the existing
scope; no gameplay changes outside authenticated test feature.

No production registration / new IDs / DVXL version. Existing ICM1
private codec used only after reel/cancel (hook itself transient and
not being persisted). Exact selected rod value/slot required through
cast; swapping/reflected identity not claimed as full Java behavior.
A separate child authenticates actual T root. Normal fishing regression
remains byte and runtime unchanged, no Omen/Feather coupling.

## Runtime signed room (separate QA candidate)

- `qa-rod-runtime-room` reuses the four-byte typed value, authenticated ICM1 transaction and existing Feather prerequisite. No new global Item/Block IDs, DVXL version, normal registration or packaged preview. Explicit local trial manifest `qa_rod_room:true`, independent root marker, room marker and seed291212; same T executor only. Ordinary/N/S/M/C remain without the capability.
- Fresh disposable preparer `qa_rod_runtime_stage` writes exactly five scene files and an external JSON copy manifest listing path, byte count and SHA-256 for each. Six named rods (Lure I–III and Luck I–III), ordinary named control, named mixed typed+Unbreaking II spare, raised stone bank, two-layer source-water pond. Reader validates native inner SHA/CRC and canonical typed row/core including name/wear/ordinary enchant. Feather rows refuse Rod and Rod rows refuse Feather; no cross-schema reinterpretation or nested carrier.
- Right-click with selected rod; wait for bobber bite and reel. Test with dry clear sky, source-water pond, and unobstructed sky; if raining or roofed, the scoped rod cancels. Slot 7 is the ordinary control. Save/reopen keeps named rod type, durability, XP, inventory. Active hook is transient and cancelled at title/save, without reward/debit. Do not leave the room or use non-certified stations/portals.
- Deliberately not full vanilla parity: no Java RNG sequence claim, weather chance/action, movement/open-water dynamic geometry only previously proven subset, no natural enchanted rods/trading. Fish all 4; resolved junk weight61/100 (71/110 jungle), treasure2/6. Explicit unresolved lily pad, random-wear boots/rod, tripwire hook, name tag, random-enchanted bow/rod/book. Unsupported draws are not remapped, re-rolled or paid as another item; no artificial reward, wear or XP.
- No claim of original dynamic mob physics, native loot unsupported metadata or Acer FPS; ordinary rod path remains unmodified. This candidate is not a separate user preview; integrate only after the next consolidated QA approval.
