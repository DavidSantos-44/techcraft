//! Estrelas do End, exatamente as 180 caixas existentes.
//! Reuso opt-in de offsets e dois templates; apenas posição depende da câmera.
use super::{GpuVertex,Vec3,push_box};

fn original(out:&mut Vec<GpuVertex>,eye:Vec3){
    for i in 0..180u64 {
        let h = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x57A2_2026;
        let yaw = (h % 6283) as f32 / 1000.0;
        let pitch = ((h >> 16) % 2000) as f32 / 1000.0 - 0.35;
        let dir = Vec3::new(
            yaw.cos() * pitch.cos(),
            pitch.sin(),
            yaw.sin() * pitch.cos(),
        );
        let center = eye + dir * 120.0;
        let size = if i % 7 == 0 { 0.55 } else { 0.32 };
        push_box(
            out,
            center,
            Vec3::new(-size, -size, -size),
            Vec3::new(size, size, size),
            0.0,
            crate::texture::TILE_STAR,
            crate::texture::TILE_STAR,
            [1.0, 1.0, 1.0],
            [1.0, 1.0],
        );
    }
}
pub(super) fn append(out:&mut Vec<GpuVertex>,eye:Vec3){
    #[cfg(feature="qa-end-stars")]
    if enabled(){return cached(out,eye);}
    original(out,eye)
}
#[cfg(feature="qa-end-stars")]
fn enabled()->bool{
    #[cfg(test)]
    if let Some(v)=TEST_MODE.with(|c|c.get()){return v;}
    static FLAG:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *FLAG.get_or_init(||std::env::var_os("TECHCRAFT_PERF_END_STARS").as_deref()==Some(std::ffi::OsStr::new("1")))
}
#[cfg(all(test,feature="qa-end-stars"))]
thread_local!{static TEST_MODE:std::cell::Cell<Option<bool>>=const{std::cell::Cell::new(None)};}

#[cfg(feature="qa-end-stars")]
struct Templates{offsets:[Vec3;180],small:[GpuVertex;36],large:[GpuVertex;36]}
#[cfg(feature="qa-end-stars")]
fn templates()->&'static Templates{
    static DATA:std::sync::OnceLock<Templates>=std::sync::OnceLock::new();
    DATA.get_or_init(||{
        let offsets=std::array::from_fn(|i|{
            let h=(i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)^0x57A2_2026;
            let yaw=(h%6283) as f32/1000.0;
            let pitch=((h>>16)%2000) as f32/1000.0-0.35;
            let dir=Vec3::new(yaw.cos()*pitch.cos(),pitch.sin(),yaw.sin()*pitch.cos());
            dir*120.0
        });
        let make=|size:f32| {
            let mut v=Vec::with_capacity(36);
            push_box(&mut v,Vec3::ZERO,Vec3::new(-size,-size,-size),Vec3::new(size,size,size),0.,
                crate::texture::TILE_STAR,crate::texture::TILE_STAR,[1.;3],[1.;2]);
            // Cada posição local tem +/- size não-zero, portanto
            // somar origem zero não altera nenhum bit dos cantos.
            v.try_into().ok().expect("caixa de 36 vértices")
        };
        Templates{offsets,small:make(0.32),large:make(0.55)}
    })
}
#[cfg(feature="qa-end-stars")]
fn cached(out:&mut Vec<GpuVertex>,eye:Vec3){
    let data=templates();
    // Não reassociar (eye + offset) + corner, nem reordenar as caixas,
    // seis faces ou triângulos: preserva inclusive arredondamento e cap.
    for (i,&offset) in data.offsets.iter().enumerate(){
        let center=eye+offset;
        let source=if i%7==0{&data.large}else{&data.small};
        out.extend(source.iter().map(|v|{
            let mut v=*v;
            v.position=[center.x+v.position[0],center.y+v.position[1],center.z+v.position[2]];
            v
        }));
    }
}
#[cfg(all(test,feature="qa-end-stars"))]
mod tests{
    use super::*;
    use super::super::*;
    use std::{hint::black_box,time::Instant};
    struct Mode(Option<bool>);
    impl Mode{fn new(enabled:bool)->Self{Self(TEST_MODE.with(|c|c.replace(Some(enabled))))}}
    impl Drop for Mode{fn drop(&mut self){TEST_MODE.with(|c|c.set(self.0));}}
    fn frame(app:&mut App,mode:bool,time:f32)->Vec<GpuVertex>{
        let _guard=Mode::new(mode);
        app.take_entity_frame(time)
    }
    fn fixture(mixed:bool)->App{
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new_dimension(7,Dimension::Final);
        app.player=Player::new(Vec3::new(0.,100.,0.));
        app.screen=ShellScreen::Playing;
        if mixed{
            app.endgame.ensure_boss();
            for i in 0..100 {
                let pos=Vec3::new((i%10) as f32-5.,100.,(i/10) as f32-5.);
                app.drops.push(DroppedItem::new(ItemStack::new(&app.items,crate::item::ITEM_STONE,1),pos,Vec3::ZERO));
                app.orbs.push(XpOrb::new(3,pos+Vec3::new(0.2,0.2,0.2)));
            }
        }
        app
    }
    fn camera(i:usize)->Vec3{
        match i%8 {
            0=>Vec3::new(0.,100.,-0.),
            1=>Vec3::new(-0.,-0.,0.),
            2=>Vec3::new(-0.00001,1.5,0.00001),
            3=>Vec3::new(-1024.25,80.3,1024.75),
            4=>Vec3::new(30_000_000.,-30.,-30_000_000.),
            _=>Vec3::new(i as f32*0.33,60.+i as f32*0.11,-(i as f32)*0.27),
        }
    }
    #[test]
    fn end_stars_app_exact(){
        let mut bytes=0;
        for mixed in [false,true]{
            let mut app=fixture(mixed);
            for i in 0..64{
                app.player.pos=camera(i);
                let time=i as f32*0.13;
                let a=frame(&mut app,false,time);
                app.recycle_entity_frame(Vec::new());
                let b=frame(&mut app,true,time);
                assert!(a.len()>=6480);
                assert_eq!(bytemuck::cast_slice::<_,u8>(&a),bytemuck::cast_slice::<_,u8>(&b));
                bytes+=a.len()*std::mem::size_of::<GpuVertex>();
                app.recycle_entity_frame(b);
            }
            // Cena sem End não passa pelo cache e permanece idêntica.
            app.world=World::new_dimension(7,Dimension::Overworld);
            let a=frame(&mut app,false,0.);
            let b=frame(&mut app,true,0.);
            assert_eq!(bytemuck::cast_slice::<_,u8>(&a),bytemuck::cast_slice::<_,u8>(&b));
        }
        println!("END_STARS_APP_EXACT_OK frames=128 stars=180 vertices=6480 bytes={bytes} other_dimension=1");
    }
    #[test]
    #[ignore="release CPU paired benchmark"]
    fn end_stars_app_cpu(){
        for mixed in [false,true]{
            let mut app=fixture(mixed);let(mut a,mut b)=(Vec::new(),Vec::new());
            for i in 0..248{
                app.player.pos=camera(i);
                let time=i as f32*0.13;
                for mode in if i%2==0{[false,true]}else{[true,false]}{
                    let t=Instant::now();
                    let v=frame(&mut app,mode,time);
                    black_box(&v);
                    app.recycle_entity_frame(v);
                    let ms=t.elapsed().as_secs_f64()*1000.;
                    if i>=8{if mode{b.push(ms)}else{a.push(ms)}}
                }
            }
            let p=|v:&mut Vec<f64>|{v.sort_by(f64::total_cmp);(v[119],v[227])};
            let(a50,a95)=p(&mut a);let(b50,b95)=p(&mut b);
            println!("END_STARS_APP_CPU mixed={} samples=240 p50_old={a50:.5} p50_new={b50:.5} p95_old={a95:.5} p95_new={b95:.5}",mixed as u8);
        }
    }
}
