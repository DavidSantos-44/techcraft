# Live typed item metadata, QA only

This branch adds a four-byte private value field under the independent
`qa-item-components-live` feature. Disabled means literally no field and
unchanged constructors, equality, code paths and save format. Enabled
constructors/readers produce only empty values in non-test builds.
The test-only constructor verifies disjoint exact domains (Feather I–IV,
Luck/Lure 0–III with at least one present, Omen amplifier 0–4); it cannot
compose with optional payloads or trim. No new item/block/version, no
packed enchant bits, no normal registration, no gameplay activation.

The actual App test moves typed values through cursor splitting/merging
and swapping, chest/ground Q and pickup, and dropper UI. It is not a
full persistence solution. The narrow supported domain is a single
isolated unit-test process. The first successful value mint permanently
blocks App saves before UI closure, legacy vector serializers before
building bytes, result-returning game serialization before building bytes,
and checked file writes; no reset or runtime env activation. This is
conservative even if the test later drops all typed values. A final
legacy slot invariant refuses illegal encoding. Existing optional
SHK/compact farm/drop validations reject typed values; private field
cannot be minted in normal executable. No old metadata projection or
new save envelope is implicitly selected. The isolated test verifies
the old file remains exactly unchanged, cursor retained, and no
legacy byte vector returned after mint. Digital ItemId/count storage
rejects typed metadata, and an existing typed transfer buffer is retained;
plain inventory removal and merchant input matching exclude it before debit.

A real authenticated transactional projection and migration for all
live paths, including consuming items/crafting/automation, compact
and nested records, remains necessary before gameplay or disk
persistence. Do not promote this test-only field as finished vanilla
Feather, rod enchantment or Ominous Bottle behavior. No FPS claims.
