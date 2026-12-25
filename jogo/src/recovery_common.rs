//! Recovery item logic in an ordinary world, independent of private R.
//! Native item IDs reuse the reserved noncolliding pair, with a typed
//! save gate. Local or authored fallback art; natural loot remains separate.
// The ordinary candidate is deliberately separate from private visual
// rooms whose dynamic atlas allocation starts after the fixed prefix.
#[cfg(any(feature="qa-recovery-compass-runtime",feature="qa-stonecutter-station",feature="qa-chiseled-bookshelf-runtime",feature="qa-composter-runtime"))]
compile_error!("ordinary recovery items must use the ordinary atlas profile; private visual rooms require a separate composition gate");
use crate::{item::{ItemDef,ItemId,ITEM_COMPASS},crafting::Recipe};
pub const COMPASS:ItemId=ItemId(4100);
pub const ECHO:ItemId=ItemId(4101);
pub const COMPASS_NAME:&str="bussola de recuperacao";
pub const ECHO_NAME:&str="fragmento de eco";
pub(crate) fn ordinary()->bool{
    #[cfg(feature="qa-recovery-compass-runtime")]
    if crate::recovery_qa::active(){return false;}
    true
}
pub(crate) const fn reserved(id:ItemId)->bool{id.0==4100||id.0==4101}
pub(crate) fn item_defs()->[ItemDef;2]{
    [ItemDef{id:COMPASS,name:COMPASS_NAME,max_stack:64,places:None,tool:None,armor:None,food:None,color:[0.22,0.65,0.67],tile:compass_tile(0)},
    ItemDef{id:ECHO,name:ECHO_NAME,max_stack:64,places:None,tool:None,armor:None,food:None,color:[0.12,0.46,0.46],tile:echo_tile()}]
}
pub(crate) fn recipe()->Recipe{
    let mut pattern=vec![Some(ECHO);9];pattern[4]=Some(ITEM_COMPASS);
    Recipe{name:COMPASS_NAME,pattern,width:3,height:3,ingredients:Vec::new(),output:COMPASS,output_count:1,initial_planks:None}
}
thread_local!{static READ:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(crate) fn private_read()->bool{ordinary()&&READ.with(std::cell::Cell::get)}
pub(crate) fn with_read<T>(f:impl FnOnce()->T)->Option<T>{
    if !ordinary()||READ.with(std::cell::Cell::get){return None;}
    struct Reset;impl Drop for Reset{fn drop(&mut self){READ.with(|r|r.set(false));}}
    READ.with(|r|r.set(true));let _reset=Reset;Some(f())
}

// Separate static atlas range. Original fallback geometry and colors;
 // actual user-supplied Java pixels take priority at runtime.
pub fn frame_cell(f:u8)->(u16,u32,u32){
    let f=f.min(31);let i=u32::from(f%9);(crate::texture::TILE_RECOVERY_COMMON_FIRST+u16::from(f/9),(i%3)*20+2,(i/3)*20+2)
}
pub fn compass_tile(f:u8)->u16{frame_cell(f).0}
pub fn echo_tile()->u16{compass_tile(0)+4}
pub fn frame_uv(f:u8,uv:[f32;2])->[f32;2]{let(_,x,y)=frame_cell(f);[(x as f32+16.*uv[0])/64.,(y as f32+16.*uv[1])/64.]}
pub(crate) fn fallback_frame(frame:u8)->crate::texpack::Image{
    let mut rgba=Vec::with_capacity(1024);
    let angle=f32::from(frame.min(31))*std::f32::consts::TAU/32.;let(s,c)=angle.sin_cos();
    for y in 0..16{for x in 0..16{
        let dx=x as f32-7.5;let dy=y as f32-7.5;let r=dx.hypot(dy);let along=dx*s-dy*c;let side=dx*c+dy*s;
        let px=if r>7.4{[0,0,0,0]}
        else if r>6.1{if dx+dy<0.{[132,205,213,255]}else{[56,98,109,255]}}
        else if side.abs()<0.85&&along.abs()<=5.4{if along>=0.{[100,247,226,255]}else{[30,104,123,255]}}
        else if r<1.2{[200,218,226,255]}
        else{[25,43,53,255]};rgba.extend(px);
    }}
    crate::texpack::Image{width:16,height:16,rgba}
}
pub(crate) fn fallback_echo()->crate::texpack::Image{
    let mut rgba=Vec::with_capacity(1024);for y in 0..16i32{for x in 0..16i32{
        let d=(x-7).abs()+(y-7).abs();let color=if d>7||x+y<5||x+y>25{[0,0,0,0]}
        else if (x+y)%4==0{[70,176,166,255]}else if d<4{[31,104,107,255]}else{[15,48,59,255]};rgba.extend(color);
    }}
    crate::texpack::Image{width:16,height:16,rgba}
}
pub(crate) fn pack_pages(frames:&[crate::texpack::Image])->Option<[crate::texpack::Image;4]>{
    if frames.len()!=32||frames.iter().any(|im|im.width!=16||im.height!=16||im.rgba.len()!=1024){return None;}
    let mut pages=std::array::from_fn(|_|crate::texpack::Image{width:64,height:64,rgba:vec![0;64*64*4]});
    for (f,im) in frames.iter().enumerate(){
        let (tile,x,y)=frame_cell(f as u8);let page=&mut pages[usize::from(tile-compass_tile(0))];
        for dy in 0..20u32{for dx in 0..20u32{
            let px=im.pixel((dx as i32-2).clamp(0,15)as u32,(dy as i32-2).clamp(0,15)as u32);
            let i=((y+dy-2)*64+x+dx-2)as usize*4;page.rgba[i..i+4].copy_from_slice(&px);
        }}
    }Some(pages)
}
pub(crate) fn append_fallback(out:&mut Vec<u8>){
    let frames=(0..32).map(fallback_frame).collect::<Vec<_>>();
    for page in pack_pages(&frames).unwrap(){out.extend(page.rgba);}
    out.extend(fallback_echo().scaled_nearest(64,64).rgba);
}
pub(crate) fn hud_sprite(frame:u8)->&'static crate::texpack::HudSpriteMesh{
    static FRAMES:std::sync::OnceLock<[crate::texpack::HudSpriteMesh;32]>=std::sync::OnceLock::new();
    &FRAMES.get_or_init(||std::array::from_fn(|i|crate::texpack::HudSpriteMesh::bake(&fallback_frame(i as u8))))[frame.min(31)as usize]
}
pub(crate) fn echo_hud_sprite()->&'static crate::texpack::HudSpriteMesh{
    static ECHO:std::sync::OnceLock<crate::texpack::HudSpriteMesh>=std::sync::OnceLock::new();
    ECHO.get_or_init(||crate::texpack::HudSpriteMesh::bake(&fallback_echo()))
}
#[test]
fn recovery_common_items_atlas_frames_native_fallback(){
    let frames=(0..32).map(fallback_frame).collect::<Vec<_>>();
    let pages=pack_pages(&frames).unwrap();
    assert_eq!(pages.len(),4);
    for f in 0..32u8{
        let(tile,x,y)=frame_cell(f);let page=&pages[(tile-compass_tile(0))as usize];
        for dy in 0..20{for dx in 0..20{
            assert_eq!(page.pixel(x+dx-2,y+dy-2),frames[f as usize].pixel((dx as i32-2).clamp(0,15)as u32,(dy as i32-2).clamp(0,15)as u32));
        }}
        assert_ne!(frames[f as usize],frames[((f+8)%32)as usize]);
    }
    let atlas=crate::texture::generate_atlas();assert_eq!(atlas.len(),(crate::texture::atlas_layers()*64*64*4)as usize);
    let start=compass_tile(0)as usize*64*64*4;
    assert_eq!(compass_tile(0)as u32,crate::texture::ATLAS_LAYERS+crate::texture::qa_atlas_extra());
    for(i,page)in pages.iter().enumerate(){let n=64*64*4;assert_eq!(&atlas[start+i*n..start+(i+1)*n],page.rgba.as_slice());}
    assert!(echo_tile()>compass_tile(31));
    println!("RECOVERY_COMMON_ATLAS_OK frames=32 pages=4 echo=1 exact_gutters=12800 appended_layers=5 fallback=1");
}
