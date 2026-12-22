
use super::{HudVertex,HUD_CAPACITY};
use crate::hud::range_ids::{Map,MAX_SPANS};
const VERTEX_BYTES:usize=std::mem::size_of::<HudVertex>();
const MAX_UPLOADS:usize=4;
type Interval=(usize,usize);
fn bytes(v:&[HudVertex])->&[u8]{bytemuck::cast_slice(&v[..v.len().min(HUD_CAPACITY)])}
#[derive(Debug,Default,Clone,Copy)]
pub(super) struct Stats{
    pub bytes:usize,pub calls:usize,pub skipped:bool,pub full:bool,
}
pub(super) fn full(queue:&wgpu::Queue,buffer:&wgpu::Buffer,v:&[HudVertex])->Stats{
    let src=bytes(v);
    if src.is_empty(){return Stats::default();}
    queue.write_buffer(buffer,0,src);
    Stats{bytes:src.len(),calls:1,full:true,..Default::default()}
}
#[derive(Default)]
pub(super) struct State{
    previous:Map,
    previous_count:usize,
    resident:bool,
}
impl State{
    pub fn invalidate(&mut self){self.previous.clear();self.previous_count=0;self.resident=false;}
    pub fn upload(&mut self,queue:&wgpu::Queue,buffer:&wgpu::Buffer,v:&[HudVertex],map:Option<&Map>)->Stats{
        self.write(bytes(v),map,|offset,data|queue.write_buffer(buffer,offset as u64,data))
    }
    fn write(&mut self,src:&[u8],map:Option<&Map>,mut upload:impl FnMut(usize,&[u8]))->Stats{
        if src.is_empty(){self.invalidate();return Stats::default();}
        let count=src.len()/VERTEX_BYTES;
        debug_assert_eq!(count*VERTEX_BYTES,src.len());
        let Some(map)=map.filter(|m|m.valid)else{
            self.invalidate();upload(0,src);
            return Stats{bytes:src.len(),calls:1,full:true,..Default::default()};
        };
        let mut dirty:[Interval;MAX_SPANS+1]=[(0,0);MAX_SPANS+1];
        let mut n=0usize;
        let mut cursor=0usize;
        let mut old_index=0usize;
        // Só um trecho imutável, certificado pelo próprio cache, na
        // MESMA posição do buffer anterior pode ser preservado. Nada
        // é inferido de hashes, cor, tipo de item ou semelhança.
        if self.resident{
            let old=self.previous.spans();
            for s in map.spans(){
                if s.start>=count{break;}
                while old_index<old.len()&&old[old_index].start<s.start{old_index+=1;}
                let end=s.end.min(count);
                if old.get(old_index)==Some(s)&&end<=self.previous_count{
                    if cursor<s.start{dirty[n]=(cursor,s.start);n+=1;}
                    cursor=end;
                }
            }
        }
        if cursor<count{dirty[n]=(cursor,count);n+=1;}
        // No máximo quatro writes: unir pelo menor trecho invariável
        // intermediário é seguro (apenas reenvia alguns bytes).
        while n>MAX_UPLOADS{
            let at=(0..n-1).min_by_key(|&i|dirty[i+1].0-dirty[i].1).unwrap();
            dirty[at].1=dirty[at+1].1;
            dirty.copy_within(at+2..n,at+1);
            n-=1;
        }
        let dirty_vertices:usize=dirty[..n].iter().map(|&(a,b)|b-a).sum();
        let result=if n==0{
            Stats{skipped:true,..Default::default()}
        }else if dirty_vertices>=count-count/4{
            upload(0,src);
            Stats{bytes:src.len(),calls:1,full:true,..Default::default()}
        }else{
            for &(a,b) in &dirty[..n]{
                let start=a*VERTEX_BYTES;let end=b*VERTEX_BYTES;
                upload(start,&src[start..end]);
            }
            Stats{bytes:dirty_vertices*VERTEX_BYTES,calls:n,..Default::default()}
        };
        self.previous=map.clone();self.previous_count=count;self.resident=true;result
    }
}

#[cfg(test)]
mod tests;
