//! Lulas: arquivo compacto da arena descartável; sem geração comum.
//! Referência comportamental Mojang (2024):
//! https://www.minecraft.net/en-us/article/mob-menagerie-glow-squid
use crate::{math::Vec3,mobs::{Mob,MobKind},world::World};
use std::collections::HashSet;
pub const ARCHIVE_CAP:usize=64; // limite do piloto de QA, não mob cap Java
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct SquidRecord{
    pub id:u64,pub rng:u64,pub glow:bool,pub ink_pending:bool,
    // pos, vel, direção, yaw, saúde, idade, cadência, fase, ar,
    // fuga/escurecimento e pisca de dano. Todos validados.
    pub data:[f32;17],
}
pub fn validate(rows:&[SquidRecord])->bool{
    let mut ids=HashSet::new();
    rows.len()<=ARCHIVE_CAP&&rows.iter().all(|r|{
        let v=&r.data;
        r.id!=0&&r.rng!=0&&ids.insert(r.id)&&v.iter().all(|x|x.is_finite())
            &&v[0].abs()<=30_000_000.&&(0.0..256.).contains(&v[1])&&v[2].abs()<=30_000_000.
            &&v[3..6].iter().all(|x|x.abs()<=100.)
            &&v[6..9].iter().all(|x|x.abs()<=1.001)
            &&v[9].abs()<=7.&&(0.0..=10.).contains(&v[10])&&v[10]>0.
            &&(0.0..=1e9).contains(&v[11])&&(-0.1..=3.).contains(&v[12])
            &&(0.0..=7.).contains(&v[13])&&(-1.1..=15.).contains(&v[14])
            &&(0.0..=5.).contains(&v[15])&&(0.0..=1.).contains(&v[16])
    })
}
pub fn snapshot(mobs:&[Mob])->Vec<SquidRecord>{
    let mut rows:Vec<_>=mobs.iter().filter_map(Mob::squid_record).collect();
    rows.sort_unstable_by_key(|x|x.id);rows
}
pub fn restore(mobs:&mut Vec<Mob>,rows:&[SquidRecord])->bool{
    if !validate(rows)||rows.iter().any(|r|mobs.iter().any(|m|!m.kind.is_squid()&&m.id==r.id)){return false;}
    mobs.retain(|m|!m.kind.is_squid());
    mobs.extend(rows.iter().copied().map(Mob::from_squid_record));true
}
/// Critério de colocação em água da bancada, não a regra de spawn
/// natural da Java, cujos limites ainda estão pendentes de confronto.
pub fn qa_candidate(world:&World,kind:MobKind,p:Vec3)->bool{
    if !kind.is_squid()||world.dimension!=crate::dimension::Dimension::Overworld||!crate::vehicle::finite(p){return false;}
    let corners=[-0.39,0.39];
    let submerged=corners.into_iter().all(|x|corners.into_iter().all(|z|[0.,0.79].into_iter().all(|y|{
        let p=p+Vec3::new(x,y,z);
        let b=p.block_pos();
        world.is_resident(b)&&crate::block::is_water(world.get_block(b))
            &&crate::block::fluid_height(world.get_block(b)).is_some_and(|h|(p.y-b.y as f32)<h||crate::block::is_water(world.get_block(b+crate::math::IVec3::new(0,1,0))))
    })));
    submerged&&(kind!=MobKind::GlowSquid||world.get_light(p.block_pos())==(0,0))
}

/// Dois tanques descartáveis. A lula luminosa nasce no tanque
/// fechado e validado escuro; o jogador pode abrir a parede ao testar.
pub fn qa_arena()->(World,Vec<Mob>,Vec3){
    use crate::{block::{AIR,STONE,WATER},chunk::ChunkPos,generation::generate_chunk,math::IVec3};
    let seed=53120;
    let cp=ChunkPos::new(0,0);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,cp));
    for x in 1..=14{for z in 1..=14{for y in 139..=146{
        let basin=(2..=7).contains(&x)||(9..=14).contains(&x);
        let shell=x==2||x==7||x==9||x==14||z==2||z==13;
        let water=basin&&(2..=13).contains(&z)&&!shell&&(141..=143).contains(&y);
        let cave=(9..=14).contains(&x)&&(2..=13).contains(&z)&&y==144;
        let stone=y<=140||basin&&shell&&(2..=13).contains(&z)&&(141..=144).contains(&y)||cave;
        world.set_block_quiet(IVec3::new(x,y,z),if water{WATER}else if stone{STONE}else{AIR});
    }}}
    // O tanque comum precisa de céu real, não do relevo aleatório
    // acima desta bancada. A cobertura do tanque escuro fica intacta.
    for x in 2..=7{for z in 2..=13{for y in 147..crate::chunk::WORLD_HEIGHT{
        world.set_block_quiet(IVec3::new(x,y,z),AIR);
    }}}
    world.set_block_quiet(IVec3::new(7,142,6),crate::block::GLOWSTONE);
    world.relight_chunk(cp);
    let normal=Vec3::new(4.5,141.4,6.5);
    let glow=Vec3::new(11.5,141.4,8.5);
    assert!(qa_candidate(&world,MobKind::Squid,normal));
    assert!(qa_candidate(&world,MobKind::GlowSquid,glow));
    (world,vec![Mob::new(MobKind::Squid,normal,53121),
               Mob::new(MobKind::GlowSquid,glow,53123)],Vec3::new(8.5,141.,7.5))
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{AIR,WATER},item::{ItemRegistry,ITEM_INK_SAC,ITEM_GLOW_INK_SAC},math::IVec3,mobs::update_mobs};
    #[test]
    fn wet_dry_ink_and_save_roundtrip(){
        let (mut world,mut mobs,start)=qa_arena();
        assert!(!qa_candidate(&world,MobKind::GlowSquid,mobs[0].pos));
        let positions:Vec<_>=mobs.iter().map(|m|m.pos).collect();
        let before_light:Vec<_>=positions.iter().map(|p|world.get_light(p.block_pos())).collect();
        assert!(!mobs[1].hurt(1.,Vec3::new(1.,0.,0.)));
        let first=update_mobs(&mut mobs,&world,start,true,0.5,0.05);
        assert_eq!(first.squid_ink.len(),1);assert!(first.squid_ink[0].1);
        for _ in 0..40{assert!(update_mobs(&mut mobs,&world,start,true,0.5,0.05).deaths.is_empty());}
        assert_eq!(mobs.len(),2);assert_ne!(mobs[0].pos,positions[0]);
        assert_eq!(positions.iter().map(|p|world.get_light(p.block_pos())).collect::<Vec<_>>(),before_light);
        let rows=snapshot(&mobs);assert!(world.set_squid_records(&rows));
        let bytes=crate::save::world_to_bytes(&world);
        assert_eq!(crate::save::save_version_of(&bytes),Some(crate::save::SAVE_VERSION_SQUID));
        let mut w=crate::save::game_from_bytes(&bytes).unwrap().world;
        let mut restored=Vec::new();assert!(restore(&mut restored,&w.take_squid_records()));
        assert_eq!(snapshot(&restored),rows);
        let ids=ItemRegistry::new();
        for mut m in restored{
            let (stacks,_)=m.death_loot_with(None,&ids,true);
            assert_eq!(stacks.len(),1);
            assert_eq!(stacks[0].item,if m.kind==MobKind::Squid{ITEM_INK_SAC}else{ITEM_GLOW_INK_SAC});
            assert!((1..=3).contains(&stacks[0].count));
        }
        // Remove apenas água em torno da lula da bancada; nunca toca
        // geração ou fluido fora do fixture. O ar se esgota no seco.
        let mut dry=Mob::new(MobKind::Squid,Vec3::new(4.5,141.4,6.5),53127);
        for x in 3..=6{for z in 3..=12{for y in 141..=143{
            let p=IVec3::new(x,y,z);if world.get_block(p)==WATER{world.set_block_quiet(p,AIR);}
        }}}
        dry.squid_air=0.;
        let mut stranded=vec![dry];
        for _ in 0..22{update_mobs(&mut stranded,&world,start,true,0.5,0.05);}
        assert_eq!(stranded[0].health,8.);
        println!("SQUID_BEHAVIOR_OK kinds=2 ink=1 motion=1 light_unchanged=1 dry_damage=2 reopened=1");
    }
}

#[cfg(test)]
mod save_compat_tests{
    use super::*;
    use crate::{item::{ItemRegistry,ItemStack,ITEM_GLOW_INK_SAC},save::{game_to_bytes,game_from_bytes,save_version_of,PlayerSave},
        item_frame::ItemFrame,math::IVec3,survival::SurvivalState,block::STONE};
    #[test]
    fn v53_apenas_quando_necessario_e_aninhado_com_moldura_exaustao(){
        let mut w=World::new(8);
        let pos=Vec3::new(3.5,160.,3.5);
        let mut st=SurvivalState::new();st.exhaustion=1.;
        let player=PlayerSave::new(pos,0.,0.,pos,st);
        let old=game_to_bytes(&w,Some(&player),&Default::default());
        assert_eq!(save_version_of(&old),Some(crate::save::SAVE_VERSION_FOOD_EXHAUSTION));
        let old_loaded=game_from_bytes(&old).unwrap();
        assert!(old_loaded.world.squid_records().is_empty());
        w.set_block_quiet(IVec3::new(8,160,8),STONE);
        let backing=IVec3::new(8,160,8);let frame=ItemFrame::placed(backing+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap();
        assert!(w.place_item_frame(frame));
        let items=ItemRegistry::new();let ink=ItemStack::new(&items,ITEM_GLOW_INK_SAC,1);
        assert!(w.insert_frame_item(frame,ink,&items));
        let bytes=game_to_bytes(&w,Some(&player),&Default::default());
        assert_eq!(save_version_of(&bytes),Some(crate::save::SAVE_VERSION_SQUID));
        let loaded=game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.player.unwrap().survival.exhaustion,1.);
        assert_eq!(loaded.world.item_frames()[0].content,Some(ink));
        assert!(loaded.world.squid_records().is_empty());
        // Mutilação do envelope com CRC coerente: não aceita
        // um item novo escondido num save anunciado como legado.
        let mut bad=bytes.clone();let end=bad.len()-4;
        bad[end-12..end-8].copy_from_slice(&1u32.to_le_bytes());
        let crc=crate::texpack::crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&bad).is_err());
        println!("SQUID_SAVE_OK old=49 nested=53 frame_ink=1 corruption=1");
    }
}
