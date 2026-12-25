//! Read-only local sheet audit, not a model claim or a mob registration.
//! Only an explicit supplied path; never downloads, scans neighbors,
//! changes a pin, exports image pixels or writes any file.
use super::{crc32,decode_png_capped,inflate_capped,read_u16,read_u32};
use std::{collections::HashMap,io::Read,path::Path};
const MAX_ARCHIVE:u64=128*1024*1024;
const MAX_PNG:usize=256*1024;
const MAX_INFLATED:usize=256*1024;
const MAX_SIDE:u32=128;
pub const ARG:&str="--techcraft-small-fauna-catalog-check";

#[derive(Clone,Copy)]
struct Spec{key:&'static str,path:&'static str,base:(u32,u32)}
const SPECS:[Spec;8]=[
    Spec{key:"bat",path:"assets/minecraft/textures/entity/bat.png",base:(32,32)},
    Spec{key:"endermite",path:"assets/minecraft/textures/entity/endermite.png",base:(64,32)},
    Spec{key:"ocelot",path:"assets/minecraft/textures/entity/cat/ocelot.png",base:(64,32)},
    Spec{key:"parrot_red_blue",path:"assets/minecraft/textures/entity/parrot/parrot_red_blue.png",base:(32,32)},
    Spec{key:"parrot_blue",path:"assets/minecraft/textures/entity/parrot/parrot_blue.png",base:(32,32)},
    Spec{key:"parrot_green",path:"assets/minecraft/textures/entity/parrot/parrot_green.png",base:(32,32)},
    Spec{key:"parrot_yellow_blue",path:"assets/minecraft/textures/entity/parrot/parrot_yellow_blue.png",base:(32,32)},
    Spec{key:"parrot_grey",path:"assets/minecraft/textures/entity/parrot/parrot_grey.png",base:(32,32)},
];
#[derive(Debug,PartialEq,Eq)]
pub enum Status{CompatibleSheet,Missing,AliasOnly,Duplicate,UnsafePath,TooLarge,Malformed,UnexpectedLayout,Transparent}
impl Status{
    pub fn as_str(&self)->&'static str{match self{
        Self::CompatibleSheet=>"sheet-compatible",Self::Missing=>"missing",Self::AliasOnly=>"alias-only",
        Self::Duplicate=>"duplicate",Self::UnsafePath=>"unsafe-path",Self::TooLarge=>"too-large",
        Self::Malformed=>"malformed",Self::UnexpectedLayout=>"layout-unverified",Self::Transparent=>"transparent",
    }}
}
#[derive(Debug)]
pub struct Facts{pub key:&'static str,pub path:&'static str,pub status:Status,
    pub bytes:usize,pub sha256:Option<String>,pub size:Option<(u32,u32)>,
    pub opaque_pixels:usize,pub nonzero_alpha:usize,pub bbox:Option<(u32,u32,u32,u32)>}
impl Facts{
    fn empty(s:Spec,status:Status)->Self{Self{key:s.key,path:s.path,status,bytes:0,sha256:None,size:None,opaque_pixels:0,nonzero_alpha:0,bbox:None}}
    pub fn print_line(&self){
        let size=self.size.map(|(w,h)|format!("{w}x{h}")).unwrap_or_else(||"-".into());
        let bbox=self.bbox.map(|(x,y,r,b)|format!("{x},{y},{r},{b}")).unwrap_or_else(||"-".into());
        println!("FAUNA_LOCAL_SHEET key={} status={} path={} bytes={} sha256={} dims={} opaque={} alpha={} bbox={}",
            self.key,self.status.as_str(),self.path,self.bytes,self.sha256.as_deref().unwrap_or("-"),size,self.opaque_pixels,self.nonzero_alpha,bbox);
    }
}
fn link(m:&std::fs::Metadata)->bool{
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return true;}}
    m.file_type().is_symlink()
}
fn meta(path:&Path)->Result<std::fs::Metadata,Status>{
    let m=std::fs::symlink_metadata(path).map_err(|e|if e.kind()==std::io::ErrorKind::NotFound{Status::Missing}else{Status::UnsafePath})?;
    if link(&m){return Err(Status::UnsafePath);}Ok(m)
}
fn read_limited(p:&Path,cap:usize)->Result<Vec<u8>,Status>{
    let m=meta(p)?;
    if !m.is_file(){return Err(Status::UnsafePath);}
    if m.len()>cap as u64{return Err(Status::TooLarge);}
    let f=std::fs::File::open(p).map_err(|_|Status::UnsafePath)?;
    let mut raw=Vec::new();f.take(cap as u64+1).read_to_end(&mut raw).map_err(|_|Status::Malformed)?;
    if raw.len()>cap{return Err(Status::TooLarge);}Ok(raw)
}
fn folder_sheet(root:&Path,s:Spec)->Result<Vec<u8>,Status>{
    let mut p=root.to_path_buf();let mut parts=s.path.split('/').peekable();
    while let Some(part)=parts.next(){
        p.push(part);
        if parts.peek().is_some()&&!meta(&p)?.is_dir(){return Err(Status::UnsafePath);}
    }
    // exact canonical path only; do not use folder_roots() recursion.
    read_limited(&p,MAX_PNG)
}
// The normal texture index chooses first duplicate by priority. For a
// diagnostic proof this is ambiguous, so independently count exact
// canonical central-directory names. Zip64/multidisk are not certified.
#[derive(Default)]
struct ZipWitness{canonical:usize,alias:usize,entry:Option<usize>}
fn canonical_zip_entries(bytes:&[u8])->Result<(HashMap<&'static str,ZipWitness>,usize),String>{
    if bytes.len()<22{return Err("ZIP curto".into());}
    let lower=bytes.len().saturating_sub(65_557);
    let end=(lower..=bytes.len()-22).rev().find(|&p|read_u32(bytes,p)==Some(0x06054b50)
        &&read_u16(bytes,p+20).is_some_and(|n|p+22+n as usize==bytes.len())).ok_or("ZIP EOCD inválido")?;
    if read_u16(bytes,end+4)!=Some(0)||read_u16(bytes,end+6)!=Some(0){return Err("ZIP multidisco não certificado".into());}
    let count=read_u16(bytes,end+10).ok_or("ZIP contagem")? as usize;
    if count==65535||read_u16(bytes,end+8)!=Some(count as u16){return Err("ZIP64/contagem não certificada".into());}
    let off=read_u32(bytes,end+16).ok_or("ZIP offset")? as usize;
    let size=read_u32(bytes,end+12).ok_or("ZIP tamanho")? as usize;
    let limit=off.checked_add(size).filter(|&p|p<=end).ok_or("ZIP diretório fora do arquivo")?;
    let mut result:HashMap<&str,ZipWitness>=HashMap::new();let mut p=off;
    for _ in 0..count{
        if p.checked_add(46).is_none_or(|n|n>limit)||read_u32(bytes,p)!=Some(0x02014b50){return Err("ZIP entrada central inválida".into());}
        let n=read_u16(bytes,p+28).unwrap() as usize;let extra=read_u16(bytes,p+30).unwrap() as usize;let comment=read_u16(bytes,p+32).unwrap() as usize;
        let next=p.checked_add(46+n+extra+comment).filter(|&x|x<=limit).ok_or("ZIP entrada longa")?;
        let name=&bytes[p+46..p+46+n];
        // Only exact canonical entries are admitted; wrappers/aliases
        // are reported so the operator can identify the issue without
        // confusing a texture pack with a verified original jar.
        let normalized=String::from_utf8_lossy(name).replace('\\',"/");
        for s in SPECS{
            if name==s.path.as_bytes(){
                let w=result.entry(s.path).or_default();w.canonical+=1;w.entry=Some(p);
            }else if normalized.ends_with(s.path)||normalized.ends_with(s.path.strip_prefix("assets/minecraft/").unwrap_or(s.path)){
                result.entry(s.path).or_default().alias+=1;
            }
        }
        p=next;
    }
    if p!=limit{return Err("ZIP contagem/extent central discordante".into());}Ok((result,off))
}
fn canonical_payload(bytes:&[u8],p:usize,central:usize,s:Spec)->Result<Vec<u8>,Status>{
    let get16=|at|read_u16(bytes,at).ok_or(Status::Malformed);
    let get32=|at|read_u32(bytes,at).ok_or(Status::Malformed);
    let flags=get16(p+8)?;let method=get16(p+10)?;let crc=get32(p+16)?;
    let compressed=get32(p+20)? as usize;let size=get32(p+24)? as usize;
    if size>MAX_PNG{return Err(Status::TooLarge);}
    if size==0||flags&1!=0||!matches!(method,0|8){return Err(Status::Malformed);}
    let local=get32(p+42)? as usize;
    if local.checked_add(30).is_none_or(|x|x>central)||get32(local)?!=0x04034b50||get16(local+6)?!=flags||get16(local+8)?!=method{return Err(Status::Malformed);}
    let n=get16(local+26)? as usize;let extra=get16(local+28)? as usize;
    let start=local.checked_add(30).and_then(|x|x.checked_add(n+extra)).filter(|&x|x<=central).ok_or(Status::Malformed)?;
    let name=bytes.get(local+30..local+30+n).ok_or(Status::Malformed)?;
    if name!=s.path.as_bytes(){return Err(Status::Malformed);}
    let end=start.checked_add(compressed).filter(|&x|x<=central).ok_or(Status::Malformed)?;
    let packed=&bytes[start..end];let raw=match method{
        0 if packed.len()==size=>packed.to_vec(),
        8=>inflate_capped(packed,size).map_err(|_|Status::Malformed)?,
        _=>return Err(Status::Malformed),
    };
    if raw.len()!=size||crc32(&raw)!=crc{return Err(Status::Malformed);}Ok(raw)
}
// Strict chunk CRC witness before sharing the engine PNG decoder,
// whose ordinary path deliberately tolerates bad PNG CRC. Here a
// diagnostic may not falsely certify a damaged sheet.
fn png_integrity(raw:&[u8])->bool{
    if raw.get(..8)!=Some(b"\x89PNG\r\n\x1a\n".as_slice()){return false;}
    let mut p=8usize;let mut ihdr=false;let mut idat=false;
    while p+12<=raw.len(){
        let n=u32::from_be_bytes(raw[p..p+4].try_into().unwrap())as usize;
        let Some(end)=p.checked_add(12).and_then(|x|x.checked_add(n)).filter(|&x|x<=raw.len())else{return false;};
        let tag=&raw[p+4..p+8];let expected=u32::from_be_bytes(raw[end-4..end].try_into().unwrap());
        if crc32(&raw[p+4..end-4])!=expected{return false;}
        if !ihdr{if tag!=b"IHDR"||n!=13{return false;}ihdr=true;}
        else if tag==b"IHDR"{return false;}
        if tag==b"IDAT"{idat=true;}
        if tag==b"IEND"{return n==0&&ihdr&&idat&&end==raw.len();}
        p=end;
    }
    false
}
fn facts(s:Spec,raw:Result<Vec<u8>,Status>)->Facts{
    let raw=match raw{Ok(r)=>r,Err(status)=>return Facts::empty(s,status)};
    let mut f=Facts::empty(s,Status::Malformed);f.bytes=raw.len();f.sha256=Some(crate::updater::sha256_hex(&raw));
    if !png_integrity(&raw){return f;}
    let Ok(img)=decode_png_capped(&raw,MAX_SIDE,MAX_INFLATED)else{return f;};
    f.size=Some((img.width,img.height));
    for (i,px) in img.rgba.chunks_exact(4).enumerate(){
        if px[3]>0{f.nonzero_alpha+=1;}
        if px[3]>=128{
            f.opaque_pixels+=1;let x=i as u32%img.width;let y=i as u32/img.width;
            f.bbox=Some(match f.bbox{None=>(x,y,x,y),Some((l,t,r,b))=>(l.min(x),t.min(y),r.max(x),b.max(y))});
        }
    }
    // These are the existing candidate layout dimensions, not a claim
    // that arbitrary resource-pack content is the official Java artwork.
    let (w,h)=s.base;f.status=if !matches!(f.size,Some((x,y)) if (x,y)==(w,h)||(x,y)==(2*w,2*h)){Status::UnexpectedLayout}
        else if f.opaque_pixels==0{Status::Transparent}else{Status::CompatibleSheet};
    f
}
pub fn inspect(path:&Path)->Result<Vec<Facts>,String>{
    if !path.is_absolute(){return Err("forneça caminho local absoluto".into());}
    let root=meta(path).map_err(|s|s.as_str().to_owned())?;
    if root.is_dir(){return Ok(SPECS.into_iter().map(|s|facts(s,folder_sheet(path,s))).collect());}
    if !root.is_file()||!path.extension().and_then(|e|e.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("jar")||x.eq_ignore_ascii_case("zip")){
        return Err("fonte deve ser pasta, .jar ou .zip local".into());
    }
    if root.len()>MAX_ARCHIVE{return Err("arquivo local excede limite 128 MiB".into());}
    let raw=read_limited(path,MAX_ARCHIVE as usize).map_err(|e|e.as_str().to_owned())?;
    let (canonical,central)=canonical_zip_entries(&raw)?;
    Ok(SPECS.into_iter().map(|s|{
        let input=match canonical.get(s.path){
            None=>Err(Status::Missing),
            Some(w) if w.canonical==0=>Err(Status::AliasOnly),
            Some(w) if w.canonical==1&&w.alias==0=>canonical_payload(&raw,w.entry.unwrap(),central,s),
            Some(_)=>Err(Status::Duplicate),
        };
        facts(s,input)
    }).collect())
}
