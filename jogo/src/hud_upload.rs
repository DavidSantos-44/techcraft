//! Evita repetir upload de bytes idênticos do HUD. A geometria e a ordem
//! de desenho permanecem as mesmas; quadros diferentes usam o caminho
//! original, e sequências muito dinâmicas desativam sondas temporariamente.
#[derive(Default)]
pub struct HudUploadCache {
    snapshot: Vec<u8>,
    valid: bool,
    misses: u8,
    skip: u8,
    backoff: u8,
}

impl HudUploadCache {
    /// Retorna true quando a fila precisa receber os bytes. O proprietário
    /// deve executar o upload quando true; o cache vale apenas enquanto
    /// existir o mesmo buffer e ninguém mais escrever nele.
    pub fn should_upload(&mut self, bytes: &[u8]) -> bool {
        if bytes.is_empty() {return false;} // nenhum desenho nem mudança no buffer
        if self.skip != 0 {
            self.skip -= 1;
            if self.skip == 0 {
                self.snapshot.clear();
                self.snapshot.extend_from_slice(bytes);
                self.valid = true;
                self.misses = 1; // a primeira mudança na sonda reativa o bypass
            }
            return true;
        }
        if self.valid && self.snapshot.as_slice() == bytes {
            self.misses = 0;
            self.backoff = 8;
            return false;
        }
        if self.valid {
            self.misses += 1;
            if self.misses >= 2 {
                self.skip = self.backoff.max(8);
                self.backoff = self.skip.saturating_mul(2).min(64);
                self.misses = 0;
                self.valid = false;
                return true;
            }
        }
        self.snapshot.clear();
        self.snapshot.extend_from_slice(bytes);
        self.valid = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{append_debug_overlay,build_survival_hud_timed,SlotView,IconKind,HudVertex};
    use std::{hint::black_box,sync::Arc,time::Instant};

    fn serialize(v:&[HudVertex])->Arc<[u8]> {
        let mut out=Vec::with_capacity(v.len()*24);
        for p in v { for f in p.position.into_iter().chain(p.color) { out.extend_from_slice(&f.to_ne_bytes()); } }
        out.into()
    }

    fn ordinary(selected:usize,count:u8)->Vec<HudVertex> {
        let bar=std::array::from_fn(|i|SlotView {
            color:Some([0.3+i as f32*0.05,0.5,0.64,1.]),
            icon:IconKind::Block,tile:i as u16,count, ..Default::default()
        });
        build_survival_hud_timed(16./9.,selected,bar,20.,19.,None,false,0.42,18,0.)
    }
    fn frames(case:&str)->Vec<Arc<[u8]>> {
        (0..120).map(|i| {
            let tick=match case {"stable"=>0,"mixed"=>i/24,_=>i};
            let mut v=ordinary(tick%9,64-(tick%32) as u8);
            if case=="debug" || (case=="mixed" && tick%2==1) {
                let rows=vec![format!("FPS {} FRAME {:.2}MS",120+tick%60,5.+tick as f32*0.01),
                    "CHUNKS 169 CARREGADOS 0 PENDENTES 66 DESENHADOS".into(),
                    "SECOES 391/2704 QUADS 166309".into(),"CLIMA LIMPO CHAO SECO".into()];
                append_debug_overlay(&mut v,16./9.,&rows);
            }
            serialize(&v)
        }).collect()
    }

    fn replay(seq:&[Arc<[u8]>],cached:bool,verify:bool)->(usize,u64,f64) {
        let mut cache=HudUploadCache::default();
        let mut device=Vec::new();
        let (mut uploads,mut bytes)=(0,0u64);
        let start=Instant::now();
        for data in seq {
            let send=if cached {cache.should_upload(black_box(data.as_ref()))} else {!data.is_empty()};
            if send {
                uploads+=1;bytes+=data.len() as u64;
                device.resize(device.len().max(data.len()),0);
                device[..data.len()].copy_from_slice(data);
            }
            if verify {assert_eq!(&device[..data.len()],data.as_ref());}
            black_box(&device);
        }
        (uploads,bytes,start.elapsed().as_secs_f64()*1e6/seq.len() as f64)
    }

    #[test]
    fn hud_upload_reuso_compara_todos_os_bytes_e_mede_copia() {
        for case in ["stable","mixed","debug","all_slots"] {
            let seq=frames(case);
            let (old_count,old_bytes,_)=replay(&seq,false,true);
            let (new_count,new_bytes,_)=replay(&seq,true,true);
            let mut samples=[Vec::new(),Vec::new()];
            for r in 0..9 {
                for idx in [r%2,1-r%2] {
                    samples[idx].push(replay(&seq,idx==1,false).2);
                }
            }
            for s in &mut samples {s.sort_by(f64::total_cmp);}
            assert_eq!(old_count,120);
            if case=="stable" {assert_eq!(new_count,1);}
            if case=="mixed" {assert!(new_count<20);}
            if case=="debug" || case=="all_slots" {assert_eq!(new_count,120);}
            println!("HUD_UPLOAD_CACHE_OK case={case} frames=120 uploads_old={old_count} uploads_new={new_count} bytes_old={old_bytes} bytes_new={new_bytes} copy_old_us={:.3} cache_new_us={:.3}",samples[0][4],samples[1][4]);
        }
        // Mudança de comprimento, zero desenho, e retorno a buffer anterior.
        let a:Arc<[u8]>=vec![3;24].into();
        let b:Arc<[u8]>=vec![9;144].into();
        let seq=vec![a.clone(),a.clone(),Arc::from([]),b.clone(),a.clone(),b.clone(),b];
        replay(&seq,true,true);
    }
}
