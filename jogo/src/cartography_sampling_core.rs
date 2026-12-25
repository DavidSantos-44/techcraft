//! Source-verified numeric map sampling contract (Java 1.21.1). This
//! does not resolve MapColor from blocks, query chunks, emit a raster,
//! implement decoration/tracker clocks, or claim visual map parity.
use crate::cartography_core::{MapSpec, SIDE, MAX_SCALE};
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
#[repr(u8)]
pub enum MapShade{Low=0,Normal=1,High=2,Lowest=3}
impl MapShade{
    pub fn multiplier(self)->u8{match self{Self::Low=>180,Self::Normal=>220,Self::High=>255,Self::Lowest=>135}}
    pub fn pack(self,base_color_id:u8)->Option<u8>{(base_color_id<64).then(||(base_color_id<<2)|(self as u8))}
}
fn factor(scale:u8)->Option<i32>{if scale<=MAX_SCALE{Some(1i32<<scale)}else{None}}
fn floor_coordinate(x:f64)->Option<i32>{let f=x.floor();if !f.is_finite()||f<i32::MIN as f64||f>i32::MAX as f64{return None;}Some(f as i32)}
/// Java first floors the relative coordinate, then performs truncating
/// *signed integer division*. Negative values cannot use floor division.
pub fn pixel_cursor(spec:MapSpec,x:f64,z:f64)->Option<(i32,i32)>{
    let scale=factor(spec.scale)?;
    let px=(floor_coordinate(x-f64::from(spec.center_x))?/scale).checked_add(64)?;
    let pz=(floor_coordinate(z-f64::from(spec.center_z))?/scale).checked_add(64)?;
    Some((px,pz))
}
/// Lower world cell of a pixel. Z=-1 is for the previous-height sample
/// only and is never a write coordinate; the caller must not generate chunks.
pub fn sample_origin(spec:MapSpec,x:i32,z:i32)->Option<(i32,i32)>{
    if !(0..SIDE as i32).contains(&x)||!(-1..SIDE as i32).contains(&z){return None;}
    let f=factor(spec.scale)?;let i64f=i64::from(f);
    let sx=(i64::from(spec.center_x/f)+i64::from(x)-64)*i64f;
    let sz=(i64::from(spec.center_z/f)+i64::from(z)-64)*i64f;
    Some((i32::try_from(sx).ok()?,i32::try_from(sz).ok()?))
}
pub fn update_radius(scale:u8,has_ceiling:bool)->Option<i32>{let r=128/factor(scale)?;Some(if has_ceiling{r/2}else{r})}
/// Strict radius and checkered outer two-pixel annulus, on writeable pixels.
pub fn pixel_write_admitted(x:i32,z:i32,cursor_x:i32,cursor_z:i32,radius:i32)->bool{
    if !(0..SIDE as i32).contains(&x)||!(0..SIDE as i32).contains(&z)||!(2..=128).contains(&radius){return false;}
    let dx=i64::from(x)-i64::from(cursor_x);let dz=i64::from(z)-i64::from(cursor_z);
    // Reject distant deltas before squaring: no overflow from invalid origins.
    if dx.abs()>=i64::from(radius)||dz.abs()>=i64::from(radius){return false;}
    let dist=dx*dx+dz*dz;let r=i64::from(radius);let inner=r-2;
    dist<r*r&&(dist<=inner*inner||(x+z)&1==1)
}
/// Exact numeric water-shading transform for an already-resolved average
/// integer fluid depth; palette and depth measurement are separate concerns.
pub fn water_shade(average_depth:u32,x:i32,z:i32)->Option<MapShade>{
    if !(0..SIDE as i32).contains(&x)||!(0..SIDE as i32).contains(&z){return None;}
    let parity=f64::from((x+z)&1);
    let v=f64::from(average_depth)*0.1+parity*0.2;
    Some(if v<0.5 {MapShade::High}else if v>0.9{MapShade::Low}else{MapShade::Normal})
}
/// Difference in resolved average heights with checkerboard perturbation.
/// Invalid/nonfinite input is refused; no palette lookup is attempted.
pub fn terrain_shade(average:f64,previous_row:f64,scale:u8,x:i32,z:i32)->Option<MapShade>{
    if !(0..SIDE as i32).contains(&x)||!(0..SIDE as i32).contains(&z)||!average.is_finite()||!previous_row.is_finite(){return None;}
    let f=factor(scale)?;let parity=f64::from((x+z)&1);
    let v=(average-previous_row)*4./f64::from(f+4)+(parity-0.5)*0.4;
    if !v.is_finite(){return None;}
    Some(if v>0.6{MapShade::High}else if v< -0.6{MapShade::Low}else{MapShade::Normal})
}
#[cfg(test)]
mod tests{
 use super::*;use crate::dimension::Dimension;
 #[test]
 fn cartography_sampling_coordinate_order_radius_and_packing(){
    let spec=MapSpec::from_position(0.,0.,Dimension::Overworld,2).unwrap();
    let cx=f64::from(spec.center_x);let cz=f64::from(spec.center_z);
    for (delta,px) in [(-4.1,63),(-4.,63),(-3.,64),(-0.1,64),(0.,64),(3.99,64),(4.,65)]{assert_eq!(pixel_cursor(spec,cx+delta,cz),Some((px,64)));}
    assert_eq!(pixel_cursor(spec,f64::NAN,cz),None);
    assert_eq!(sample_origin(spec,64,64),Some((spec.center_x,spec.center_z)));
    assert_eq!(sample_origin(spec,0,-1),Some((spec.center_x-256,spec.center_z-260)));
    assert_eq!(sample_origin(spec,127,127),Some((spec.center_x+252,spec.center_z+252)));
    assert_eq!(sample_origin(spec,128,0),None);assert_eq!(sample_origin(spec,0,-2),None);
    for scale in 0..=4{assert_eq!(update_radius(scale,false),Some(128>>scale));assert_eq!(update_radius(scale,true),Some(64>>scale));}
    assert!(pixel_write_admitted(64,64,64,64,8));assert!(pixel_write_admitted(70,64,64,64,8));
    assert!(pixel_write_admitted(71,64,64,64,8));assert!(!pixel_write_admitted(70,66,64,64,8));
    assert!(!pixel_write_admitted(72,64,64,64,8));assert!(!pixel_write_admitted(0,0,i32::MIN,i32::MAX,128));assert!(!pixel_write_admitted(64,-1,64,64,8));
    assert_eq!([MapShade::Low.multiplier(),MapShade::Normal.multiplier(),MapShade::High.multiplier(),MapShade::Lowest.multiplier()],[180,220,255,135]);
    for id in 0..64{for shade in [MapShade::Low,MapShade::Normal,MapShade::High,MapShade::Lowest]{assert_eq!(shade.pack(id),Some(id*4+shade as u8));}}assert_eq!(MapShade::High.pack(64),None);
    println!("CARTOGRAPHY_SAMPLING_COORD_OK negative_trunc=7 sample_bounds=1 radii=10 annulus=1 packed=256");
 }
 #[test]
 fn cartography_sampling_numeric_shades(){
    assert_eq!(water_shade(4,0,0),Some(MapShade::High));assert_eq!(water_shade(5,0,0),Some(MapShade::Normal));
    assert_eq!(water_shade(9,0,0),Some(MapShade::Normal));assert_eq!(water_shade(10,0,0),Some(MapShade::Low));
    assert_eq!(water_shade(4,1,0),Some(MapShade::Normal));assert_eq!(water_shade(10,1,0),Some(MapShade::Low));
    assert_eq!(terrain_shade(100.,100.,0,0,0),Some(MapShade::Normal));assert_eq!(terrain_shade(100.,100.,0,1,0),Some(MapShade::Normal));
    assert_eq!(terrain_shade(103.,100.,0,0,0),Some(MapShade::High));assert_eq!(terrain_shade(97.,100.,0,1,0),Some(MapShade::Low));
    assert_eq!(terrain_shade(103.,100.,4,0,0),Some(MapShade::Normal));
    assert_eq!(terrain_shade(f64::NAN,0.,0,0,0),None);assert_eq!(terrain_shade(0.,0.,5,0,0),None);
    assert_eq!(water_shade(4,128,0),None);assert_eq!(terrain_shade(0.,0.,0,-1,0),None);
    println!("CARTOGRAPHY_SAMPLING_SHADE_OK water=6 terrain=5 refused=4 no_palette=1");
 }
}
