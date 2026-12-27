//! Ordinary compass and echo shard carriers. Separate IDs from the
//! signed R room; original fallback sprites, local 32-frame import.
use crate::{item::{ItemDef,ItemId,ITEM_COMPASS},crafting::Recipe,texpack::{Image,HudSpriteMesh,TexturePack}};
pub const COMPASS:ItemId=ItemId(4198);
pub const ECHO:ItemId=ItemId(4199);
pub const COMPASS_NAME:&str="bussola de recuperacao";
pub const ECHO_NAME:&str="fragmento de eco";
pub fn enabled()->bool{
    #[cfg(feature="qa-recovery-compass-runtime")]
    if crate::recovery_qa::active(){return false;}
    true
}
pub const START:u16=(crate::texture::ATLAS_LAYERS+13)as u16;
pub fn frame_cell(frame:u8)->(u16,u32,u32){let f=frame.min(31);let i=u32::from(f%9);(START+u16::from(f/9),(i%3)*20+2,(i/3)*20+2)}
pub fn compass_tile(frame:u8)->u16{frame_cell(frame).0}
pub const fn echo_tile()->u16{START+4}
pub fn frame_uv(frame:u8,uv:[f32;2])->[f32;2]{let(_,x,y)=frame_cell(frame);[(x as f32+16.*uv[0])/64.,(y as f32+16.*uv[1])/64.]}
pub fn item_defs()->[ItemDef;2]{[
    ItemDef{id:COMPASS,name:COMPASS_NAME,max_stack:64,places:None,tool:None,armor:None,food:None,color:[0.22,0.65,0.67],tile:START},
    ItemDef{id:ECHO,name:ECHO_NAME,max_stack:64,places:None,tool:None,armor:None,food:None,color:[0.12,0.46,0.46],tile:echo_tile()}
]}
pub fn recipe()->Recipe{let mut pattern=vec![Some(ECHO);9];pattern[4]=Some(ITEM_COMPASS);
    Recipe{name:COMPASS_NAME,pattern,width:3,height:3,ingredients:Vec::new(),output:COMPASS,output_count:1,initial_planks:None}}
/// Own fallback pixels, not from original art. Direction 0 points up;
/// each next frame rotates clockwise by 1/32 turn.
pub fn compass_image(frame:u8)->Image{
    let mut rgba=Vec::with_capacity(1024);
    let angle=f32::from(frame.min(31))*std::f32::consts::TAU/32.;let dx=angle.sin();let dy=-angle.cos();
    for y in 0..16{for x in 0..16{let px=x as f32-7.5;let py=y as f32-7.5;let r=px*px+py*py;let along=px*dx+py*dy;let cross=(px*dy-py*dx).abs();
        let c=if r>49.{[0,0,0,0]}else if r>36.{[35,76,83,255]}else if cross<0.9&&along>=0.&&along<6.{[110,244,221,255]}else if cross<0.9&&along>-4.&&along<0.{[40,118,125,255]}else{[17,43,49,255]};
        rgba.extend_from_slice(&c);
    }}
    Image{width:16,height:16,rgba}
}
pub fn echo_image()->Image{
    let mut rgba=Vec::with_capacity(1024);
    for y in 0..16i32{for x in 0..16i32{
        let c=if (x-7).abs()+((y-8).abs()/2)>5||y<2||y>14{[0,0,0,0]}
            else if x+y<16{[43,162,167,255]}else{[22,85,102,255]};rgba.extend_from_slice(&c);
    }}Image{width:16,height:16,rgba}
}
pub fn pages(frames:&[Image;32],echo:&Image)->[Image;5]{
    let mut pages=std::array::from_fn(|_|Image{width:64,height:64,rgba:vec![0;64*64*4]});
    for (i,image) in frames.iter().enumerate(){let(tile,x,y)=frame_cell(i as u8);let page=&mut pages[usize::from(tile-START)];
        for dy in 0..20{for dx in 0..20{let p=image.pixel((dx as i32-2).clamp(0,15)as u32,(dy as i32-2).clamp(0,15)as u32);let off=(((y+dy-2)*64+x+dx-2)*4)as usize;page.rgba[off..off+4].copy_from_slice(&p);}}
    }
    pages[4]=echo.scaled_nearest(64,64);pages
}
pub fn append_atlas(out:&mut Vec<u8>){
    assert_eq!(out.len(),usize::from(START)*64*64*4);
    for image in pages(&std::array::from_fn(|i|compass_image(i as u8)),&echo_image()){out.extend_from_slice(&image.rgba);}
}
pub fn hud_sprite(frame:u8,pack:Option<&TexturePack>)->&HudSpriteMesh{
    if let Some(s)=pack.and_then(|p|p.native_recovery_sprite(frame)){return s;}
    static FALLBACK:std::sync::OnceLock<[HudSpriteMesh;32]>=std::sync::OnceLock::new();
    &FALLBACK.get_or_init(||std::array::from_fn(|i|HudSpriteMesh::bake(&compass_image(i as u8))))[usize::from(frame.min(31))]
}
pub fn echo_hud(pack:Option<&TexturePack>)->&HudSpriteMesh{
    if let Some(s)=pack.and_then(|p|p.native_echo_sprite()){return s;}
    static FALLBACK:std::sync::OnceLock<HudSpriteMesh>=std::sync::OnceLock::new();
    FALLBACK.get_or_init(||HudSpriteMesh::bake(&echo_image()))
}

/// Preserve the existing loot if a custom local table's projected count
/// cannot fit; require a whole transaction and never wrap a count.
pub(crate) fn append_echo_if_fits(loot:&mut Vec<crate::item::ItemStack>,count:u32,items:&crate::item::ItemRegistry)->bool{
    use crate::{item::ItemStack,storage::ChestState};
    if count>27*64||items.get(ECHO).is_none(){return false;}
    let mut chest=ChestState::new();
    for &stack in loot.iter(){if chest.add(stack,items).is_some(){return false;}}
    let mut echo=Vec::new();let mut left=count;
    while left>0{let n=left.min(64)as u8;let stack=ItemStack::new(items,ECHO,n);if chest.add(stack,items).is_some(){return false;}echo.push(stack);left-=u32::from(n);}
    loot.extend(echo);true
}
#[test]
fn native_recovery_registry_recipe_local_projection_and_atlas(){
    use crate::{item::{ItemRegistry,ItemStack,ITEM_COMPASS},cidade_ancestral::FRAGMENTO};
    let items=ItemRegistry::new();assert_ne!(FRAGMENTO,ECHO);
    assert_eq!(items.ids().filter(|id|*id==COMPASS).count(),1);assert_eq!(items.ids().filter(|id|*id==ECHO).count(),1);
    assert!(items.get(ItemId(4100)).is_none()&&items.get(ItemId(4101)).is_none());
    let r=recipe();assert_eq!(r.output,COMPASS);assert_eq!(r.pattern[4],Some(ITEM_COMPASS));assert_eq!(r.pattern.iter().filter(|s|**s==Some(ECHO)).count(),8);
    let mut loot=vec![ItemStack::new(&items,FRAGMENTO,3)];
    assert!(append_echo_if_fits(&mut loot,67,&items));assert_eq!(loot.iter().filter(|s|s.item==ECHO).map(|s|u32::from(s.count)).sum::<u32>(),67);
    let before=loot.clone();assert!(!append_echo_if_fits(&mut loot,27*64,&items));assert_eq!(loot,before);
    let frames=std::array::from_fn(|i|compass_image(i as u8));let pages=pages(&frames,&echo_image());
    for f in 0..32{let(t,x,y)=frame_cell(f);let p=&pages[usize::from(t-START)];
        for yy in 0..16{for xx in 0..16{assert_eq!(p.pixel(x+xx,y+yy),frames[usize::from(f)].pixel(xx,yy));}}
    }
    assert_ne!(frames[0].rgba,frames[8].rgba);assert_eq!(crate::texture::atlas_layers(),crate::texture::ATLAS_LAYERS+18+u32::from(cfg!(feature="qa-hay-native"))+3*u32::from(cfg!(feature="qa-mycelium-native")));
    let root=std::env::temp_dir().join(format!("tc-recovery-native-local-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _clean=Clean(root.clone());
    let path=root.join("data/minecraft/loot_table/chests/ancient_city.json");std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path,br#"{"type":"minecraft:chest","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:echo_shard","functions":[{"function":"minecraft:set_count","count":2}]}]}]}"#).unwrap();
    let local=crate::vanilla_data::load_from_path(&root).unwrap();let table=local.chest_loot_roll(crate::vanilla_loot::ChestLootKind::AncientCity,7,&items).unwrap();
    assert_eq!(table,vec![ItemStack::new(&items,ECHO,2)]);assert_eq!(local.native_echo_catalog.unwrap().count(7),2);
    println!("RECOVERY_NATIVE_ITEMS_CORE_OK ids=2 distinct_disc=1 receipt=8 local_loot=1 marginal=1 capacity_atomic=1 frame_pixels=8192 fallback=1");
}

#[test]
fn native_recovery_local_frame_import_and_echo(){
    // A completely authored PNG fixture: uncompressed zlib, distinct
    // colors per frame, no original client pixels in the repository.
    fn png(color:[u8;4])->Vec<u8>{
        fn chunk(out:&mut Vec<u8>,tag:&[u8;4],data:&[u8]){
            out.extend_from_slice(&(data.len()as u32).to_be_bytes());let start=out.len();out.extend_from_slice(tag);out.extend_from_slice(data);
            let crc=crate::texpack::crc32(&out[start..]);out.extend_from_slice(&crc.to_be_bytes());
        }
        let mut scan=Vec::new();for _ in 0..16{scan.push(0);for _ in 0..16{scan.extend_from_slice(&color);}}
        let n=scan.len()as u16;let mut z=vec![0x78,0x01,0x01];z.extend_from_slice(&n.to_le_bytes());z.extend_from_slice(&(!n).to_le_bytes());z.extend_from_slice(&scan);
        let(mut a,mut b)=(1u32,0u32);for v in scan{a=(a+u32::from(v))%65521;b=(b+a)%65521;}
        z.extend_from_slice(&((b<<16)|a).to_be_bytes());
        let mut out=b"\x89PNG\r\n\x1a\n".to_vec();let mut hdr=Vec::new();hdr.extend_from_slice(&16u32.to_be_bytes());hdr.extend_from_slice(&16u32.to_be_bytes());hdr.extend_from_slice(&[8,6,0,0,0]);
        chunk(&mut out,b"IHDR",&hdr);chunk(&mut out,b"IDAT",&z);chunk(&mut out,b"IEND",&[]);out
    }
    let root=std::env::temp_dir().join(format!("tc-recovery-native-art-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _clean=Clean(root.clone());
    let dir=root.join("assets/minecraft/textures/item");std::fs::create_dir_all(&dir).unwrap();
    let color=|i:u8|[i*7,51,186,255];
    for i in 0..32u8{std::fs::write(dir.join(format!("recovery_compass_{i:02}.png")),png(color(i))).unwrap();}
    std::fs::write(dir.join("echo_shard.png"),png([14,88,92,255])).unwrap();
    let pack=crate::texpack::load_from_path(&root).unwrap();
    for frame in 0..32u8{let(t,x,y)=frame_cell(frame);let page=pack.tile(t).unwrap();let q=color((frame+16)%32);
        assert_eq!(page.pixel(x,y),q);assert_eq!(page.pixel(x-2,y-2),q);assert_eq!(page.pixel(x+17,y+17),q);
        assert_eq!(pack.native_recovery_sprite(frame).unwrap().rects[0].color,q);
    }
    assert_eq!(echo_hud(Some(&pack)).rects[0].color,[14,88,92,255]);
    assert_eq!(pack.item_icon(COMPASS_NAME).unwrap().pixel(0,0),color(16));assert_eq!(pack.tile(echo_tile()).unwrap().pixel(0,0),[14,88,92,255]);
    std::fs::remove_file(dir.join("recovery_compass_19.png")).unwrap();
    let partial=crate::texpack::load_from_path(&root).unwrap();let(t,x,y)=frame_cell(3);
    assert_eq!(partial.tile(t).unwrap().pixel(x+7,y+7),compass_image(3).pixel(7,7));
    let(t,x,y)=frame_cell(4);assert_eq!(partial.tile(t).unwrap().pixel(x,y),color(20));
    println!("RECOVERY_NATIVE_LOCAL_ART_OK frames=32 mapping=1 gutters=1 echo=1 partial_fallback=1 authored=1");
}
