//! Dry oak hanging sign state codec. The reserved waterlogged range is not
//! recognized, because the current game does not implement that fluid state.
//! Java 1.20 release and Yarn 1.21.1 document ceiling rotation/attached,
//! horizontal facing, and 60px / 9px text. No Java source/assets are copied.
pub const FIRST:u16=684;
pub const LAST:u16=719;
pub const WATERLOGGED_RESERVED_FIRST:u16=720;
pub const WATERLOGGED_RESERVED_LAST:u16=755;
pub const ITEM:u16=769;
pub const SAVE_VERSION:u32=72;
pub const TEXT_WIDTH:u32=60;
pub const LINE_HEIGHT:u32=9;
pub const RECIPE_OUTPUT:u8=6;
pub const RECIPE_CHAINS:u8=2;
pub const RECIPE_STRIPPED_LOGS:u8=6;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum HangingPose{Ceiling{rotation:u8,attached:bool},Wall{facing:u8}}
impl HangingPose{
    pub fn from_raw(id:u16)->Option<Self>{
        let n=id.checked_sub(FIRST)?;
        match n{
            0..=31=>Some(Self::Ceiling{rotation:(n%16)as u8,attached:n>=16}),
            32..=35=>Some(Self::Wall{facing:(n-32)as u8}),
            _=>None
        }
    }
    pub fn raw(self)->Option<u16>{
        Some(match self{
            Self::Ceiling{rotation,attached} if rotation<16=>FIRST+rotation as u16+if attached{16}else{0},
            Self::Wall{facing} if facing<4=>FIRST+32+facing as u16,
            _=>return None,
        })
    }
    pub fn yaw(self)->Option<f32>{
        let angle=match self{
            Self::Ceiling{rotation,..} if rotation<16=>rotation as f32*std::f32::consts::TAU/16.,
            Self::Wall{facing} if facing<4=>[0.,std::f32::consts::PI,-std::f32::consts::FRAC_PI_2,std::f32::consts::FRAC_PI_2][facing as usize],
            _=>return None
        };Some(angle)
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn dry_codec_is_bijective_and_rejects_unknown(){
    for id in FIRST..=LAST{let pose=HangingPose::from_raw(id).unwrap();assert_eq!(pose.raw(),Some(id));assert!(pose.yaw().unwrap().is_finite());}
    for id in [0,FIRST-1,WATERLOGGED_RESERVED_LAST+1,u16::MAX]{assert!(HangingPose::from_raw(id).is_none());}
    assert!((WATERLOGGED_RESERVED_FIRST..=WATERLOGGED_RESERVED_LAST).all(|id|HangingPose::from_raw(id).is_none()));
    assert!(HangingPose::Ceiling{rotation:16,attached:false}.raw().is_none());assert!(HangingPose::Wall{facing:4}.raw().is_none());
    assert_eq!((RECIPE_CHAINS,RECIPE_STRIPPED_LOGS,RECIPE_OUTPUT),(2,6,6));assert_eq!((TEXT_WIDTH,LINE_HEIGHT),(60,9));
    println!("HANGING_CODEC_OK dry=36 forbidden_waterlogged=36 invalid_rejected=2");
 }
}

use crate::{block::{BlockId,OAK_FENCE},math::{IVec3,Vec3},world::World,dimension::Dimension};
pub const QA_SEED:u64=72101;
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(1,140,1),crate::block::EMERALD_BLOCK),(IVec3::new(2,140,1),crate::block::DIAMOND_BLOCK),(IVec3::new(3,140,1),crate::block::GOLD_BLOCK)];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for (p,id) in MARKERS{w.set_block_quiet(p,id);}}
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}
impl HangingPose{
    /// Conservative QA placement; exact angle snapping on a narrow support
    /// and wall attachment to another sign require original Java comparison.
    pub fn from_click_qa(w:&World,hit:IVec3,normal:IVec3,yaw:f32,sneaking:bool)->Option<Self>{
        if !qa_scope(w)||!yaw.is_finite()||!w.is_resident(hit)||!w.is_resident(hit+normal)||!w.get_block(hit+normal).is_air(){return None;}
        let support=w.get_block(hit);
        let solid=w.registry.get(support).solid&&crate::block::is_full_cube(support);
        if normal==IVec3::new(0,-1,0){
            if !solid&&support!=OAK_FENCE&&Self::from_raw(support.0).is_none(){return None;}
            let rotation=(((yaw+std::f32::consts::PI)*16./std::f32::consts::TAU).round()as i32).rem_euclid(16)as u8;
            return Some(Self::Ceiling{rotation,attached:sneaking||!solid});
        }
        if normal.y!=0||normal.x.abs()+normal.z.abs()!=1||!solid{return None;}
        // Wall sign hangs along clicked side; front is perpendicular
        // to the bracket. Choose the facing nearer the player eye.
        let look=Vec3::new(-yaw.sin(),0.,-yaw.cos());
        let facing=if normal.x!=0{if look.z>0.{0}else{1}}else{if look.x>0.{3}else{2}};
        Some(Self::Wall{facing})
    }
    pub fn supports(self,at:IVec3)->[IVec3;2]{
        match self{
            Self::Ceiling{..}=>[at+IVec3::new(0,1,0);2],
            Self::Wall{facing}=>{let (x,z)=crate::block::facing_offset(facing);let d=IVec3::new(-z,0,x);[at+d,at+IVec3::new(-d.x,-d.y,-d.z)]},
        }
    }
    pub fn supported(self,w:&World,at:IVec3)->bool{
        let supports=self.supports(at);
        supports.iter().any(|&p|{
            if !w.is_resident(p){return false;}
            let id=w.get_block(p);let full=w.registry.get(id).solid&&crate::block::is_full_cube(id);
            match self{Self::Ceiling{..}=>full||id==OAK_FENCE||Self::from_raw(id.0).is_some(),Self::Wall{..}=>full}
        })
    }
    /// Unloaded support does not destroy a sign. Horizontal bar
    /// survival is left unchanged in this candidate, per Java changelog.
    pub fn lost_support_qa(self,w:&World,at:IVec3,edited:Option<IVec3>)->bool{
        if !qa_scope(w)||matches!(self,Self::Wall{..}){return false;}
        let a=self.supports(at);a.iter().all(|p|w.is_resident(*p))&&edited.map_or(true,|p|a.contains(&p))&&!self.supported(w,at)
    }
    /// Provisional selection bounds; confirm exact shapes on Java.
    pub fn selection_qa(self)->([f32;3],[f32;3]){
        let angle=self.yaw().unwrap_or_default();let (s,c)=angle.sin_cos();let width=0.44;
        let x=width*c.abs()+0.063*s.abs();let z=width*s.abs()+0.063*c.abs();
        ([0.5-x,0.,0.5-z],[0.5+x,1.,0.5+z])
    }
}

#[cfg(test)]
#[test]
fn placa_suspensa_qa_receita_apoio_texto_save(){
 use crate::{block::{STONE,AIR,WATER,OAK_FENCE},item::{ItemRegistry,ItemStack,ITEM_CHAIN,ITEM_LOG,ITEM_STRIPPED_OAK_LOG,ITEM_OAK_HANGING_SIGN},crafting::{CraftingGrid,recipes},sign::{SignPose,StyleAction,EditSign,SignStyle},dye_palette::DyeColor,save};
 let reg=ItemRegistry::new();let mut g=CraftingGrid::new(3,3);
 g.cells[0]=Some(ItemStack::new(&reg,ITEM_CHAIN,1));g.cells[2]=g.cells[0];
 for i in 3..9{g.cells[i]=Some(ItemStack::new(&reg,ITEM_STRIPPED_OAK_LOG,1));}
 let mut wrong=g.clone();for i in 3..9{wrong.cells[i]=Some(ItemStack::new(&reg,ITEM_LOG,1));}
 assert!(wrong.craft_once(&recipes(),&reg).is_none());
 assert_eq!(g.craft_once(&recipes(),&reg),Some(ItemStack::new(&reg,ITEM_OAK_HANGING_SIGN,6)));
 assert!(g.cells.iter().all(Option::is_none));
 let mut w=World::new(QA_SEED);mark_arena(&mut w);
 let s=IVec3::new(8,163,8);w.set_block_quiet(s,STONE);
 let bn=IVec3::new(0,-1,0);
 let top=HangingPose::from_click_qa(&w,s,bn,0.,false).unwrap();assert!(matches!(top,HangingPose::Ceiling{attached:false,..}));
 assert!(w.place_sign(s+bn,SignPose::Hanging(top)));
 let narrow=s+IVec3::new(3,0,0);w.set_block_quiet(narrow,OAK_FENCE);
 let h=HangingPose::from_click_qa(&w,narrow,bn,0.,false).unwrap();assert!(matches!(h,HangingPose::Ceiling{attached:true,..}));
 assert!(w.place_sign(narrow+bn,SignPose::Hanging(h)));
 let side=s+IVec3::new(1,0,0);let wall=HangingPose::from_click_qa(&w,s,IVec3::new(1,0,0),0.,false).unwrap();
 assert!(matches!(wall,HangingPose::Wall{..}));assert!(w.place_sign(side,SignPose::Hanging(wall)));
 assert!(HangingPose::from_click_qa(&w,s,IVec3::new(0,1,0),0.,false).is_none());
 let wet=IVec3::new(8,163,12);w.set_block_quiet(wet,STONE);w.set_block_quiet(wet+bn,WATER);
 assert!(HangingPose::from_click_qa(&w,wet,bn,0.,false).is_none());assert_eq!(w.get_block(wet+bn),WATER);
 let mut normal=World::new(QA_SEED);normal.set_block_quiet(s,STONE);assert!(!normal.place_sign(s+bn,SignPose::Hanging(top)));
 let pos=s+bn;let id=w.get_block(pos);
 let mut e=EditSign{at:pos,id,side:0,line:0,text:Default::default(),style:SignStyle::default()};
 e.insert(&"W".repeat(100));assert!(crate::sign::line_width(&e.text[0])<=TEXT_WIDTH);
 assert!(w.set_sign_text(pos,id,0,e.text));assert!(w.set_sign_text(pos,id,1,["Verso".into(),String::new(),String::new(),String::new()]));
 assert!(w.apply_sign_style(pos,1,StyleAction::Dye(DyeColor::Blue)));assert!(w.apply_sign_style(pos,1,StyleAction::Glow(true)));assert!(w.apply_sign_style(pos,0,StyleAction::Wax));
 assert!(!w.set_sign_text(pos,id,0,Default::default()));
 w.set_block_quiet(IVec3::new(4,160,4),crate::block::STRIPPED_OAK_X);
 let bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_HANGING_SIGNS));
 let back=save::game_from_bytes(&bytes).unwrap().world;assert_eq!(back.sign_texts(),w.sign_texts());
 let footer=bytes.len()-12;assert_eq!(&bytes[footer+4..footer+8],b"HSG1");
 let mut downgraded=bytes[..footer].to_vec();downgraded[4..8].copy_from_slice(&bytes[footer..footer+4]);let crc=crate::texpack::crc32(&downgraded).to_le_bytes();downgraded.extend_from_slice(&crc);
 assert!(save::game_from_bytes(&downgraded).is_err());
 w.set_block_quiet(s,AIR);assert!(w.unsupported_signs(Some(s)).contains(&pos));assert!(!w.unsupported_signs(Some(s)).contains(&side));
 println!("HANGING_QA_CORE_OK recipe6=1 wrong_log=0 ceiling=2 wall=1 ground=0 wet=0 ordinary=0 text_width=60 sides=2 wax=1 version=72 reopened=1 downgrade_refused=1");
}
