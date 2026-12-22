//! Placa de carvalho comum: 16 rotações no piso, 4 paredes, quatro
//! linhas independentes de cada lado. Referência oficial Java:
//! https://www.minecraft.net/tr-tr/article/trails-tales-update-out-today-java
//! https://www.minecraft.net/ja-jp/article/taking-inventory--sign
//! Sem água coexistente nesta candidata (motor de bloco simples).
use crate::{block::{BlockId,OAK_SIGN_FIRST,OAK_SIGN_LAST,OAK_WALL_SIGN_FIRST},math::{IVec3,Vec3},world::World};

pub const MAX_SIGNS:usize=4096;
pub const MAX_LINE_BYTES:usize=256;
pub const LINE_WIDTH:u32=90;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SignPose{Standing(u8),Wall(u8)}
impl SignPose{
    pub fn from_id(id:BlockId)->Option<Self>{
        let n=id.0.checked_sub(OAK_SIGN_FIRST.0)?;
        if n<16{Some(Self::Standing(n as u8))}
        else if id.0<=OAK_SIGN_LAST.0{Some(Self::Wall((id.0-OAK_WALL_SIGN_FIRST.0)as u8))}
        else{None}
    }
    pub fn id(self)->BlockId{match self{Self::Standing(r)=>BlockId(OAK_SIGN_FIRST.0+(r%16)as u16),
        Self::Wall(f)=>BlockId(OAK_WALL_SIGN_FIRST.0+(f%4)as u16)}}
    pub fn from_click(normal:IVec3,yaw:f32)->Option<Self>{
        if normal==IVec3::new(0,1,0)&&yaw.is_finite(){
            Some(Self::Standing((((yaw+std::f32::consts::PI)*16./std::f32::consts::TAU).round() as i32).rem_euclid(16)as u8))
        }else{(0..4).find(|&f|{let(x,z)=crate::block::facing_offset(f);normal==IVec3::new(x,0,z)}).map(Self::Wall)}
    }
    pub fn yaw(self)->f32{match self{Self::Standing(r)=>r as f32*std::f32::consts::TAU/16.,
        Self::Wall(f)=>[0.,std::f32::consts::PI,-std::f32::consts::FRAC_PI_2,std::f32::consts::FRAC_PI_2][f as usize]}}
    pub fn front(self)->Vec3{let(s,c)=self.yaw().sin_cos();Vec3::new(-s,0.,-c)}
    pub fn center(self,at:IVec3)->Vec3{
        let (height,offset)=match self{Self::Standing(_)=>(0.75,0.),Self::Wall(_)=>(0.5,0.4375)};
        Vec3::new(at.x as f32+0.5,at.y as f32+height,at.z as f32+0.5)-self.front()*offset
    }
    pub fn support(self,at:IVec3)->IVec3{match self{Self::Standing(_)=>at+IVec3::new(0,-1,0),
        Self::Wall(f)=>{let(x,z)=crate::block::facing_offset(f);at+IVec3::new(-x,0,-z)}}}
    pub fn supported(self,w:&World,at:IVec3)->bool{
        let p=self.support(at);
        w.is_resident(p)&&w.registry.get(w.get_block(p)).solid
    }
    pub fn selection(self)->([f32;3],[f32;3]){
        match self{
            Self::Standing(_)=>([0.25,0.,0.25],[0.75,1.,0.75]),
            Self::Wall(f)=>match f{
                0=>([0.,0.25,0.875],[1.,0.75,1.]),
                1=>([0.,0.25,0.],[1.,0.75,0.125]),
                2=>([0.,0.25,0.],[0.125,0.75,1.]),
                _=>([0.875,0.25,0.],[1.,0.75,1.]),
            }
        }
    }
    pub fn side(self,at:IVec3,eye:Vec3)->usize{
        usize::from((eye-self.center(at)).dot(self.front())<0.)
    }
}

#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct SignText{pub sides:[[String;4];2]}
impl SignText{
    pub fn valid(&self)->bool{self.sides.iter().flatten().all(|s|valid_line(s))}
}
pub fn line_width(s:&str)->u32{
    // O mapa bitmap local é convertido uma única vez no pack. O
    // fallback 6 px é conservador e suporta acentos PT-BR.
    let font=crate::texpack::global().map(|p|&p.hud().inventory_font);
    s.chars().map(|c|font.and_then(|m|m.get(&c)).map_or(6,|g|g.width+1)).sum()
}
pub fn valid_line(s:&str)->bool{
    s.len()<=MAX_LINE_BYTES&&s.chars().all(|ch|!ch.is_control())
        // Validação de arquivo não depende de instalação/pack local.
        // Limita os bytes e a quantidade de caracteres, UI usa pixels.
        &&s.chars().count()<=90
}
pub fn append_line(line:&mut String,input:&str){
    for ch in input.chars().filter(|c|!c.is_control()){
        if line.len()+ch.len_utf8()>MAX_LINE_BYTES{break;}
        line.push(ch);
        if !valid_line(line)||line_width(line)>LINE_WIDTH{line.pop();break;}
    }
}
#[derive(Clone,Debug)]
pub struct EditSign{pub at:IVec3,pub id:BlockId,pub side:usize,pub line:usize,pub text:[String;4]}
impl EditSign{
    pub fn insert(&mut self,s:&str){append_line(&mut self.text[self.line],s);}
    pub fn backspace(&mut self){self.text[self.line].pop();}
    pub fn move_line(&mut self,offset:i32){self.line=(self.line as i32+offset).rem_euclid(4)as usize;}
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{STONE,AIR},item::{ItemRegistry,ITEM_OAK_SIGN,ITEM_PLANKS,ITEM_STICK},save::{game_from_bytes,game_to_bytes,save_version_of,SAVE_VERSION_SIGNS,PlayerSave},survival::SurvivalState};
    #[test]
    fn placas_receita_20_estados_lados_utf8_e_reabertura(){
        let items=ItemRegistry::new();assert_eq!(items.get(ITEM_OAK_SIGN).unwrap().max_stack,16);
        let recipe=crate::crafting::recipes().into_iter().find(|r|r.output==ITEM_OAK_SIGN).unwrap();
        assert_eq!(recipe.output_count,3);assert_eq!(recipe.pattern.iter().filter(|s|**s==Some(ITEM_PLANKS)).count(),6);
        assert_eq!(recipe.pattern.iter().filter(|s|**s==Some(ITEM_STICK)).count(),1);
        let mut w=World::new(13);
        for rot in 0..16u8{
            let pose=SignPose::Standing(rot);
            assert_eq!(SignPose::from_id(pose.id()),Some(pose));
            let p=IVec3::new(rot as i32+1,160,8);
            w.set_block_quiet(pose.support(p),STONE);
            assert!(w.place_sign(p,pose));
            assert!(w.collision_boxes(p).is_empty());
        }
        for f in 0..4u8{
            let pose=SignPose::Wall(f);let p=IVec3::new(f as i32*4+2,160,3);
            w.set_block_quiet(pose.support(p),STONE);assert!(w.place_sign(p,pose));
            assert_eq!(SignPose::from_id(pose.id()),Some(pose));
        }
        assert_eq!(w.sign_texts().len(),20);
        let p=IVec3::new(1,160,8);let id=w.get_block(p);
        let mut a=SignText::default();
        append_line(&mut a.sides[0][0],"Guardião");
        append_line(&mut a.sides[1][3],"Água
 Açude");
        assert_eq!(a.sides[1][3],"Água Açude");
        let mut limit=String::new();append_line(&mut limit,&"W".repeat(200));assert!(line_width(&limit)<=LINE_WIDTH);
        assert_eq!(SignPose::Standing(0).side(p,Vec3::new(p.x as f32+0.5,160.75,6.)),0);
        assert_eq!(SignPose::Standing(0).side(p,Vec3::new(p.x as f32+0.5,160.75,10.)),1);
        assert!(w.set_sign_text(p,id,0,a.sides[0].clone()));assert!(w.set_sign_text(p,id,1,a.sides[1].clone()));
        let mut st=SurvivalState::new();st.exhaustion=1.;
        let pos=Vec3::new(1.5,161.,10.5);let ply=PlayerSave::new(pos,0.,0.,pos,st);
        let bytes=game_to_bytes(&w,Some(&ply),&Default::default());
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_SIGNS));
        let back=game_from_bytes(&bytes).unwrap();
        assert_eq!(back.player.unwrap().survival.exhaustion,1.);
        let mut restored=back.world;assert_eq!(restored.sign_texts(),w.sign_texts());
        let mut bad=bytes.clone();let mark=bad.windows(4).position(|s|s==b"SGT1").unwrap();
        bad[mark+6]=7;let end=bad.len()-4;let crc=crate::texpack::crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&bad).is_err());
        restored.set_block_quiet(p,AIR);assert!(!restored.sign_texts().contains_key(&p));
        assert!(restored.place_sign(p,SignPose::Standing(0)));
        assert_eq!(restored.sign_texts()[&p],SignText::default());
        println!("SIGN_STATE_OK poses=20 sides=2 utf8=1 nested=1 reopens=1 malformed=1 text_reset=1");
    }
}
