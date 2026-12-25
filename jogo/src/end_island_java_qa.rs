//! Scalar End island density candidate, tested directly against the
//! official Java 1.21.1 density function. This is one noise input, not a
//! full biome/terrain replacement. All math/RNG are implemented in Rust.
//! No original class or material is embedded.
use crate::end_city_region_qa::Java48;
use std::collections::BTreeMap;

struct Simplex2 { permutation:[u8;256] }
impl Simplex2{
    fn new(seed:u64)->Self{
        let mut random=Java48::new(seed);
        // Exact state advancement prior to constructing the End sampler.
        for _ in 0..17292 {random.bits(32);}
        // The three origin doubles are drawn even though this particular
        // 2D sample reads absolute coordinates rather than the offsets.
        for _ in 0..3{random.bits(26);random.bits(27);}
        let mut permutation=std::array::from_fn(|i|i as u8);
        for i in 0..256{
            let j=i+random.bounded((256-i)as u32).unwrap()as usize;
            permutation.swap(i,j);
        }
        Self{permutation}
    }
    fn perm(&self,i:i32)->i32{self.permutation[(i&255)as usize]as i32}
    fn contribution(gradient:i32,x:f64,z:f64)->f64{
        const VECTORS:[(f64,f64);12]=[(1.,1.),(-1.,1.),(1.,-1.),(-1.,-1.),(1.,0.),(-1.,0.),
            (1.,0.),(-1.,0.),(0.,1.),(0.,-1.),(0.,1.),(0.,-1.)];
        let t=0.5-x*x-z*z;
        if t<0.{return 0.;}
        let t=t*t;let (u,v)=VECTORS[gradient as usize];
        t*t*(u*x+v*z)
    }
    fn sample(&self,x:f64,z:f64)->f64{
        let sqrt3=3.0f64.sqrt();
        let f=0.5*(sqrt3-1.);let g=(3.-sqrt3)/6.;
        let skew=(x+z)*f;
        let i=(x+skew).floor()as i32;let j=(z+skew).floor()as i32;
        let unskew=f64::from(i.wrapping_add(j))*g;
        let u=x-(f64::from(i)-unskew);let v=z-(f64::from(j)-unskew);
        let (a,b)=if u>v{(1,0)}else{(0,1)};
        let (u1,v1)=(u-f64::from(a)+g,v-f64::from(b)+g);
        let (u2,v2)=(u-1.+2.*g,v-1.+2.*g);
        let (i,j)=(i&255,j&255);
        let ga=self.perm(i+self.perm(j))%12;
        let gb=self.perm(i+a+self.perm(j+b))%12;
        let gc=self.perm(i+1+self.perm(j+1))%12;
        70.*(Self::contribution(ga,u,v)+Self::contribution(gb,u1,v1)+Self::contribution(gc,u2,v2))
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum EndBiome{Central,Highlands,Midlands,Small,Barrens}
impl EndBiome{fn name(self)->&'static str{match self{Self::Central=>"central",Self::Highlands=>"highlands",Self::Midlands=>"midlands",Self::Small=>"small",Self::Barrens=>"barrens"}}}
pub(crate) struct EndIslandDensity{noise:Simplex2}
impl EndIslandDensity{
    pub(crate) fn new(base_seed:u64)->Self{Self{noise:Simplex2::new(base_seed)}}
    fn height(&self,x:i32,z:i32)->f32{
        let cx=x/2;let cz=z/2;let ox=x%2;let oz=z%2;
        let square=x.wrapping_mul(x).wrapping_add(z.wrapping_mul(z))as f32;
        let mut height=(100.-(f64::from(square).sqrt()as f32)*8.).clamp(-100.,80.);
        // Every later candidate is clamped to <=80; Java NaN propagates.
        // Avoid all 625 neighbors for these already-terminal values.
        if height.is_nan()||height==80.{return height;}
        for dz in -12i32..=12{for dx in -12i32..=12{
            let (a,b)=(i64::from(cx+dx),i64::from(cz+dz));
            if a*a+b*b<=4096||self.noise.sample(a as f64,b as f64)>=f64::from(-0.9f32){continue;}
            let s=((a as f32).abs()*3439.+(b as f32).abs()*147.)%13.+9.;
            let (u,v)=((ox-2*dx)as f32,(oz-2*dz)as f32);
            let r=(100.-(f64::from(u*u+v*v).sqrt()as f32)*s).clamp(-100.,80.);
            // Java Math.max propagates NaN, unlike Rust f32::max.
            if height.is_nan()||r.is_nan(){return f32::NAN;}
            if height==0.&&r==0.{height=f32::from_bits(height.to_bits()&r.to_bits());}
            else{height=height.max(r);}
            if height==80.{return height;}
        }}
        height
    }
    pub(crate) fn sample(&self,x:i32,z:i32)->f64{(f64::from(self.height(x/8,z/8))-8.)/128.}
    /// Java End biome sampler takes quart coordinates, then samples
    /// erosion at the corresponding section center. NaN falls to
    /// barrens (all ordered comparisons are false).
    pub(crate) fn biome(&self,quart_x:i32,quart_z:i32)->EndBiome{
        let (cx,cz)=(quart_x.div_euclid(4),quart_z.div_euclid(4));
        if i64::from(cx)*i64::from(cx)+i64::from(cz)*i64::from(cz)<=4096{return EndBiome::Central;}
        let density=self.sample(cx.wrapping_mul(16).wrapping_add(8),cz.wrapping_mul(16).wrapping_add(8));
        if density>0.25{EndBiome::Highlands}
        else if density>= -0.0625{EndBiome::Midlands}
        else if density< -0.21875{EndBiome::Small}
        else{EndBiome::Barrens}
    }
    /// Exact integer division grouping within a single chunk, including
    /// truncation toward zero for negative blocks. No shared cache or
    /// cross-seed state. At most nine expensive evaluations for 256 cells.
    fn chunk_samples(&self,x:i32,z:i32)->([f64;256],usize){
        let mut memo=BTreeMap::new();let mut result=[0.;256];
        for dz in 0..16{for dx in 0..16{
            let k=((x+dx)/8,(z+dz)/8);
            result[(dz*16+dx)as usize]=*memo.entry(k).or_insert_with(||(f64::from(self.height(k.0,k.1))-8.)/128.);
        }}
        (result,memo.len())
    }
}
fn java_bits(v:f64)->u64{if v.is_nan(){0x7ff8_0000_0000_0000}else{v.to_bits()}}
#[test]
fn end_island_biome_java1211_digest_matrix(){
    use std::fmt::Write as _;
    let density_coords=[-999999,-100001,-16009,-16000,-1025,-1024,-1008,-1000,-17,-16,-9,-8,-1,0,1,7,8,9,16,17,999,1000,1008,1024,1025,16000,16009,100001,999999];
    let biome_coords=[-249999,-25001,-4001,-4000,-258,-257,-256,-255,-5,-4,-3,-2,-1,0,1,2,3,4,5,255,256,257,258,4000,4001,25001,249999];
    let mut density_count=0;let mut nan_count=0;let mut biome_count=0;let mut distribution=BTreeMap::new();
    for row in include_str!("../qa/end-region/java1211-island-biome-digests.txt").lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),4);
        let seed=v[1].parse::<u64>().unwrap();let n=v[2].parse::<usize>().unwrap();
        let sampler=EndIslandDensity::new(seed);let mut canonical=String::new();
        match v[0]{
            "D"=>{assert_eq!(n,density_coords.len().pow(2));for x in density_coords{for z in density_coords{
                let value=java_bits(sampler.sample(x,z));writeln!(&mut canonical,"{seed} {x} {z} {value:016x}").unwrap();
                density_count+=1;nan_count+=usize::from(value==0x7ff8_0000_0000_0000);
            }}},
            "B"=>{assert_eq!(n,biome_coords.len().pow(2));for x in biome_coords{for z in biome_coords{
                let value=sampler.biome(x,z).name();writeln!(&mut canonical,"{seed} {x} {z} {value}").unwrap();
                biome_count+=1;*distribution.entry(value).or_insert(0)+=1;
            }}},
            _=>panic!("unknown oracle kind")
        }
        assert_eq!(crate::updater::sha256_hex(canonical.as_bytes()),v[3],"seed {seed} type {}",v[0]);
    }
    assert_eq!((density_count,nan_count,biome_count,distribution.len()),(6728,864,5832,5));
    println!("END_ISLAND_BIOME_JAVA1211_DIGEST_OK density={density_count} nan={nan_count} biome={biome_count} all_biomes=5 exact_bits_and_labels=1 early_terminal=1 no_terrain=1");
}
#[test]
#[ignore="requires fresh 1.21.1 official density numeric oracle"]
fn end_island_java1211_scalar_reference(){
    let data=std::fs::read_to_string(std::env::var_os("TECHCRAFT_TEST_END_ISLAND_ORACLE").unwrap()).unwrap();
    let mut sampler=None;let(mut current,mut count,mut nan)=(0,0,0);
    for row in data.lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),4);
        let seed=v[0].parse::<u64>().unwrap();let x=v[1].parse::<i32>().unwrap();let z=v[2].parse::<i32>().unwrap();
        let expected=u64::from_str_radix(v[3],16).unwrap();
        if sampler.is_none()||current!=seed{current=seed;sampler=Some(EndIslandDensity::new(seed));}
        let actual=java_bits(sampler.as_ref().unwrap().sample(x,z));
        assert_eq!(actual,expected,"seed {seed} x {x} z {z}");count+=1;nan+=usize::from(expected==0x7ff8_0000_0000_0000);
    }
    assert_eq!(count,6728);
    println!("END_ISLAND_JAVA1211_REFERENCE_OK values={count} nan={nan} exact_bits=1 no_terrain=1");
}
#[test]
#[ignore="requires fresh 1.21.1 official biome numeric oracle"]
fn end_biome_java1211_reference(){
    let data=std::fs::read_to_string(std::env::var_os("TECHCRAFT_TEST_END_BIOME_ORACLE").unwrap()).unwrap();
    let mut sampler=None;let(mut current,mut count)=(0,0);let mut distribution=BTreeMap::new();
    for row in data.lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),4);
        let seed=v[0].parse::<u64>().unwrap();let x=v[1].parse::<i32>().unwrap();let z=v[2].parse::<i32>().unwrap();
        if sampler.is_none()||current!=seed{current=seed;sampler=Some(EndIslandDensity::new(seed));}
        let actual=sampler.as_ref().unwrap().biome(x,z).name();
        assert_eq!(actual,v[3],"seed {seed} quart {x} {z}");count+=1;*distribution.entry(actual).or_insert(0)+=1;
    }
    assert_eq!(count,5832);assert_eq!(distribution.len(),5);
    println!("END_BIOME_JAVA1211_REFERENCE_OK values={count} all_biomes=5 exact_labels=1 no_terrain=1");
}
#[test]
fn end_island_java1211_chunk_memo_matches_scalar(){
    let mut samples=0;let mut evaluations=0;let mut worst=0;
    for seed in [0,42,u64::MAX]{
        let density=EndIslandDensity::new(seed);
        for (x,z) in [(0,0),(-16,-16),(-1024,1008),(16000,-16016),(-999984,-100000)]{
            let (values,n)=density.chunk_samples(x,z);assert!(n<=9);
            for dz in 0..16{for dx in 0..16{assert_eq!(java_bits(values[(dz*16+dx)as usize]),java_bits(density.sample(x+dx,z+dz)));samples+=1;}}
            evaluations+=n;worst=worst.max(n);
        }
    }
    println!("END_ISLAND_JAVA1211_MEMO_OK samples={samples} computations={evaluations} worst={worst} exact_bits=1 scope=chunk");
}
