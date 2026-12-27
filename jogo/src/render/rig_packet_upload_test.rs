//! Disposable A/B of identical instance ranges, not a gameplay rendering switch.
use super::*;
use crate::horse::{HorseArmor,HorseRecord};
use std::hint::black_box;
use wgpu::*;

const W:u32=768;
const H:u32=480;
struct Frames {
    b:brasa::Frame,t:trama::Frame,f:forja::Frame,h:alazao::Frame,
}
struct Rigs {
    b:brasa::Renderer,t:trama::Renderer,f:forja::Renderer,h:alazao::Renderer,
}
impl Rigs {
    fn new(s:&rig_test::Scene)->Self{
        let (d,q,fmt,l)=(&s.device,&s.queue,s.format,&s.layout);
        Self{b:brasa::Renderer::new(d,q,fmt,l),t:trama::Renderer::new(d,q,fmt,l),
            f:forja::Renderer::new(d,q,fmt,l),h:alazao::Renderer::new(d,q,fmt,l)}
    }
    fn upload(&mut self,q:&Queue,f:&Frames,packed:bool)->usize{
        if packed {self.b.upload_packet(q,&f.b)+self.t.upload_packet(q,&f.t)+self.f.upload_packet(q,&f.f)+self.h.upload_packet(q,&f.h)}
        else {self.b.upload(q,&f.b)+self.t.upload(q,&f.t)+self.f.upload(q,&f.f)+self.h.upload(q,&f.h)}
    }
    fn validate(&self,f:&Frames)->(usize,usize,usize){
        [self.b.packet_validate(&f.b),self.t.packet_validate(&f.t),self.f.packet_validate(&f.f),self.h.packet_validate(&f.h)]
            .into_iter().fold((0,0,0),|(a,b,c),(d,e,f)|(a+d,b+e,c+f))
    }
    fn draw<'a>(&'a self,p:&mut RenderPass<'a>,ib:&'a BindGroup,packed:bool,mask:u8){
        if packed {
            if mask&1!=0{self.b.draw_packet(p,ib);}
            if mask&2!=0{self.t.draw_packet(p,ib);}
            if mask&4!=0{self.f.draw_packet(p,ib);}
            if mask&8!=0{self.h.draw_packet(p,ib);}
        } else {
            if mask&1!=0{self.b.draw(p,ib);}
            if mask&2!=0{self.t.draw(p,ib);}
            if mask&4!=0{self.f.draw(p,ib);}
            if mask&8!=0{self.h.draw(p,ib);}
        }
    }
}
fn frames(n:usize,eye:Vec3)->Frames{
    let mut f=Frames{b:Default::default(),t:Default::default(),f:Default::default(),h:Default::default()};
    let world=World::new(73);let mut extra=Vec::new();
    for i in 0..n{
        let d=if n==1{13.}else{[13.,36.,56.][i%3]};
        let row=(i/3)%7;
        let x=(row as f32-3.)*1.15;
        let z=d+(i/21) as f32*1.2;
        let p=|offset|Vec3::new(x+offset,141.,z);
        let mut b=Mob::new(MobKind::Creeper,p(-4.5),1001+2*i as u64);
        b.creeper_charged=i%3==0;b.age=0.37;b.yaw=std::f32::consts::PI;
        assert!(f.b.add(&b,eye,0.3));
        let mut t=Mob::new(if i%2==0{MobKind::Spider}else{MobKind::CaveSpider},p(-1.5),2001+2*i as u64);
        t.yaw=std::f32::consts::PI;t.age=0.37;
        assert!(f.t.add(&t,eye,0.3,&world));
        let mut g=Mob::new(MobKind::Golem,p(1.5),3001+2*i as u64);
        g.yaw=std::f32::consts::PI;g.age=0.37;
        assert!(f.f.add(&g,eye,0.3,&mut extra));
        let h=HorseRecord{id:4001+i as u32,pos:p(4.5),yaw:std::f32::consts::PI,temper:0,tamed:true,saddled:i%3==0,health:20.,
            armor:if i%2==0{HorseArmor::from_code(2)}else{None}};
        f.h.add(i,&h,(eye-h.pos).length(),0.3,false,[1.,0.],false);
    }
    f
}
fn render(s:&rig_test::Scene,r:&Rigs,packed:bool,mask:u8)->Vec<u8>{
    let (device,queue)=(&s.device,&s.queue);
    let tex=device.create_texture(&TextureDescriptor{label:None,size:Extent3d{width:W,height:H,depth_or_array_layers:1},
        mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format:s.format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=tex.create_view(&Default::default());
    let depth=Gfx::make_depth(device,W,H);
    let read=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(W*H*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut e=device.create_command_encoder(&Default::default());
    {
        let mut p=e.begin_render_pass(&RenderPassDescriptor{label:None,
            color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color{r:0.09,g:0.055,b:0.15,a:1.}),store:StoreOp::Store}})],
            depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
        r.draw(&mut p,&s.ib,packed,mask);
    }
    e.copy_texture_to_buffer(ImageCopyTexture{texture:&tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
        ImageCopyBuffer{buffer:&read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(W*4),rows_per_image:Some(H)}},
        Extent3d{width:W,height:H,depth_or_array_layers:1});
    queue.submit([e.finish()]);
    let(tx,rx)=std::sync::mpsc::channel();
    read.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());
    device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=read.slice(..).get_mapped_range().to_vec();
    read.unmap();data
}
fn pct(v:&mut [f64])->(f64,f64){v.sort_by(|x,y|x.total_cmp(y));(v[v.len()/2],v[(v.len()*95/100).min(v.len()-1)])}
#[test]
#[ignore="actual GPU A/B and CPU upload benchmark"]
fn rig_packet_upload_exact_pixels_and_cpu(){
    use crate::math::{mat_mul,perspective,view_matrix};
    let eye=Vec3::new(0.,143.,0.);
    let mut u=Uniforms::zeroed();
    u.mvp=mat_mul(perspective(1.12,W as f32/H as f32,0.1,320.),view_matrix(eye,Vec3::new(0.,-0.03,1.).normalized()));
    u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
    u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
    let s=rig_test::scene(&u);let mut r=Rigs::new(&s);
    let mut dense_pass=true;let mut sparse_pass=true;
    for n in [0usize,1,10,40]{
        let f=frames(n,eye);
        let old=r.upload(&s.queue,&f,false);
        let old_images:Vec<_>=[1,2,4,8,15].into_iter().map(|mask|render(&s,&r,false,mask)).collect();
        let new=r.upload(&s.queue,&f,true);
        assert_eq!(old,new,"index draw stats changed");
        let (calls_old,calls_new,bytes)=r.validate(&f);
        let mut visible=0;
        for (mask,img) in [1,2,4,8,15].into_iter().zip(old_images){
            let got=render(&s,&r,true,mask);assert_eq!(img,got,"pixel mismatch n={n} mask={mask}");
            let distinct=img.chunks_exact(4).filter(|p|*p!=&img[..4]).count();
            if n!=0{assert!(distinct>2,"rig absent n={n} mask={mask}");}else{assert_eq!(distinct,0);}
            visible+=distinct;
        }
        if n==0{assert_eq!((old,calls_old,calls_new,bytes),(0,0,0,0));continue;}
        assert_eq!(calls_new,4);assert!(calls_old>calls_new);
        let mut a=Vec::new();let mut b=Vec::new();
        // Alternating order, warmed, submission and wait outside timed region.
        for sample in 0..70{
            for packed in if sample%2==0{[false,true]}else{[true,false]}{
                let start=Instant::now();
                let got=black_box(r.upload(&s.queue,&f,packed));
                let us=start.elapsed().as_secs_f64()*1e6;
                assert_eq!(got,old);
                s.queue.submit([]);s.device.poll(Maintain::Wait);
                if sample>=10{if packed{b.push(us);}else{a.push(us);}}
            }
        }
        let (a50,a95)=pct(&mut a);let (b50,b95)=pct(&mut b);
        let g50=100.*(a50-b50)/a50;let g95=100.*(a95-b95)/a95;
        if n==1{sparse_pass&=g50>=-5.&&g95>=-5.;}else{dense_pass&=g50>=15.&&g95>=15.;}
        println!("RIG_PACKET_AB n_per_rig={n} old_writes={calls_old} packed_writes={calls_new} identical_bytes={bytes} identical_pixels={visible} identical_indices={old} old_p50_us={a50:.3} new_p50_us={b50:.3} old_p95_us={a95:.3} new_p95_us={b95:.3} gain50={g50:.3} gain95={g95:.3}");
    }
    println!("RIG_PACKET_EXACT_GPU_OK cpu_gate={} sparse_gate={} candidate_not_enabled=1",dense_pass,sparse_pass);
}
