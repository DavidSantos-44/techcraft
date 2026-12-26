//! Additional audited simple voxel block resistance, not mining hardness.
//! Factual values read from the exact Java 1.21.1 server registry; map
//! only explicitly identified TechCraft IDs. Some known blockers still
//! refuse mutation, pending support/neighbor/block-specific callbacks.
use crate::{block::{self as b,BlockId},betula,cavernas,bastiao,estruturas_menores,estruturas_restantes,arqueologia,panda};
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Material{pub resistance:f32,pub simple_commit:bool}
pub(crate) fn known(id:BlockId)->Option<Material>{
    let (resistance,simple_commit)=match id{
        // Source standing torch uses instabreak strength 0. Never
        // allow the old simple commit: the support closure owns it.
        #[cfg(feature="qa-creeper-torch-support")]
        b::TORCH=>(0.,false),
        #[cfg(feature="qa-creeper-falling-support")]
        b::SAND=>(0.5,false),
        #[cfg(feature="qa-creeper-falling-support")]
        b::GRAVEL=>(0.6,false),
        #[cfg(feature="qa-creeper-ladder-support")]
        b::LADDER_NORTH|b::LADDER_SOUTH|b::LADDER_EAST|b::LADDER_WEST=>(0.4,false),
        b::SAPLING|b::TALL_GRASS|b::FLOWER|b::DANDELION|b::DEAD_BUSH|b::SUGAR_CANE
        |betula::SAPLING|cavernas::AZALEA|cavernas::FLOWERING_AZALEA
        |cavernas::HANGING_ROOTS|cavernas::SPORE_BLOSSOM=>(0.,false),
        b::SNOW_LAYER|cavernas::MOSS_CARPET=>(0.1,false),
        cavernas::MOSS_BLOCK=>(0.1,true),
        b::LEAVES|b::SPRUCE_LEAVES|b::JUNGLE_LEAVES|b::ACACIA_LEAVES|b::DARK_OAK_LEAVES
        |betula::LEAVES|cavernas::AZALEA_LEAVES|cavernas::FLOWERING_AZALEA_LEAVES=>(0.2,false),
        b::SNOW_BLOCK=>(0.2,true),
        b::GLOWSTONE|cavernas::TINTED_GLASS=>(0.3,true),
        b::CACTUS=>(0.4,false),
        b::NETHERRACK=>(0.4,true),
        b::ICE=>(0.5,false),
        b::SOUL_SAND|b::MAGMA|estruturas_restantes::PACKED_ICE
        |arqueologia::COARSE_DIRT|arqueologia::MUD|cavernas::ROOTED_DIRT|panda::PODZOL=>(0.5,true),
        b::FARMLAND=>(0.6,false),
        b::CLAY=>(0.6,true),
        cavernas::CALCITE=>(0.75,true),
        b::SANDSTONE|b::QUARTZ_BLOCK|estruturas_restantes::CHISELED_SANDSTONE
        |estruturas_restantes::CUT_SANDSTONE=>(0.8,true),
        cavernas::DRIPSTONE_BLOCK=>(1.,true),
        cavernas::AMETHYST_BLOCK=>(1.5,true),
        cavernas::BUDDING_AMETHYST=>(1.5,false),
        b::LOG|b::OAK_LOG_X|b::OAK_LOG_Z|b::STRIPPED_OAK_X|b::STRIPPED_OAK_Y|b::STRIPPED_OAK_Z
        |b::SPRUCE_LOG|b::JUNGLE_LOG|b::ACACIA_LOG|b::DARK_OAK_LOG|betula::LOG=>(2.,false),
        estruturas_restantes::BONE_BLOCK=>(2.,true),
        b::COAL_ORE|b::COPPER_ORE|b::IRON_ORE|b::GOLD_ORE|b::LAPIS_ORE|b::REDSTONE_ORE|b::DIAMOND_ORE
        |b::EMERALD_ORE|b::DEEPSLATE_COAL_ORE|b::DEEPSLATE_COPPER_ORE|b::DEEPSLATE_IRON_ORE
        |b::DEEPSLATE_GOLD_ORE|b::DEEPSLATE_LAPIS_ORE|b::DEEPSLATE_REDSTONE_ORE|b::DEEPSLATE_DIAMOND_ORE
        |b::DEEPSLATE_EMERALD_ORE|b::QUARTZ_ORE|b::SPRUCE_PLANKS|betula::PLANKS|arqueologia::MUD_BRICKS=>(3.,true),
        cavernas::SMOOTH_BASALT|bastiao::BASALT|arqueologia::TERRACOTTA
        |estruturas_restantes::ORANGE_TERRACOTTA|estruturas_restantes::BLUE_TERRACOTTA=>(4.2,true),
        b::SMOOTH_STONE|b::STONE_BRICKS|b::MOSSY_COBBLESTONE|b::INFERNAL_BRICKS
        |bastiao::BLACKSTONE|bastiao::POLISHED_BLACKSTONE|bastiao::POLISHED_BLACKSTONE_BRICKS
        |bastiao::CRACKED_POLISHED_BLACKSTONE_BRICKS|bastiao::CHISELED_POLISHED_BLACKSTONE|bastiao::GILDED_BLACKSTONE
        |estruturas_menores::MOSSY_STONE_BRICKS|estruturas_restantes::CRACKED_STONE_BRICKS
        |estruturas_restantes::SMOOTH_SANDSTONE=>(6.,true),
        b::VOID_STONE=>(9.,true),
        _=>return None,
    };
    Some(Material{resistance,simple_commit})
}
#[test]
fn creeper_materials_actual_source_bits_and_strict_commit(){
    use crate::{chunk::ChunkPos,math::IVec3,world::World,creeper_game_effect::Power,
        creeper_game_block_effect::{self as plan,Cell},creeper_game_block_commit::{self as commit,TerrainRule}};
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 0..16{for z in 0..16{for y in 239..257{w.set_block_quiet(IVec3::new(x,y,z),b::AIR);}}}
    let p=IVec3::new(8,248,8);
    for (id,bits,simple) in [
        (b::COAL_ORE,0x40400000,true),(b::DEEPSLATE_DIAMOND_ORE,0x40400000,true),
        (b::SPRUCE_LEAVES,0x3e4ccccd,false),(b::LOG,0x40000000,false),
        (b::SANDSTONE,0x3f4ccccd,true),(estruturas_restantes::SMOOTH_SANDSTONE,0x40c00000,true),
        (cavernas::CALCITE,0x3f400000,true),(cavernas::SMOOTH_BASALT,0x40866666,true),
        (b::VOID_STONE,0x41100000,true),(b::TALL_GRASS,0,false)
    ]{
        let m=known(id).unwrap();assert_eq!(m.resistance.to_bits(),bits);assert_eq!(m.simple_commit,simple);
        w.set_block_quiet(p,id);assert_eq!(plan::actual_cell(&w,p),Cell::Known{block:id,resistance:Some(m.resistance)});
    }
    #[cfg(not(feature="qa-creeper-torch-support"))]
    assert_eq!(known(b::TORCH),None);
    #[cfg(feature="qa-creeper-torch-support")]
    assert_eq!(known(b::TORCH),Some(Material{resistance:0.,simple_commit:false}));
    let ore=IVec3::new(8,247,8);let leaf=IVec3::new(9,248,8);let obs=IVec3::new(7,248,8);
    w.set_block_quiet(p,b::AIR);w.set_block_quiet(ore,b::COAL_ORE);w.set_block_quiet(leaf,b::LEAVES);w.set_block_quiet(obs,b::OBSIDIAN);
    let blocked=plan::select(Power::Ordinary,[8.25,248.75,8.125],|v|plan::actual_cell(&w,v),||Some(0.5)).unwrap();
    assert!(blocked.nonempty().any(|&(v,id)|v==leaf&&id==b::LEAVES));
    let _=w.drenar_mudancas();assert!(commit::commit_known(&mut w,&blocked,TerrainRule::Change).is_none());
    assert_eq!(w.get_block(ore),b::COAL_ORE);assert!(w.drenar_mudancas().0.is_empty());
    w.set_block_quiet(leaf,b::SANDSTONE);let _=w.drenar_mudancas();
    let safe=plan::select(Power::Ordinary,[8.25,248.75,8.125],|v|plan::actual_cell(&w,v),||Some(0.5)).unwrap();
    let done=commit::commit_known(&mut w,&safe,TerrainRule::Change).unwrap();
    assert!(done.destroyed.contains(&(ore,b::COAL_ORE)));assert!(done.destroyed.contains(&(leaf,b::SANDSTONE)));
    assert_eq!(w.get_block(ore),b::AIR);assert_eq!(w.get_block(leaf),b::AIR);assert_eq!(w.get_block(obs),b::OBSIDIAN);
    println!("CREEPER_MATERIALS_OK source_bits10=1 ore_edit=1 sandstone_edit=1 leaf_callback_refused=1 obsidian_kept=1 unknown_kept=1");
}
