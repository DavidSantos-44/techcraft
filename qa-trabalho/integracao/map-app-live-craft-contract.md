# MLC: exclusive native workbench to live map

Separate opt-in profile: no ordinary activation, no generic save or launch authority, no other map mode, no external assets/audio/updater. Base is MGL R2; existing MGL/MGC/Map2 modules and reserved component tags remain unchanged.

- Seed 815431, sole authored room, nine immutable native residents; relocated workbench from (-58,150,11) to (-58,150,2). Actual eye/heading ray must reach workbench. Independent known-raster vector, not a universal palette claim.
- A: paper 8 slot 0, stone 1 slot 1, compass 1 slot 2, no map store row. B: blank slot 0, stone slot 1, no map ID. C: MapId0 slot 0, stone slot 1, one typed map. All actual GUI transitions conserve stock; UI transients are not serializable. Native 3x3 UI uses existing Inventory.click_slot and CraftingGrid, exact private recipe; native HUD output ROI is copied, never painted by proof. Clone preflight, actual native result and actual close return checked.
- B must cold-save before native held blank activation. Actual OS look gives true ray miss, native use creates one ID only. Actual world elapsed tick, W movement, panel surface readback, pause and selected inactive controls. Actual native SaveAndTitle at each stage; no jump/reverse, no replay. Separate capability stage, identity, digest, CreateNew temp, same-directory replacement, cold byte read. No reset of live saves.
- Current/old feature-off readers refuse full and MQO2-stripped A/B/C. Exact prior G81 native projection roundtrip; exact prior MGL/MGC own positive and reciprocal refusal; existing inherited MGL/MGC/MGE/MGT/MGA/MGR/Map2 gates retained.
- Physical input or ROI failure must fail closed; no camera forcing, fake event, injected state, altered expected pixels, temporary format expansion, or generic fallback.

This is isolated development/CI only. No user package, ordinary activation, main merge, universal parity or hardware performance claim.
