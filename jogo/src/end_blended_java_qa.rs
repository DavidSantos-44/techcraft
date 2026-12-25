//! Rust candidate of Java 1.21.1 old blended noise used by the End.
//! Scalar Perlin octaves confirmed against the direct official Java
//! numeric oracle. No external noise library or game code linked.
use crate::end_city_region_qa::Java48;
use crate::end_island_java_qa::EndIslandDensity;

fn next_double(r:&mut Java48)->f64{
    let hi=u64::from(r.bits(26));let lo=u64::from(r.bits(27));
    ((hi<<27)+lo)as f64/9_007_199_254_740_992.
}
fn lerp(t:f64,a:f64,b:f64)->f64{a+t*(b-a)}
fn smooth(t:f64)->f64{t*t*t*(t*(t*6.-15.)+10.)}
fn grad(hash:i32,x:f64,y:f64,z:f64)->f64{
    const V:[[f64;3];16]=[[1.,1.,0.],[-1.,1.,0.],[1.,-1.,0.],[-1.,-1.,0.],
        [1.,0.,1.],[-1.,0.,1.],[1.,0.,-1.],[-1.,0.,-1.],[0.,1.,1.],[0.,-1.,1.],
        [0.,1.,-1.],[0.,-1.,-1.],[1.,1.,0.],[0.,-1.,1.],[-1.,1.,0.],[0.,-1.,-1.]];
    let [a,b,c]=V[(hash&15)as usize];a*x+b*y+c*z
}
struct Improved{origin:[f64;3],permutation:[u8;256]}
impl Improved{
    fn new(r:&mut Java48)->Self{
        let origin=std::array::from_fn(|_|next_double(r)*256.);
        let mut permutation=std::array::from_fn(|i|i as u8);
        for i in 0..256{let j=i+r.bounded((256-i)as u32).unwrap()as usize;permutation.swap(i,j);}
        Self{origin,permutation}
    }
    fn p(&self,n:i32)->i32{self.permutation[(n&255)as usize]as i32}
    fn sample(&self,x:f64,y:f64,z:f64,smear:f64,max_y:f64)->f64{
        let (x,y,z)=(x+self.origin[0],y+self.origin[1],z+self.origin[2]);
        let (ix,iy,iz)=(x.floor()as i32,y.floor()as i32,z.floor()as i32);
        let (u,v,w)=(x-f64::from(ix),y-f64::from(iy),z-f64::from(iz));
        let smear_y=if smear==0.{0.}else{
            let limit=if max_y>=0.&&max_y<v{max_y}else{v};
            (limit/smear+f64::from(1.0e-7f32)).floor()*smear
        };
        let q=v-smear_y;
        let a=self.p(ix);let b=self.p(ix+1);
        let aa=self.p(a+iy);let ab=self.p(a+iy+1);let ba=self.p(b+iy);let bb=self.p(b+iy+1);
        let f000=grad(self.p(aa+iz),u,q,w);let f100=grad(self.p(ba+iz),u-1.,q,w);
        let f010=grad(self.p(ab+iz),u,q-1.,w);let f110=grad(self.p(bb+iz),u-1.,q-1.,w);
        let f001=grad(self.p(aa+iz+1),u,q,w-1.);let f101=grad(self.p(ba+iz+1),u-1.,q,w-1.);
        let f011=grad(self.p(ab+iz+1),u,q-1.,w-1.);let f111=grad(self.p(bb+iz+1),u-1.,q-1.,w-1.);
        let (sx,sy,sz)=(smooth(u),smooth(v),smooth(w));
        lerp(sz,lerp(sy,lerp(sx,f000,f100),lerp(sx,f010,f110)),
            lerp(sy,lerp(sx,f001,f101),lerp(sx,f011,f111)))
    }
}
fn wrap(v:f64)->f64{v-(v/33_554_432.+0.5).floor()*33_554_432.}
pub(crate) struct EndBlendedNoise{lower:[Improved;16],upper:[Improved;16],selector:[Improved;8]}
impl EndBlendedNoise{
    pub(crate) fn new(seed:u64)->Self{
        let mut random=Java48::new(seed);
        // Legacy contiguous octave sets: octave zero is created first,
        // then increasingly negative octaves. Three sets share the RNG.
        Self{lower:std::array::from_fn(|_|Improved::new(&mut random)),
            upper:std::array::from_fn(|_|Improved::new(&mut random)),
            selector:std::array::from_fn(|_|Improved::new(&mut random))}
    }
    pub(crate) fn sample(&self,x:i32,y:i32,z:i32)->f64{
        // End old-blended scale/factors from the official noise settings.
        let k=684.412*0.25;
        let (x,y,z)=(f64::from(x)*k,f64::from(y)*k,f64::from(z)*k);
        let (a,b,c)=(x/80.,y/160.,z/80.);
        let smear=k*4.;let selection_smear=smear/160.;
        let mut s=1.;let mut blend=0.;
        for p in &self.selector{
            blend+=p.sample(wrap(a*s),wrap(b*s),wrap(c*s),selection_smear*s,b*s)/s;
            s/=2.;
        }
        let alpha=(blend/10.+1.)/2.;
        let mut min=0.;let mut max=0.;let mut s=1.;
        for (a,b) in self.lower.iter().zip(self.upper.iter()){
            let (u,v,w)=(wrap(x*s),wrap(y*s),wrap(z*s));let smear=smear*s;let y_bound=y*s;
            if alpha<1.{min+=a.sample(u,v,w,smear,y_bound)/s;}
            if alpha>0.{max+=b.sample(u,v,w,smear,y_bound)/s;}
            s/=2.;
        }
        let min=min/512.;let max=max/512.;
        (if alpha<0.{min}else if alpha>1.{max}else{lerp(alpha,min,max)})/128.
    }
}
/// Reference scalar terrain candidate from the same End density graph.
/// Java height range is [0,128); this does not yet alter TechCraft's
/// existing vertical coordinate system or central arena.
pub(crate) struct EndTerrainDensity{islands:EndIslandDensity,blended:EndBlendedNoise}
impl EndTerrainDensity{
    pub(crate) fn new(seed:u64)->Self{Self{islands:EndIslandDensity::new(seed),blended:EndBlendedNoise::new(seed)}}
    pub(crate) fn biome(&self,x:i32,z:i32)->crate::end_island_java_qa::EndBiome{self.islands.biome(x.div_euclid(4),z.div_euclid(4))}
    pub(crate) fn top(&self,x:i32,z:i32)->i32{self.column(x,z).iter().rposition(|&v|v).map_or(-1,|i|i as i32)}
    fn corner(&self,x:i32,y:i32,z:i32,island:f64)->f64{
        let cheese=island+self.blended.sample(x,y,z);
        let top=lerp(((f64::from(y)-56.)/256.).clamp(0.,1.),1.,0.);
        let adjusted=-23.4375+top*(23.4375+cheese);
        let bottom=lerp(((f64::from(y)-4.)/28.).clamp(0.,1.),0.,1.);
        -0.234375+bottom*(0.234375+adjusted)
    }
    pub(crate) fn column(&self,x:i32,z:i32)->[bool;128]{
        let (cx,cz)=(x.div_euclid(8)*8,z.div_euclid(8)*8);
        let (dx,dz)=(f64::from(x-cx)/8.,f64::from(z-cz)/8.);
        // four horizontal corners, thirty-three vertical cell edges.
        let mut nodes=[[0.;4];33];
        let erosion=[self.islands.sample(cx,cz),self.islands.sample(cx+8,cz),self.islands.sample(cx,cz+8),self.islands.sample(cx+8,cz+8)];
        for y in 0..=32{let h=y as i32*4;
            nodes[y]=[self.corner(cx,h,cz,erosion[0]),self.corner(cx+8,h,cz,erosion[1]),self.corner(cx,h,cz+8,erosion[2]),self.corner(cx+8,h,cz+8,erosion[3])];
        }
        std::array::from_fn(|y|{
            let l=y/4;let t=(y%4)as f64/4.;
            let lower=lerp(dx,lerp(t,nodes[l][0],nodes[l+1][0]),lerp(t,nodes[l][1],nodes[l+1][1]));
            let upper=lerp(dx,lerp(t,nodes[l][2],nodes[l+1][2]),lerp(t,nodes[l][3],nodes[l+1][3]));
            // Squeeze(0.64*density) preserves the strict-positive sign.
            lerp(dz,lower,upper)>0.
        })
    }
    /// Shared cell lattice at 8×4×8. The raw density graph is sampled
    /// at 3×33×3 edges for a chunk; all 32,768 block occupancy decisions
    /// use exactly the same Y→X→Z interpolation order as the column path.
    pub(crate) fn chunk_mask(&self,at:crate::chunk::ChunkPos)->Option<EndChunkMask>{
        let max=crate::dimension::WORLD_LIMIT/16;
        if !(-max..=max).contains(&at.x)||!(-max..=max).contains(&at.z){return None;}
        let (ox,oz)=at.origin();
        let erosion:[[f64;3];3]=std::array::from_fn(|z|std::array::from_fn(|x|self.islands.sample(ox+x as i32*8,oz+z as i32*8)));
        let nodes:[[[f64;3];3];33]=std::array::from_fn(|y|std::array::from_fn(|z|std::array::from_fn(|x|
            self.corner(ox+x as i32*8,y as i32*4,oz+z as i32*8,erosion[z][x]))));
        let mut out=EndChunkMask([0;512]);
        for y in 0..128{
            let (cy,dy)=(y/4,(y%4)as f64/4.);
            // Interpolate vertical once for the nine horizontal corners.
            let plane:[[f64;3];3]=std::array::from_fn(|z|std::array::from_fn(|x|lerp(dy,nodes[cy][z][x],nodes[cy+1][z][x])));
            for x in 0..16{
                let (cx,dx)=(x/8,(x%8)as f64/8.);
                let row:[f64;3]=std::array::from_fn(|z|lerp(dx,plane[z][cx],plane[z][cx+1]));
                for z in 0..16{
                    let (cz,dz)=(z/8,(z%8)as f64/8.);
                    if lerp(dz,row[cz],row[cz+1])>0.{out.set(x,y,z);}
                }
            }
        }
        Some(out)
    }
}
#[derive(Debug,PartialEq,Eq)]
pub(crate) struct EndChunkMask([u64;512]);
impl EndChunkMask{
    fn index(x:usize,y:usize,z:usize)->usize{(y*16+z)*16+x}
    fn set(&mut self,x:usize,y:usize,z:usize){let i=Self::index(x,y,z);self.0[i/64]|=1<<(i%64);}
    pub(crate) fn solid(&self,x:usize,y:usize,z:usize)->bool{
        if x>=16||z>=16||y>=128{return false;}let i=Self::index(x,y,z);self.0[i/64]&(1<<(i%64))!=0
    }
    pub(crate) fn size_bytes(&self)->usize{std::mem::size_of::<Self>()}
}
#[test]
fn end_java1211_blended_column_digest_matrix(){
    use std::fmt::Write as _;
    let blend_coords=[-999999,-32008,-1025,-17,-1,0,15,1008,16008,999999];let ys=[0,1,4,31,32,56,64,127];
    let column_coords=[-32008,-16008,-1025,-1008,-17,-1,0,15,16,1008,1025,16008,32008];
    let (mut count,mut cols,mut solid,mut blocks)=(0,0,0,0);
    for row in include_str!("../qa/end-region/java1211-blended-column-digests.txt").lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),4);
        let seed=v[1].parse::<u64>().unwrap();let n=v[2].parse::<usize>().unwrap();
        let mut canonical=String::new();
        match v[0]{
            "B"=>{let noise=EndBlendedNoise::new(seed);assert_eq!(n,800);
                for x in blend_coords{for z in blend_coords{for y in ys{
                    let value=noise.sample(x,y,z).to_bits();writeln!(&mut canonical,"{seed} {x} {y} {z} {value:016x}").unwrap();count+=1;
                }}}},
            "C"=>{let noise=EndTerrainDensity::new(seed);assert_eq!(n,169);
                for x in column_coords{for z in column_coords{
                    let a=noise.column(x,z);let bits=a.iter().map(|&v|if v{'1'}else{'0'}).collect::<String>();
                    let bottom=a.iter().position(|&v|v).map_or(-999,|i|i as i32);
                    let top=a.iter().rposition(|&v|v).map_or(-999,|i|i as i32);
                    let b=a.iter().filter(|&&v|v).count();solid+=usize::from(b>0);blocks+=b;cols+=1;
                    writeln!(&mut canonical,"{seed} {x} {z} 0 128 {bottom} {top} {b} {bits}").unwrap();
                }}},
            _=>panic!("bad oracle type")
        }
        assert_eq!(crate::updater::sha256_hex(canonical.as_bytes()),v[3],"seed {seed} type {}",v[0]);
    }
    assert_eq!((count,cols,solid,blocks),(3200,676,296,11845));
    println!("END_TERRAIN_JAVA1211_DIGEST_OK blended={count} columns={cols} solid={solid} void={} blocks={blocks} exact_java_base_occupancy=1 no_assets=1",cols-solid);
}
#[test]
fn end_java1211_chunk_lattice_exact_scalar(){
    use crate::chunk::ChunkPos;
    let mut chunks=0;let mut columns=0;let mut occupied=0;
    for seed in [0,42,u64::MAX]{
        let noise=EndTerrainDensity::new(seed);
        for at in [ChunkPos::new(0,0),ChunkPos::new(-1,-1),ChunkPos::new(64,-64),ChunkPos::new(-1000,1000)]{
            let (ox,oz)=at.origin();
            let mask=noise.chunk_mask(at).unwrap();assert_eq!(mask.size_bytes(),4096);
            for x in 0..16{for z in 0..16{
                let raw=noise.column(ox+x as i32,oz+z as i32);
                for y in 0..128{assert_eq!(mask.solid(x,y,z),raw[y]);occupied+=usize::from(raw[y]);}columns+=1;
            }}chunks+=1;
        }
        assert!(noise.chunk_mask(ChunkPos::new(i32::MAX,0)).is_none());
    }
    assert!(occupied>0);
    println!("END_TERRAIN_JAVA1211_LATTICE_OK chunks={chunks} columns={columns} cells={} scalar_noise_nodes={} lattice_noise_nodes={} occupancy_exact=1 mask_bytes=4096",columns*128,columns*132,chunks*297);
}
#[test]
#[ignore="requires fresh official Java 1.21.1 blended noise numeric oracle"]
fn end_blended_java1211_reference(){
    let data=std::fs::read_to_string(std::env::var_os("TECHCRAFT_TEST_END_BLENDED_ORACLE").unwrap()).unwrap();
    let mut noise=None;let(mut current,mut count)=(0,0);
    for row in data.lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),5);
        let seed=v[0].parse::<u64>().unwrap();let (x,y,z)=(v[1].parse().unwrap(),v[2].parse().unwrap(),v[3].parse().unwrap());
        if noise.is_none()||current!=seed{current=seed;noise=Some(EndBlendedNoise::new(seed));}
        let actual=noise.as_ref().unwrap().sample(x,y,z).to_bits();
        assert_eq!(actual,u64::from_str_radix(v[4],16).unwrap(),"seed {seed} {x} {y} {z}");count+=1;
    }
    assert_eq!(count,3200);
    println!("END_BLENDED_JAVA1211_REFERENCE_OK values={count} exact_bits=1 old_legacy_octaves=40");
}
#[test]
#[ignore="requires fresh direct official Java base column numeric oracle"]
fn end_column_java1211_reference(){
    let data=std::fs::read_to_string(std::env::var_os("TECHCRAFT_TEST_END_COLUMN_ORACLE").unwrap()).unwrap();
    let mut noise=None;let(mut current,mut count,mut solid,mut blocks)=(0,0,0,0);
    for row in data.lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),9);
        let seed=v[0].parse::<u64>().unwrap();let (x,z)=(v[1].parse().unwrap(),v[2].parse().unwrap());
        assert_eq!((v[3],v[4]),("0","128"));
        if noise.is_none()||current!=seed{current=seed;noise=Some(EndTerrainDensity::new(seed));}
        let a=noise.as_ref().unwrap().column(x,z);
        let bits=a.iter().map(|&v|if v{'1'}else{'0'}).collect::<String>();
        assert_eq!(bits,v[8],"seed {seed} {x} {z}");count+=1;let n=a.iter().filter(|&&v|v).count();solid+=usize::from(n>0);blocks+=n;
    }
    assert_eq!((count,solid,blocks),(676,296,11845));
    println!("END_COLUMN_JAVA1211_REFERENCE_OK columns={count} solid={solid} void={} blocks={blocks} exact_occupancy=1 java_height=128",count-solid);
}
