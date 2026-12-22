//! Transporte de música original local: Vorbis estéreo, fio de decode
//! separado, fila limitada e leitura não bloqueante no mixer. Não escolhe
//! a música por bioma nem implementa o calendário de músicas do Java.
use std::sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self, Receiver, SyncSender, TryRecvError}};

pub const BLOCK_FRAMES: usize = 4096;
// Fila 128 KiB PCM, mais blocos em produção/consumo (até 192 KiB).
pub const QUEUE_BLOCKS: usize = 4;
pub const MAX_ENCODED_BYTES: usize = 32 * 1024 * 1024;
const MAX_SECONDS: u64 = 30 * 60;
type Stereo = [f32;2];

enum Message {
    Samples(Vec<Stereo>),
    End(Result<(), String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamState { Playing, Waiting, Ended, Failed(String) }

/// Único consumidor. Drop desconecta o produtor, inclusive se estiver
/// esperando espaço na fila. Nenhum lock de mixer é usado no produtor.
pub struct MusicStream {
    rx: Receiver<Message>,
    block: Vec<Stereo>,
    offset: usize,
    state: StreamState,
    cancelled:Arc<AtomicBool>,
}
impl Drop for MusicStream{
    fn drop(&mut self){self.cancelled.store(true,Ordering::Relaxed);}
}
impl MusicStream {
    /// A leitura do arquivo/ZIP e o decode acontecem apenas no fio de
    /// trabalho; o chamador entrega uma closure com sua fonte indexada.
    pub fn start(load: impl FnOnce() -> Result<Vec<u8>,String> + Send + 'static, rate:u32) -> Result<Self,String>{
        Self::start_at(load,rate,0)
    }
    /// Posição solicitada em frames da taxa de saída. Descarte ocorre
    /// no produtor mantendo a fase de reamostragem (sem guardar PCM
    /// anterior). Não determina quando o jogo deve retomar um disco.
    pub fn start_at(load:impl FnOnce()->Result<Vec<u8>,String>+Send+'static,rate:u32,skip:u64)->Result<Self,String>{
        if !(8_000..=192_000).contains(&rate)||skip>rate as u64*MAX_SECONDS{return Err("taxa/posição de saída inválida".into());}
        let(tx,rx)=mpsc::sync_channel(QUEUE_BLOCKS);
        let cancelled=Arc::new(AtomicBool::new(false));let worker_cancelled=Arc::clone(&cancelled);
        std::thread::Builder::new().name("techcraft-music".into()).spawn(move || {
            let result=load().and_then(|bytes|decode(bytes,rate,skip,&tx,&worker_cancelled));
            let _=tx.send(Message::End(result));
        }).map_err(|e|format!("fio de música: {e}"))?;
        Ok(Self{rx,block:Vec::new(),offset:0,state:StreamState::Waiting,cancelled})
    }
    pub fn state(&self)->&StreamState{&self.state}
    /// Retorna rapidamente em underrun (silêncio do mixer). Somente o
    /// produtor aloca e decodifica blocos. Sem await, I/O ou espera aqui.
    pub fn next_frame(&mut self)->Option<Stereo>{
        if matches!(self.state,StreamState::Ended|StreamState::Failed(_)){return None;}
        if self.offset==self.block.len(){
            match self.rx.try_recv(){
                Ok(Message::Samples(block))=>{self.block=block;self.offset=0;}
                Ok(Message::End(result))=>{self.state=match result{Ok(())=>StreamState::Ended,Err(e)=>StreamState::Failed(e)};return None;}
                Err(TryRecvError::Empty)=>{self.state=StreamState::Waiting;return None;}
                Err(TryRecvError::Disconnected)=>{self.state=StreamState::Failed("fio de música interrompido".into());return None;}
            }
        }
        let frame=self.block[self.offset];self.offset+=1;self.state=StreamState::Playing;Some(frame)
    }
}

/// Fase racional entre pacotes Vorbis: a interpolação nunca reinicia
/// na borda de um pacote e não acumula erro por soma de f32.
struct Resample {
    from:u64,to:u64,input:u64,output:u64,last:Stereo,
}
impl Resample {
    fn new(from:u32,to:u32)->Self{Self{from:from as u64,to:to as u64,input:0,output:0,last:[0.;2]}}
    fn push(&mut self,frame:Stereo,mut emit:impl FnMut(Stereo)->Result<(),String>)->Result<(),String>{
        let n=self.input;
        if n==0{self.last=frame;}
        while self.output*self.from<=n*self.to{
            let frac=if n==0{0.}else{((self.output*self.from-(n-1)*self.to)as f64/self.to as f64)as f32};
            emit([self.last[0]+(frame[0]-self.last[0])*frac,self.last[1]+(frame[1]-self.last[1])*frac])?;
            self.output+=1;
        }
        self.last=frame;self.input+=1;Ok(())
    }
    fn finish(&mut self,mut emit:impl FnMut(Stereo)->Result<(),String>)->Result<(),String>{
        while self.output*self.from < self.input*self.to{emit(self.last)?;self.output+=1;}
        Ok(())
    }
}
fn decode(bytes:Vec<u8>,rate:u32,mut skip:u64,tx:&SyncSender<Message>,cancelled:&AtomicBool)->Result<(),String>{
    if bytes.len()>MAX_ENCODED_BYTES{return Err("música grande demais".into());}
    let mut reader=lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(|e|format!("música Vorbis: {e}"))?;
    let from=reader.ident_hdr.audio_sample_rate;
    let channels=reader.ident_hdr.audio_channels as usize;
    if !(8_000..=192_000).contains(&from)||!(1..=2).contains(&channels){return Err("música: taxa/canais não suportados".into());}
    let mut rs=Resample::new(from,rate);
    let mut block=Vec::with_capacity(BLOCK_FRAMES);
    let mut emit=|frame|{
        if skip>0{skip-=1;return Ok(());}
        block.push(frame);
        if block.len()==BLOCK_FRAMES{
            tx.send(Message::Samples(std::mem::replace(&mut block,Vec::with_capacity(BLOCK_FRAMES)))).map_err(|_|"música cancelada".to_owned())?;
        }
        Ok(())
    };
    while let Some(packet)=reader.read_dec_packet_itl().map_err(|e|format!("pacote Vorbis: {e}"))?{
        if cancelled.load(Ordering::Relaxed){return Err("música cancelada".into());}
        if packet.len()%channels!=0{return Err("música: pacote desalinhado".into());}
        for f in packet.chunks_exact(channels){
            if rs.input>=from as u64*MAX_SECONDS{return Err("música excede duração máxima".into());}
            let l=f[0]as f32/32768.;let r=if channels==1{l}else{f[1]as f32/32768.};
            rs.push([l,r],&mut emit)?;
        }
    }
    if rs.input==0{return Err("música sem amostras".into());}
    rs.finish(&mut emit)?;
    drop(emit);
    if !block.is_empty(){tx.send(Message::Samples(block)).map_err(|_|"música cancelada")?;}
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn phase_matches_stereo_direct_interpolation(){
        for (from,to) in [(44100,48000),(48000,44100),(48000,48000),(8000,192000),(192000,8000)]{
            let input:Vec<_>=(0..8197).map(|i|[(i as f32*0.01).sin(),(i as f32*0.03).cos()]).collect();
            let mut rs=Resample::new(from,to);let mut output=Vec::new();
            for packet in input.chunks(127){
                for &frame in packet{rs.push(frame,|f|{output.push(f);Ok(())}).unwrap();}
            }
            rs.finish(|f|{output.push(f);Ok(())}).unwrap();
            assert_eq!(output.len(),(input.len()*to as usize).div_ceil(from as usize));
            for (i,f) in output.iter().enumerate(){
                let n=i as u64*from as u64;let a=(n/to as u64)as usize;let t=(n%to as u64)as f32/to as f32;
                let x=input[a.min(input.len()-1)];let y=input[(a+1).min(input.len()-1)];
                for ch in 0..2{assert!((f[ch]-(x[ch]+(y[ch]-x[ch])*t)).abs()<2e-7);}
            }
        }
        println!("MUSIC_STEREO_PHASE_OK rates=5 input=8197 packet=127 channels=2");
    }
    #[test]
    fn unavailable_worker_is_nonblocking_and_bad_source_fails(){
        let(go,wait)=mpsc::channel();let mut music=MusicStream::start(move||{wait.recv().unwrap();Ok(b"not ogg".to_vec())},48000).unwrap();
        for _ in 0..4096{assert!(music.next_frame().is_none());assert_eq!(music.state(),&StreamState::Waiting);}
        go.send(()).unwrap();
        let deadline=std::time::Instant::now()+std::time::Duration::from_secs(5);
        while std::time::Instant::now()<deadline&&!matches!(music.state(),StreamState::Failed(_)){music.next_frame();std::thread::yield_now();}
        assert!(matches!(music.state(),StreamState::Failed(_)));
        println!("MUSIC_WORKER_FAILURE_OK nonblocking=4096 corrupt=1");
    }
}
