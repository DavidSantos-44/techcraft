# Shared MONSTER preflight, candidate only

Earlier source audit `4b2364c45b2ada89e01659c516904c08db8397a2` and `b5a435feaca9a8b3a20cce0e62adf8d0c94023fd` established the ordinary Overworld static light predicate and Creeper-specific ON_GROUND registration. No new source archive, mapping archive, texture or audio is downloaded or retained.

The public Fabric Yarn 1.21.1+build.3 class API documents the common inheritance of HostileEntity's pathfinding-light and static darkness methods:
- [SpiderEntity](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/entity/mob/SpiderEntity.html)
- [ZombieEntity](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/entity/mob/ZombieEntity.html)
- [SkeletonEntity](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/entity/mob/SkeletonEntity.html)
- [EndermanEntity](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/entity/mob/EndermanEntity.html)

Spider and Zombie override initialization. Skeleton inherits AbstractSkeletonEntity's initialization, whereas Enderman inherits MobEntity's. The API signatures do not supply the static SpawnRestriction registration table, exact constructors, species-specific group data, probabilities, gear, or finalization call order. Thus no new species is admitted by the native scheduler here.

A geometry-only candidate evaluates each actual TechCraft Mob bounding box across *all* occupied resident cells. This catches a Spider crossing a neighbouring column, an Enderman's third cell and an unknown/unloaded boundary. It neither changes entity dimensions nor claims that collision-free geometry grants source spawn permission. A separate factual witness exercises the previously audited inherited pathfinding-light equation at every supported light combination, independently of thunder's static darkness gate. Creeper-only source proof can exercise the shared functions under an explicit test feature; no ordinary package enables it.
