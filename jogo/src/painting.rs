//! Quadros Java 1.21: dados da instalação local, geometria própria.
//! Sem PNG externo embutido. O catálogo é assado uma vez; salvar o ID
//! textual, nunca a posição no atlas (a instalação pode mudar).
use crate::{
    block::facing_offset,chunk::WORLD_HEIGHT,endgame::ray_hit_aabb,
    math::{Aabb,IVec3,Vec3},texpack::{decode_png,Image},vanilla_data::parse_json,world::World,
};
use std::collections::BTreeSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum HangingTarget { Frame(crate::item_frame::ItemFrame), Painting(usize) }
pub const MAX_VARIANTS:usize=64;
pub const MAX_PAINTINGS:usize=4096;
pub const MAX_PAINTING_ID:usize=96;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Variant {
    pub id:String,
    pub width:u8,
    pub height:u8,
}
impl Variant {
    pub fn valid(&self)->bool{local_id(&self.id).is_some()&&(1..=16).contains(&self.width)&&(1..=16).contains(&self.height)}
}
#[derive(Debug,Default)]
pub struct Catalog {
    pub variants:Vec<Variant>,
    pub images:Vec<Image>,
    pub back:Option<Image>,
}
impl Catalog {
    pub fn slot(&self,id:&str)->Option<u16>{
        self.variants.binary_search_by(|v|v.id.as_str().cmp(id)).ok().map(|i|crate::texture::TILE_PAINTING_FIRST+i as u16)
    }
}
/// IDs da instalação vanilla, não caminhos arbitrários do disco.
fn local_id(id:&str)->Option<&str>{
    let bare=id.strip_prefix("minecraft:").unwrap_or(id);
    (!bare.is_empty()&&bare.len()<=MAX_PAINTING_ID&&bare.split('/').all(|part|
        !part.is_empty()&&part!="."&&part!=".."&&part.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||matches!(c,b'_'|b'-'|b'.')))).then_some(bare)
}

/// Java 1.21 usa o registro painting_variant e o tag placeable para
/// colocação normal. Só a lista explícita tem acesso ao catálogo.
/// Tags aninhadas são resolvidas com limite e detecção de ciclos;
/// a ausência do tag é erro, e não permissão para usar toda arte.
pub fn bake_from_local(mut read:impl FnMut(&str)->Option<Vec<u8>>)->Result<Catalog,String>{
    fn tag(read:&mut impl FnMut(&str)->Option<Vec<u8>>,id:&str,depth:usize,active:&mut BTreeSet<String>,out:&mut BTreeSet<String>)->Result<(),String>{
        if depth>8||out.len()>MAX_VARIANTS||!active.insert(id.to_owned()){return Err("tag de quadros cíclica/grande".into());}
        let path=format!("data/minecraft/tags/painting_variant/{id}.json");
        let data=read(&path).ok_or("tag de quadros não encontrada")?;
        let json=parse_json(&data)?;
        let vals=json.get("values").and_then(|v|v.as_arr()).ok_or("tag inválida")?;
        if vals.len()>MAX_VARIANTS*2{return Err("tag grande demais".into());}
        for v in vals{
            let (entry,required)=if let Some(s)=v.as_str(){(s,true)}else{
                (v.get("id").and_then(|i|i.as_str()).ok_or("ID da tag inválido")?,
                    v.get("required").and_then(|i|i.as_bool()).unwrap_or(true))
            };
            if let Some(inner)=entry.strip_prefix('#'){
                let inner=local_id(inner).ok_or("ID de tag inválido")?;
                // Uma tag opcional ausente pode ser ignorada, mas ciclo,
                // corrupção ou limite nunca ficam escondidos.
                let p=format!("data/minecraft/tags/painting_variant/{inner}.json");
                if !required&&read(&p).is_none(){continue;}
                tag(read,inner,depth+1,active,out)?;
            }else{
                let bare=local_id(entry).ok_or("ID inválido de pintura")?;
                if !required&&read(&format!("data/minecraft/painting_variant/{bare}.json")).is_none(){continue;}
                out.insert(bare.to_owned());
                if out.len()>MAX_VARIANTS{return Err("quadros demais para o orçamento".into());}
            }
        }
        active.remove(id);Ok(())
    }
    let mut ids=BTreeSet::new();
    tag(&mut read,"placeable",0,&mut BTreeSet::new(),&mut ids)?;
    if ids.is_empty(){return Err("lista placeable vazia".into());}
    let mut out=Catalog::default();
    for id in ids {
        let bytes=read(&format!("data/minecraft/painting_variant/{id}.json")).ok_or("variante sem definição")?;
        let data=parse_json(&bytes)?;
        let dim=|name:&str|->Option<u8>{
            let n=data.get(name)?.as_f64()?;
            (n.is_finite()&&n.fract()==0.&&(1. ..=16.).contains(&n)).then_some(n as u8)
        };
        let Some(width)=dim("width")else{return Err("largura de quadro inválida".into());};
        let Some(height)=dim("height")else{return Err("altura de quadro inválida".into());};
        let asset=data.get("asset_id").and_then(|v|v.as_str()).and_then(local_id).ok_or("asset_id inválido")?;
        let bytes=read(&format!("assets/minecraft/textures/painting/{asset}.png")).ok_or("quadro sem imagem local")?;
        let image=decode_png(&bytes)?;
        if image.width*height as u32!=image.height*width as u32{return Err("imagem com proporção incompatível".into());}
        out.variants.push(Variant{id,width,height});
        out.images.push(image.scaled_nearest(crate::texture::TILE_SIZE,crate::texture::TILE_SIZE));
    }
    out.back=read("assets/minecraft/textures/painting/back.png").and_then(|b| decode_png(&b).ok())
        .map(|i|i.scaled_nearest(crate::texture::TILE_SIZE,crate::texture::TILE_SIZE));
    Ok(out)
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Painting {
    pub at:IVec3,pub facing:u8,pub variant:String,pub width:u8,pub height:u8,
}
impl Painting {
    pub fn new(at:IVec3,normal:IVec3,v:&Variant)->Option<Self>{
        let facing=(0..4).find(|&f|{let(dx,dz)=facing_offset(f);normal==IVec3::new(dx,0,dz)})?;
        let q=Self{at,facing,variant:local_id(&v.id)?.to_owned(),width:v.width,height:v.height};
        q.valid().then_some(q)
    }
    pub fn valid(&self)->bool{
        self.facing<4 && local_id(&self.variant)==Some(self.variant.as_str()) && (1..=16).contains(&self.width) && (1..=16).contains(&self.height)
            && (0..WORLD_HEIGHT).contains(&self.at.y)
            && self.at.x.unsigned_abs()<=29_999_983&&self.at.z.unsigned_abs()<=29_999_983
            && self.cells().all(|p|(0..WORLD_HEIGHT).contains(&p.y)&&p.x.unsigned_abs()<=29_999_983&&p.z.unsigned_abs()<=29_999_983)
    }
    fn offset(&self)->IVec3{let(x,z)=facing_offset(self.facing);IVec3::new(x,0,z)}
    fn right_cell(&self)->IVec3 {let n=self.offset();IVec3::new(n.z,0,-n.x)}
    pub fn cells(&self)->impl Iterator<Item=IVec3>+'_{
        let r=self.right_cell();
        let w=i32::from(self.width);let h=i32::from(self.height);
        (-(h-1)/2..=h/2).flat_map(move |dy| (-(w-1)/2..=w/2).map(move |dx|
            IVec3::new(self.at.x+r.x*dx,self.at.y+dy,self.at.z+r.z*dx)))
    }
    pub fn normal(&self)->Vec3{let n=self.offset();Vec3::new(n.x as f32,0.,n.z as f32)}
    pub fn right(&self)->Vec3{let r=self.right_cell();Vec3::new(r.x as f32,0.,r.z as f32)}
    pub fn center(&self)->Vec3{
        Vec3::new(self.at.x as f32+0.5,self.at.y as f32+0.5,self.at.z as f32+0.5)
            -self.normal()*(0.5-1./32.)
            + self.right()*(if self.width%2==0 {0.5}else{0.})
            + Vec3::new(0.,if self.height%2==0{0.5}else{0.},0.)
    }
    pub fn bounds(&self)->Aabb{
        let center=self.center();let n=self.normal();let w=f32::from(self.width)*0.5;
        let half=Vec3::new(if n.x==0.{w}else{1./32.},f32::from(self.height)*0.5,if n.z==0.{w}else{1./32.});
        Aabb{min:center-half,max:center+half}
    }
    pub fn hit(&self,eye:Vec3,dir:Vec3,max:f32)->Option<f32>{
        // Quadros podem ser removidos pelo lado acessível; a caixa
        // fina não cria colisão física de movimento.
        ray_hit_aabb(self.bounds(),eye,dir,max)
    }
    pub fn all_resident(&self,world:&World)->bool{
        let n=self.offset();
        self.cells().all(|p|world.is_resident(p)&&world.is_resident(IVec3::new(p.x-n.x,p.y,p.z-n.z)))
    }
    pub fn supported(&self,world:&World)->bool{
        let n=self.offset();let bounds=self.bounds();
        self.valid()&&self.all_resident(world)&&self.cells().all(|p|{
            let support=world.get_block(IVec3::new(p.x-n.x,p.y,p.z-n.z));
            let solid=world.registry.get(support).solid||crate::sign::SignPose::from_id(support).is_some();
            solid&&!world.collision_boxes(p).into_iter().any(|b|b.intersects(bounds))
        })
    }
}
/// Seleciona entre os maiores quadros que realmente cabem. Arte não
/// determina suporte; testa todas as dimensões do catálogo local.
pub fn choose(world:&World,existing:&[Painting],at:IVec3,normal:IVec3,variants:&[Variant],roll:u64)->Option<Painting>{
    let mut best=Vec::new();let mut area=0;
    for v in variants{
        let Some(p)=Painting::new(at,normal,v)else{continue;};
        let size=u16::from(v.width)*u16::from(v.height);
        if size<area||!p.supported(world)||existing.iter().any(|q|q.bounds().intersects(p.bounds()))
            ||world.item_frames().iter().any(|f|f.state!=crate::item_frame::FrameState::Removed&&f.bounds().intersects(p.bounds())){continue;}
        if size>area{area=size;best.clear();}
        best.push(p);
    }
    if best.is_empty(){None}else{Some(best.swap_remove((roll%best.len() as u64)as usize))}
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{AIR,STONE},chunk::ChunkPos,item_frame::ItemFrame,save::{game_from_bytes,world_to_bytes,save_version_of,SAVE_VERSION_PAINTINGS}};
    fn variant(id:&str,w:u8,h:u8)->Variant{Variant{id:id.into(),width:w,height:h}}
    fn wall(world:&mut World,p:&Painting){
        let n=p.offset();
        for cell in p.cells(){
            let support=IVec3::new(cell.x-n.x,cell.y,cell.z-n.z);
            for q in [cell,support]{let cp=ChunkPos::from_world(q.x,q.z);if !world.contains_chunk(cp){world.insert_chunk(crate::chunk::Chunk::new(cp));}}
            world.set_block_quiet(cell,AIR);world.set_block_quiet(support,STONE);
        }
    }
    #[test]
    fn painting_fits_wall_hangs_and_drops_support_once_across_chunk(){
        let atlas=[variant("small",1,1),variant("wide_a",2,1),variant("wide_b",2,1),variant("big",2,2)];
        for normal in [IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)]{
            let mut w=World::new(73);
            let at=IVec3::new(15,160,15);
            let p=Painting::new(at,normal,&atlas[3]).unwrap();
            assert!(p.valid());
            assert!(Painting::new(at,IVec3::new(0,1,0),&atlas[0]).is_none());
            wall(&mut w,&p);
            let selected=choose(&w,&[],at,normal,&atlas,0).unwrap();
            assert_eq!(selected,p);
            assert_eq!(selected.cells().count(),4);
            assert!(w.place_painting(selected.clone()));
            assert!(!w.place_painting(selected.clone()));
            assert!(w.collision_boxes(at).is_empty());
            assert!(selected.hit(selected.center()+selected.normal()*2.,selected.normal()*-1.,3.).is_some());
            assert!(!w.place_item_frame(ItemFrame::placed(at,normal).unwrap()));
            let bytes=world_to_bytes(&w);
            assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_PAINTINGS));
            let mut loaded=game_from_bytes(&bytes).unwrap().world;
            assert_eq!(loaded.paintings(),&[selected.clone()]);
            // O save grava somente chunks editados. Em uma orientação,
            // a célula de ar do quadro cruza para um chunk vazio não
            // editado; simule sua chegada pelo streaming antes de quebrar.
            let n=selected.offset();
            for cell in selected.cells(){
                for q in [cell,IVec3::new(cell.x-n.x,cell.y,cell.z-n.z)]{
                    let cp=ChunkPos::from_world(q.x,q.z);
                    if !loaded.contains_chunk(cp){
                        assert!(loaded.prune_paintings().is_empty());
                        assert!(w.chunks().find(|c|c.pos==cp).is_some_and(|c|!c.edited));
                        loaded.insert_chunk(crate::chunk::Chunk::new(cp));
                    }
                }
            }
            assert!(selected.supported(&loaded));
            let support=IVec3::new(at.x-normal.x,at.y,at.z-normal.z);
            let cp=ChunkPos::from_world(support.x,support.z);
            let removed=loaded.remove_chunk(cp).unwrap();
            assert!(loaded.prune_paintings().is_empty());
            loaded.insert_chunk(removed);
            loaded.set_block_quiet(support,AIR);
            assert_eq!(loaded.prune_paintings(),vec![selected.clone()]);
            assert!(loaded.prune_paintings().is_empty());
            assert!(game_from_bytes(&world_to_bytes(&loaded)).unwrap().world.paintings().is_empty());
            let mut corrupt=bytes;
            let footer=corrupt.len()-16;
            corrupt[footer..footer+4].copy_from_slice(&u32::MAX.to_le_bytes());
            let end=corrupt.len()-4;let crc=crate::texpack::crc32(&corrupt[..end]).to_le_bytes();
            corrupt[end..].copy_from_slice(&crc);
            assert!(game_from_bytes(&corrupt).is_err());
        }
        println!("PAINTING_WALL_SAVE_OK orientations=4 max_fit=1 collision=0 overlap=1 unload_preserved=1 drops_once=1 crc=4");
    }
    #[test]
    fn painting_random_tie_and_space_no_invented_support(){
        let mut w=World::new(7);let at=IVec3::new(4,160,4);let normal=IVec3::new(0,0,1);
        let variants=[variant("small",1,1),variant("wide_a",2,1),variant("wide_b",2,1),variant("big",2,2)];
        let p=Painting::new(at,normal,&variants[1]).unwrap();wall(&mut w,&p);
        assert_eq!(choose(&w,&[],at,normal,&variants,0).unwrap().variant,"wide_a");
        assert_eq!(choose(&w,&[],at,normal,&variants,1).unwrap().variant,"wide_b");
        w.set_block_quiet(IVec3::new(5,160,3),AIR);
        assert_eq!(choose(&w,&[],at,normal,&variants,0).unwrap().variant,"small");
        w.set_block_quiet(IVec3::new(4,160,3),AIR);
        assert!(choose(&w,&[],at,normal,&variants,0).is_none());
        assert!(!variant("../bad",1,1).valid());
        assert!(!variant("big",17,1).valid());
        println!("PAINTING_VARIANT_OK max_fit=1 ties=2 reduced=1 no_support=1");
    }
}

#[cfg(test)]
#[test]
fn pintura_crafting_todas_las_sinal_e_recusa_sem_apoio(){
    use crate::{crafting::{recipes,CraftingGrid},dye_palette::DyeColor,item::{ItemRegistry,ItemStack,ITEM_STICK,ITEM_PAINTING},block::STONE,sign::SignPose};
    let items=ItemRegistry::new();let recipes=recipes();
    for color in DyeColor::ALL{
        let mut grid=CraftingGrid::new(3,3);
        grid.cells.fill(Some(ItemStack::new(&items,ITEM_STICK,1)));
        grid.cells[4]=Some(ItemStack::new(&items,color.wool(),1));
        let result=grid.craft_once(&recipes,&items).unwrap();
        assert_eq!(result.item,ITEM_PAINTING);assert_eq!(result.count,1);
        assert!(grid.cells.iter().all(Option::is_none));
    }
    // Uma abertura pode ter placa de suporte e passagem livre,
    // como a porta escondida descrita pela Mojang.
    let mut w=World::new(63);
    let at=IVec3::new(8,160,8);
    w.set_block_quiet(IVec3::new(8,159,7),STONE);
    assert!(w.place_sign(IVec3::new(8,160,7),SignPose::Standing(0)));
    let p=Painting::new(at,IVec3::new(0,0,1),&Variant{id:"small".into(),width:1,height:1}).unwrap();
    assert!(w.place_painting(p.clone()));assert!(w.collision_boxes(at).is_empty());
    w.set_block_quiet(IVec3::new(8,160,7),crate::block::AIR);
    assert_eq!(w.prune_paintings(),vec![p]);
    println!("PAINTING_RECIPE_OK colors=16 consumed=9 sign_support=1");
}
