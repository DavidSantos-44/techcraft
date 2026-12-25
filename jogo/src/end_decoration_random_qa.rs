//! Independently verified Java 1.21.1 decoration RNG and fuzzy biome zoom.
use crate::math::IVec3;
// Xoroshiro128++ (public algorithm) with independently verified worldgen
// bit projection and the Java signed-half nextLong contract.
pub(crate) struct DecorationRandom{lo:u64,hi:u64}
fn mix(mut n:u64)->u64{
    n=(n^(n>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n=(n^(n>>27)).wrapping_mul(0x94d049bb133111eb);
    n^(n>>31)
}
impl DecorationRandom{
    pub(crate) fn new(seed:u64)->Self{
        let base=seed^0x6a09e667f3bcc909;
        Self{lo:mix(base),hi:mix(base.wrapping_add(0x9e3779b97f4a7c15))}
    }
    fn bits(&mut self,n:u32)->u32{
        let lo=self.lo;let hi=self.hi;
        let result=lo.wrapping_add(hi).rotate_left(17).wrapping_add(lo);
        let diff=lo^hi;
        self.lo=lo.rotate_left(49)^diff^(diff<<21);self.hi=diff.rotate_left(28);
        (result>>(64-n))as u32
    }
    pub(crate) fn next_float(&mut self)->f32{self.bits(24)as f32/16_777_216.0}
    fn next_long(&mut self)->u64{
        let hi=self.bits(32)as i32 as i64;
        let lo=self.bits(32)as i32 as i64;
        (hi<<32).wrapping_add(lo)as u64
    }
    pub(crate) fn bounded(&mut self,n:u32)->Option<u32>{
        if n==0||n>i32::MAX as u32{return None;}
        if n.is_power_of_two(){return Some(((u64::from(n)*u64::from(self.bits(31)))>>31)as u32);}
        loop{let x=self.bits(31);let y=x%n;if x-y<=i32::MAX as u32-(n-1){return Some(y);}}
    }
    pub(crate) fn feature(world:u64,x:i32,z:i32,step:u32,index:u32)->(u64,Self){
        let mut src=Self::new(world);
        let a=src.next_long()|1;let b=src.next_long()|1;
        let dec=(x as i64 as u64).wrapping_mul(a).wrapping_add((z as i64 as u64).wrapping_mul(b))^world;
        (dec,Self::new(dec.wrapping_add(u64::from(step).wrapping_mul(10_000)).wrapping_add(u64::from(index))))
    }
}
// Placement's biome filter queries the fuzzy block-position biome, not
// the unjittered quart sampler. In the End only the selected X/Z matter,
// but Y changes which corner wins and therefore must be preserved.
pub(crate) fn zoom_seed(base:u64)->u64{
    let mut h=crate::updater::Sha256::new();h.update(&base.to_le_bytes());
    u64::from_le_bytes(h.finalize()[..8].try_into().unwrap())
}
fn zoom_step(seed:u64,salt:u64)->u64{
    seed.wrapping_mul(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)).wrapping_add(salt)
}
fn fiddle(s:u64)->f64{(f64::from(((s>>24)&1023)as u16)/1024.0-0.5)*0.9}
pub(crate) fn zoom_quart(seed:u64,at:IVec3)->Option<IVec3>{
    let x=at.x.checked_sub(2)?;let y=at.y.checked_sub(2)?;let z=at.z.checked_sub(2)?;
    let (qx,qy,qz)=(x.div_euclid(4),y.div_euclid(4),z.div_euclid(4));
    let(fx,fy,fz)=(f64::from(x.rem_euclid(4))/4.,f64::from(y.rem_euclid(4))/4.,f64::from(z.rem_euclid(4))/4.);
    let mut best=(f64::INFINITY,IVec3::default());
    for i in 0..8{
        let (a,b,c)=(i32::from(i&4!=0),i32::from(i&2!=0),i32::from(i&1!=0));
        let p=IVec3::new(qx+a,qy+b,qz+c);
        let mut r=seed;
        for salt in [p.x,p.y,p.z,p.x,p.y,p.z]{r=zoom_step(r,salt as i64 as u64);}
        let dx=fx-f64::from(a)+fiddle(r);r=zoom_step(r,seed);
        let dy=fy-f64::from(b)+fiddle(r);r=zoom_step(r,seed);
        let dz=fz-f64::from(c)+fiddle(r);
        let d=dz*dz+dy*dy+dx*dx;
        if d<best.0{best=(d,p);}
    }
    Some(best.1)
}
