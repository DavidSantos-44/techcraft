//! Entidade de parede gerada pelo navio. Não ocupa voxel, não colide com
//! movimento e mantém tombstone para não recriar loot após perda de apoio.

use crate::{
    block::{facing_offset, comparator_state, repeater_state},
    item::{ItemRegistry, ItemStack, ITEM_ELYTRA},
    chunk::WORLD_HEIGHT,
    endgame::ray_hit_aabb,
    math::{Aabb, IVec3, Vec3},
    world::World,
};

pub const MAX_LEGACY_FRAMES: usize = 256;
pub const MAX_FRAMES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameState {
    Elytra = 0,
    Empty = 1,
    Removed = 2,
    Displayed = 3,
}

impl FrameState {
    pub fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => Self::Elytra,
            1 => Self::Empty,
            2 => Self::Removed,
            3 => Self::Displayed,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemFrame {
    pub at: IVec3,
    /// N,S,E,W,UP,DOWN. Os quatro IDs antigos do navio permanecem iguais.
    pub facing: u8,
    pub state: FrameState,
    pub ship_marker: bool,
    pub glow:bool,
    pub rotation: u8,
    pub content: Option<ItemStack>,
}

impl ItemFrame {
    pub fn from_ship_marker(at: IVec3, turn: usize) -> Self {
        Self::legacy(at, [1,3,0,2][turn%4], FrameState::Elytra)
    }

    pub fn legacy(at: IVec3, facing: u8, state: FrameState) -> Self {
        Self { at, facing, state, ship_marker:true,glow:false, rotation:0, content:None }
    }

    pub fn placed(at: IVec3, normal: IVec3) -> Option<Self> {
        Self::placed_variant(at,normal,false)
    }
    pub fn placed_variant(at:IVec3,normal:IVec3,glow:bool)->Option<Self>{
        let facing = (0..6).find(|&facing| Self::offset(facing) == normal)?;
        let frame=Self {at,facing,state:FrameState::Empty,ship_marker:false,glow,rotation:0,content:None};
        frame.valid().then_some(frame)
    }

    pub fn legacy_compatible(self) -> bool {
        self.ship_marker && !self.glow && self.facing<4 && self.rotation==0 && self.content.is_none()
            && self.state != FrameState::Displayed
    }

    fn offset(facing:u8)->IVec3 {
        match facing { 4=>IVec3::new(0,1,0),5=>IVec3::new(0,-1,0),
            _=> {let (x,z)=facing_offset(facing); IVec3::new(x,0,z)} }
    }

    pub fn valid(self) -> bool {
        self.facing < 6
            && (!self.ship_marker || self.facing<4&&!self.glow)
            && self.rotation < 8
            && (match self.state {
                FrameState::Elytra => self.ship_marker && self.content.is_none(),
                FrameState::Displayed => self.content.is_some_and(|s| s.count==1 && s.shulker_box.is_none()),
                FrameState::Empty => self.content.is_none() && self.rotation==0,
                FrameState::Removed => self.ship_marker && self.content.is_none() && self.rotation==0,
            })
            && (0..WORLD_HEIGHT).contains(&self.at.y)
            && (-30_000_000..=30_000_000).contains(&self.at.x)
            && (-30_000_000..=30_000_000).contains(&self.at.z)
    }
    pub fn stack(self, registry:&ItemRegistry) -> Option<ItemStack> {
        match self.state {
            FrameState::Elytra=>Some(ItemStack::new(registry,ITEM_ELYTRA,1)),
            FrameState::Displayed=>self.content,
            _=>None,
        }
    }
    pub fn item_id(self)->crate::item::ItemId{
        if self.glow{crate::item::ITEM_GLOW_ITEM_FRAME}else{crate::item::ITEM_ITEM_FRAME}
    }
    pub fn occupied(self) -> bool { matches!(self.state,FrameState::Elytra|FrameState::Displayed) }
    pub fn analog_signal(self)->u8 { if self.occupied() {self.rotation+1} else {0} }
    pub fn clear_content(&mut self) { self.state=FrameState::Empty; self.content=None; self.rotation=0; }
    pub fn support(self) -> IVec3 { let n=Self::offset(self.facing);self.at+IVec3::new(-n.x,-n.y,-n.z) }
    pub fn is_supported(self, world: &World) -> bool {
        if !world.is_resident(self.at) || !world.is_resident(self.support()) {
            return false;
        }
        let id = world.get_block(self.support());
        let supported=world.registry.get(id).solid
            || self.facing<4 && (repeater_state(id).is_some() || comparator_state(id).is_some());
        supported && !world.collision_boxes(self.at).into_iter().any(|b|b.intersects(self.bounds()))
    }
    pub fn normal(self) -> Vec3 {
        let n=Self::offset(self.facing);
        Vec3::new(n.x as f32,n.y as f32,n.z as f32)
    }
    pub fn plane(self) -> (Vec3,Vec3) {
        let n=self.normal();
        let up=if n.y==0. {Vec3::new(0.,1.,0.)} else {Vec3::new(0.,0.,-n.y)};
        (up.cross(n),up)
    }
    pub fn center(self) -> Vec3 {
        Vec3::new(
            self.at.x as f32 + 0.5,
            self.at.y as f32 + 0.5,
            self.at.z as f32 + 0.5,
        ) - self.normal() * (0.5 - 1. / 32.)
    }
    pub fn bounds(self) -> Aabb {
        let center = self.center();
        let n = self.normal();
        let half = Vec3::new(
            if n.x == 0. { 0.375 } else { 1. / 32. },
            if n.y == 0. { 0.375 } else { 1. / 32. },
            if n.z == 0. { 0.375 } else { 1. / 32. },
        );
        Aabb {
            min: center - half,
            max: center + half,
        }
    }
    pub fn hit(self, eye: Vec3, dir: Vec3, dist: f32) -> Option<f32> {
        if self.state == FrameState::Removed || dir.dot(self.normal()) >= 0. {
            return None;
        }
        ray_hit_aabb(self.bounds(), eye, dir, dist)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{AIR, PURPUR_BLOCK},
        chunk::ChunkPos,
        dimension::Dimension,
        save::{game_from_bytes, save_version_of, world_to_bytes, SAVE_VERSION_ITEM_FRAME},
    };

    fn setup(facing: usize) -> (World, ItemFrame) {
        let mut w = World::new_dimension(19, Dimension::Final);
        let f = ItemFrame::from_ship_marker(IVec3::new(14, 160, 14), facing);
        w.set_block_quiet(f.support(), PURPUR_BLOCK);
        assert!(w.register_ship_frame(f));
        (w, f)
    }

    #[test]
    fn moldura_e_entidade_gira_frente_e_tem_apoio_em_quatro_direcoes() {
        for turn in 0..4 {
            let (w, f) = setup(turn);
            assert_eq!(w.get_block(f.at), AIR);
            assert!(w.collision_boxes(f.at).is_empty());
            assert_eq!(w.get_block(f.support()), PURPUR_BLOCK);
            let n = f.normal();
            let p = f.center();
            assert_eq!(f.hit(p + n * 2., n * -1., 3.), Some(2. - 1. / 32.));
            assert!(f.hit(p - n * 2., n, 3.).is_none());
        }
    }

    #[test]
    fn moldura_tira_elitro_uma_vez_e_vazia_reabre_inclusive_porta_v29() {
        let (mut w, f) = setup(0);
        let powered = crate::block::door_block_with_power(false, false, 0, true);
        w.set_block_quiet(IVec3::new(2, 162, 1), powered);
        let bytes = world_to_bytes(&w);
        assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_ITEM_FRAME));
        w = game_from_bytes(&bytes).unwrap().world;
        assert_eq!(w.item_frames(), &[f]);
        assert!(w.take_frame_elytra(f.at));
        assert!(!w.register_ship_frame(f));
        assert!(!w.take_frame_elytra(f.at));
        let bytes = world_to_bytes(&w);
        let mut reopened = game_from_bytes(&bytes).unwrap().world;
        assert_eq!(reopened.item_frames()[0].state, FrameState::Empty);
        assert!(!reopened.register_ship_frame(f));
        assert!(!reopened.take_frame_elytra(f.at));
        assert_eq!(reopened.get_block(IVec3::new(2, 162, 1)), powered);
        let at = bytes.windows(4).position(|tag| tag == b"FRM1").unwrap();
        // Bate versão com seção truncada/ausente e recalcula CRC para
        // exercitar o leitor, não só a proteção por checksum.
        let mut absent = bytes[..at].to_vec();
        let crc = crate::texpack::crc32(&absent);
        absent.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&absent).is_err());
    }

    #[test]
    fn moldura_requer_apoio_residente_e_nao_recria_ao_quebrar() {
        let (mut w, f) = setup(0);
        let c = ChunkPos::from_world(f.at.x, f.at.z);
        let unloaded = w.remove_chunk(c).unwrap();
        assert!(w.update_frames_at_edit(f.support()).is_empty());
        assert_eq!(w.item_frames()[0].state, FrameState::Elytra);
        w.insert_chunk(unloaded);
        w.set_block_quiet(f.support(), AIR);
        assert_eq!(w.update_frames_at_edit(f.support()), vec![f]);
        assert!(w.update_frames_at_edit(f.support()).is_empty());
        let mut reopened = game_from_bytes(&world_to_bytes(&w)).unwrap().world;
        reopened.set_block_quiet(f.support(), PURPUR_BLOCK);
        assert_eq!(reopened.item_frames()[0].state, FrameState::Removed);
        assert!(!reopened.register_ship_frame(f));
    }
}

#[cfg(test)]
mod dimension_roundtrip {
    use super::*;
    use crate::save::{game_from_bytes, game_to_bytes_dimensions, SaveExtras};

    #[test]
    fn registro_tambem_reabre_quando_o_end_esta_inativo() {
        let principal = World::new(139);
        let mut end = World::new_dimension(139, crate::dimension::Dimension::Final);
        let f = ItemFrame::from_ship_marker(IVec3::new(7, 163, -19), 3);
        end.set_block_quiet(f.support(), crate::block::PURPUR_BLOCK);
        assert!(end.register_ship_frame(f));
        assert!(end.take_frame_elytra(f.at));
        let extras = SaveExtras {
            furnaces: &Default::default(),
            chests: &Default::default(),
            button_timers: &Default::default(),
            enchanting: &Default::default(),
            anvils: &Default::default(),
            tech: None,
            village: None,
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };
        let save = game_to_bytes_dimensions(139, &principal, None, &extras, &[(&end, &extras)]);
        let loaded = game_from_bytes(&save).unwrap();
        assert!(loaded.world.item_frames().is_empty());
        let restored = &loaded.others[0].world;
        assert_eq!(restored.dimension, crate::dimension::Dimension::Final);
        assert_eq!(
            restored.item_frames(),
            &[ItemFrame {
                state: FrameState::Empty,
                ..f
            }]
        );
    }
}

#[cfg(test)]
mod general_tests {
    use super::*;
    use crate::{block::{STONE,AIR},chunk::ChunkPos,item::{ITEM_STICK,ITEM_ITEM_FRAME},save::{game_from_bytes,world_to_bytes,save_version_of,SAVE_VERSION_GENERAL_ITEM_FRAME}};

    #[test]
    fn frame_six_faces_rotation_save_streaming_and_loss(){
        let items=ItemRegistry::new();
        let faces=[IVec3::new(0,0,-1),IVec3::new(0,0,1),IVec3::new(1,0,0),
            IVec3::new(-1,0,0),IVec3::new(0,1,0),IVec3::new(0,-1,0)];
        let mut w=World::new(7);
        let backing=IVec3::new(8,160,8);
        w.set_block_quiet(backing,STONE);
        for normal in faces {
            let f=ItemFrame::placed(backing+normal,normal).unwrap();
            assert_eq!(f.support(),backing);
            assert!(w.place_item_frame(f));
            assert!(!w.place_item_frame(f));
            let mut stack=ItemStack::new(&items,ITEM_STICK,17);
            stack.name=crate::item::ItemName::new("teste");
            assert!(w.insert_frame_item(f,stack,&items));
            stack.count=1;
            for turn in 0..8 {
                let now=w.item_frames().iter().find(|r|r.at==f.at).copied().unwrap();
                assert_eq!(now.stack(&items),Some(stack));
                assert_eq!(now.analog_signal(),turn+1);
                assert!(w.rotate_frame_item(now));
            }
        }
        let bytes=world_to_bytes(&w);
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_GENERAL_ITEM_FRAME));
        let mut reopened=game_from_bytes(&bytes).unwrap().world;
        assert_eq!(w.item_frames(),reopened.item_frames());
        let chunk=ChunkPos::from_world(backing.x,backing.z);
        let unloaded=reopened.remove_chunk(chunk).unwrap();
        assert!(reopened.prune_item_frames(None).is_empty());
        assert_eq!(reopened.item_frames().len(),6);
        reopened.insert_chunk(unloaded);
        assert!(reopened.prune_item_frames(None).is_empty());
        reopened.set_block_quiet(backing,AIR);
        let lost=reopened.update_frames_at_edit(backing);
        assert_eq!(lost.len(),6);
        assert!(lost.iter().all(|f|f.stack(&items).unwrap().count==1));
        assert!(reopened.update_frames_at_edit(backing).is_empty());
        assert!(reopened.item_frames().is_empty());
        assert!(items.get(ITEM_ITEM_FRAME).is_some());
        println!("GENERAL_FRAME_STATE_OK faces=6 rotations=48 reopens=1 lost=6 duplicate=0");
    }

    #[test]
    fn ship_tombstone_allows_new_frame_without_duplicating_elytra(){
        let mut w=World::new_dimension(4,crate::dimension::Dimension::Final);
        let f=ItemFrame::from_ship_marker(IVec3::new(5,150,5),0);
        w.set_block_quiet(f.support(),STONE);
        assert!(w.register_ship_frame(f));
        let old=world_to_bytes(&w);
        assert_eq!(save_version_of(&old),Some(crate::save::SAVE_VERSION_ITEM_FRAME));
        w=game_from_bytes(&old).unwrap().world;
        assert_eq!(w.item_frames(),&[f]);
        assert!(w.take_frame_elytra(f.at));
        let empty=w.item_frames()[0];
        assert!(w.attack_item_frame(empty).is_some());
        assert_eq!(w.item_frames()[0].state,FrameState::Removed);
        let fresh=ItemFrame::placed(f.at,ItemFrame::offset(f.facing)).unwrap();
        assert!(w.place_item_frame(fresh));
        let loaded=game_from_bytes(&world_to_bytes(&w)).unwrap();
        let mut restored=loaded.world;
        assert_eq!(restored.item_frames(),w.item_frames());
        assert!(!restored.register_ship_frame(f));
        assert!(!restored.take_frame_elytra(f.at));
        assert_eq!(restored.item_frames().iter().filter(|f|f.state==FrameState::Empty).count(),1);
        println!("GENERAL_FRAME_TOMBSTONE_OK reopens=1 ship_claim=1 new_frame=1 elytra_duplicate=0");
    }
}

#[cfg(test)]
mod general_recipe_save_validation {
    use super::*;
    #[test]
    fn recipe_frame_and_footer_reject_bad_crc_valid(){
        use crate::{item::{ITEM_ITEM_FRAME,ITEM_STICK,ITEM_LEATHER},save::{world_to_bytes,game_from_bytes,SAVE_VERSION_GENERAL_ITEM_FRAME,save_version_of,game_to_bytes,PlayerSave},survival::SurvivalState};
        let recipes=crate::crafting::recipes();
        let recipe=recipes.iter().find(|r|r.output==ITEM_ITEM_FRAME).unwrap();
        assert_eq!((recipe.width,recipe.height,recipe.output_count),(3,3,1));
        assert_eq!(recipe.pattern,vec![Some(ITEM_STICK),Some(ITEM_STICK),Some(ITEM_STICK),
            Some(ITEM_STICK),Some(ITEM_LEATHER),Some(ITEM_STICK),Some(ITEM_STICK),Some(ITEM_STICK),Some(ITEM_STICK)]);
        let items=ItemRegistry::new();
        let mut w=World::new(5);let at=IVec3::new(8,160,8);
        w.set_block_quiet(at,crate::block::STONE);
        let f=ItemFrame::placed(at+IVec3::new(0,1,0),IVec3::new(0,1,0)).unwrap();
        assert!(w.place_item_frame(f));
        assert!(w.insert_frame_item(f,ItemStack::new(&items,ITEM_STICK,64),&items));
        let mut s=SurvivalState::new();s.exhaustion=1.25;
        let pos=Vec3::new(8.5,162.,8.5);
        let ply=PlayerSave::new(pos,0.,0.,pos,s);
        let encoded=game_to_bytes(&w,Some(&ply),&Default::default());
        assert_eq!(save_version_of(&encoded),Some(SAVE_VERSION_GENERAL_ITEM_FRAME));
        assert_eq!(game_from_bytes(&encoded).unwrap().player.unwrap().survival.exhaustion,1.25);
        let bytes=world_to_bytes(&w);
        let i=bytes.windows(4).position(|s|s==b"FRM2").unwrap();
        // Header magic+dimension count+dimension ID+payload length+record count.
        let rec=i+12;
        assert_eq!(&bytes[rec..rec+4],&f.at.x.to_le_bytes());
        for (at,value) in [(rec+12,6),(rec+15,8),(rec+18,2)]{
            let mut invalid=bytes.clone();
            invalid[at]=value;
            let end=invalid.len()-4;
            let checksum=crate::texpack::crc32(&invalid[..end]).to_le_bytes();
            invalid[end..].copy_from_slice(&checksum);
            assert!(game_from_bytes(&invalid).is_err());
        }
        println!("GENERAL_FRAME_RECIPE_SAVE_OK sticks=8 leather=1 corruption_cases=3 nested_exhaustion=1");
    }
}

#[cfg(test)]
mod frame_streaming_and_dimensions {
    use super::*;
    use crate::{block::{STONE,AIR},chunk::{Chunk,ChunkPos},dimension::Dimension,save::{game_from_bytes,game_to_bytes_dimensions,SaveExtras,SAVE_VERSION_GENERAL_ITEM_FRAME}};
    #[test]
    fn moldura_seam_ausente_espera_reinsercao_e_save_multidimensao(){
        let mut surface=World::new(18);
        let mut infernal=World::new_dimension(18,Dimension::Infernal);
        let support=IVec3::new(15,155,8);
        surface.set_block_quiet(support,STONE);
        let at=IVec3::new(16,155,8);
        let seam=ChunkPos::from_world(at.x,at.z);
        surface.insert_chunk(Chunk::new(seam));
        // Guarda a célula vazia de borda como editada para recuperar
        // o mesmo cenário no save sem depender da geração natural.
        surface.set_block_quiet(at+IVec3::new(3,0,0),STONE);
        let frame=ItemFrame::placed(at,IVec3::new(1,0,0)).unwrap();
        assert!(surface.place_item_frame(frame));
        let backing=IVec3::new(5,180,5);
        infernal.set_block_quiet(backing,crate::block::NETHERRACK);
        let other=ItemFrame::placed(backing+IVec3::new(0,-1,0),IVec3::new(0,-1,0)).unwrap();
        assert!(infernal.place_item_frame(other));
        let (f,c,t,e,a)=(Default::default(),Default::default(),Default::default(),Default::default(),Default::default());
        let ext=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let encoded=game_to_bytes_dimensions(18,&surface,None,&ext,&[(&infernal,&ext)]);
        let loaded=game_from_bytes(&encoded).unwrap();
        assert_eq!(loaded.versao,SAVE_VERSION_GENERAL_ITEM_FRAME);
        assert_eq!(loaded.world.item_frames(),&[frame]);
        assert_eq!(loaded.others[0].world.item_frames(),&[other]);
        let mut w=loaded.world;
        let support_chunk=ChunkPos::from_world(support.x,support.z);
        let mut unloaded=w.remove_chunk(support_chunk).unwrap();
        assert!(w.is_resident(at));
        assert!(!w.is_resident(support));
        assert!(w.prune_item_frames(None).is_empty());
        assert_eq!(w.item_frames(),&[frame]);
        unloaded.set(support.x.rem_euclid(16),support.y,support.z.rem_euclid(16),AIR);
        w.insert_chunk(unloaded);
        assert_eq!(w.prune_item_frames(None),vec![frame]);
        assert!(w.prune_item_frames(None).is_empty());
        println!("GENERAL_FRAME_SEAM_OK dimensions=2 cold_survives=1 loss_after_reload=1 duplicate=0");
    }
}

#[cfg(test)]
mod glow_frame_behavior_tests{
    use super::*;
    use crate::{block::STONE,item::{ITEM_GLOW_ITEM_FRAME,ITEM_GLOW_INK_SAC,ITEM_ITEM_FRAME,ITEM_STICK},save::{game_from_bytes,save_version_of,SAVE_VERSION_GLOW_FRAME}};
    #[test]
    fn receita_variante_rota_e_save_preservam_normal_e_luminosa(){
        let recipe=crate::crafting::recipes().into_iter().find(|r|r.output==ITEM_GLOW_ITEM_FRAME).unwrap();
        assert_eq!(recipe.ingredients,vec![ITEM_ITEM_FRAME,ITEM_GLOW_INK_SAC]);assert_eq!(recipe.output_count,1);
        let items=ItemRegistry::new();let mut w=World::new(45);
        let at=IVec3::new(8,160,8);let side=IVec3::new(0,0,1);
        w.set_block_quiet(at,STONE);w.set_block_quiet(at+IVec3::new(2,0,0),STONE);
        let normal=ItemFrame::placed(at+side,side).unwrap();
        let glow=ItemFrame::placed_variant(at+IVec3::new(2,0,0)+side,side,true).unwrap();
        assert!(w.place_item_frame(normal));assert!(w.place_item_frame(glow));
        assert_eq!(normal.item_id(),ITEM_ITEM_FRAME);assert_eq!(glow.item_id(),ITEM_GLOW_ITEM_FRAME);
        let stack=ItemStack::new(&items,ITEM_STICK,1);
        assert!(w.insert_frame_item(normal,stack,&items));
        assert!(w.insert_frame_item(glow,ItemStack::new(&items,ITEM_GLOW_INK_SAC,1),&items));
        for rot in 1..=8{
            let rows=w.item_frames().to_vec();
            for f in rows{assert!(w.rotate_frame_item(f));}
            assert!(w.item_frames().iter().all(|f|f.analog_signal()==rot%8+1));
        }
        let mut state=crate::survival::SurvivalState::new();state.exhaustion=1.;
        let pos=Vec3::new(2.5,160.,2.5);
        let player=crate::save::PlayerSave::new(pos,0.,0.,pos,state);
        let bytes=crate::save::game_to_bytes(&w,Some(&player),&Default::default());
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_GLOW_FRAME));
        let loaded=game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.player.unwrap().survival.exhaustion,1.);
        let mut restored=loaded.world;
        assert_eq!(restored.item_frames(),w.item_frames());
        // Envelope v54 não é um alias permissivo: identidade inválida
        // mesmo com CRC íntegro é recusada.
        let mut bad=bytes.clone();
        let mark=bad.windows(4).position(|p|p==b"GFR1").unwrap();
        bad[mark+6+13]=7;
        let end=bad.len()-4;
        let crc=crate::texpack::crc32(&bad[..end]).to_le_bytes();
        bad[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&bad).is_err());
        let lit=restored.item_frames()[1];
        assert!(restored.attack_item_frame(lit).is_some());assert!(restored.item_frames()[1].glow);
        assert!(restored.attack_item_frame(restored.item_frames()[1]).is_some());
        assert_eq!(restored.item_frames().len(),1);assert!(!restored.item_frames()[0].glow);
        println!("GLOW_FRAME_STATE_OK recipe=2 faces=2 rotations=16 reopens=1 corrupted=1 nested=3");
    }
}
