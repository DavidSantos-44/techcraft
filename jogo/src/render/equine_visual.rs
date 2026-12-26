//! Original voxel variant geometry using the player's exact local sheets
//! if available. No protected assets are embedded. The UV box nets are
//! authored here; this is not a claim of exact client-model parity.
use super::*;
use crate::{equine_cargo::Species,horse::HorseRecord};
fn kind_index(s:Species)->u32{match s{Species::Donkey=>0,Species::Mule=>1,Species::Skeleton=>2,Species::Zombie=>3}}
fn tint(s:Species)->[f32;3]{match s{Species::Donkey=>[0.58,0.57,0.52],Species::Mule=>[0.51,0.31,0.19],Species::Skeleton=>[0.89,0.85,0.73],Species::Zombie=>[0.41,0.56,0.26]}}
#[allow(clippy::too_many_arguments)]
fn skin_box(out:&mut Vec<GpuVertex>,body:&HorseRecord,pivot:Vec3,min:Vec3,max:Vec3,pitch:f32,scale:f32,tile:Option<u32>,tint:[f32;3],net:[f32;5],light:[f32;2]){
    let (sy,cy)=body.yaw.sin_cos();let o=body.pos+Vec3::new(pivot.x*cy+pivot.z*sy,pivot.y,-pivot.x*sy+pivot.z*cy)*scale;
    let begin=out.len();let layer=tile.map_or(crate::texture::TILE_WOOL,|n|n as u16);
    push_box_rot_tiles(out,o,min*scale,max*scale,body.yaw,pitch,0.,[layer;6],if tile.is_some(){[1.;3]}else{tint},light);
    if tile.is_none(){return}
    let [x,y,w,h,d]=net; // box-net in native 64px sheet coordinates
    let rects=[
        [x+d,y,x+d+w,y+d],[x+d+w,y,x+d+2.*w,y+d],
        [x+d,y+d,x+d+w,y+d+h],[x+2.*d+w,y+d,x+2.*d+2.*w,y+d+h],
        [x,y+d,x+d,y+d+h],[x+d+w,y+d,x+2.*d+w,y+d+h],
    ];
    for (face,vs) in out[begin..].chunks_exact_mut(6).enumerate(){
        let [x0,y0,x1,y1]=rects[face];let lo=[(x0+0.5)/64.,(y0+0.5)/64.];let hi=[(x1-0.5)/64.,(y1-0.5)/64.];
        for v in vs{v.uv=[lo[0]+v.uv[0]*(hi[0]-lo[0]),lo[1]+v.uv[1]*(hi[1]-lo[1])];}
    }
}
pub(super) fn vertices(out:&mut Vec<GpuVertex>,h:&HorseRecord,kind:Species,chested:bool,scale:f32,phase:f32,amount:f32,start:Option<u32>,light:[f32;2]){
    if h.health<=0.||!scale.is_finite()||scale<=0.{return;}
    let tile=start.map(|n|n+kind_index(kind));let color=tint(kind);
    let height=kind.height()/1.6;let sk=kind==Species::Skeleton;
    let v=|x,y,z|Vec3::new(x,y*height,z);
    let mut block=|p:[f32;3],a:[f32;3],b:[f32;3],pitch:f32,net:[f32;5]|{
        skin_box(out,h,v(p[0],p[1],p[2]),v(a[0],a[1],a[2]),v(b[0],b[1],b[2]),pitch,scale,tile,color,net,light);
    };
    if sk{
        block([0.,0.,0.],[-0.105,0.83,-0.62],[0.105,1.05,0.68],0.,[0.,32.,10.,10.,22.]);
        for z in [-0.49,-0.30,-0.11,0.08,0.27,0.46]{
            block([0.,0.,z],[-0.32,0.78,-0.045],[0.32,0.88,0.045],0.,[48.,21.,4.,11.,4.]);
        }
    }else{
        block([0.,0.,0.],[-0.32,0.65,-0.61],[0.32,1.23,0.66],0.,[0.,32.,10.,10.,22.]);
    }
    block([0.,0.,0.],[-0.15,1.00,-0.64],[0.15,1.49,-0.24],0.,[0.,35.,4.,12.,7.]);
    block([0.,0.,0.],[-0.19,1.28,-0.94],[0.19,1.58,-0.52],0.,[0.,13.,6.,5.,7.]);
    block([0.,0.,0.],[-0.145,1.24,-1.04],[0.145,1.41,-0.77],0.,[0.,0.,4.,5.,5.]);
    let long=matches!(kind,Species::Donkey|Species::Mule);
    for x in [-0.12,0.12]{
        block([x,1.53,-0.56],[-0.055,0.,-0.045],[0.055,if long{0.37}else{0.21},0.045],0.,[26.,0.,2.,7.,1.]);
    }
    for (i,(x,z)) in [(-0.21,-0.43),(0.21,-0.43),(-0.21,0.47),(0.21,0.47)].into_iter().enumerate(){
        let swing=phase.sin()*amount.clamp(0.,0.5)*if i==0||i==3{1.}else{-1.};
        let w=if sk{0.055}else{0.10};
        block([x,0.70,z],[-w,-0.69,-w],[w,0.04,w],swing,[48.,21.,4.,11.,4.]);
    }
    block([0.,1.13,0.65],[-0.085,-0.57,-0.08],[0.085,0.04,0.08],-0.25,[42.,36.,3.,14.,4.]);
    // Equipment is not part of the hide sheet. Reuse native block art
    // and saddle-colored voxels, at the same baby/body transform.
    if chested&&kind.supports_chest(){
        for x in [-0.43,0.43]{
            push_box_yaw_tiles(out,h.pos,v(x-0.16,0.72,0.03)*scale,v(x+0.16,1.15,0.46)*scale,h.yaw,
                [crate::texture::TILE_CHEST_TOP,crate::texture::TILE_CHEST_TOP,crate::texture::TILE_CHEST_SIDE,crate::texture::TILE_CHEST_SIDE,crate::texture::TILE_CHEST_SIDE,crate::texture::TILE_CHEST_SIDE],
                [1.;3],light);
        }
    }
    if h.saddled{
        push_box(out,h.pos,v(-0.34,1.19,-0.13)*scale,v(0.34,1.30,0.29)*scale,h.yaw,crate::texture::TILE_WOOL,crate::texture::TILE_WOOL,[0.38,0.19,0.09],light);
    }
}
#[cfg(test)]
#[test]
fn equine_visual_species_shape_long_ears_cargo_and_baby(){
    let h=HorseRecord{id:1,pos:Vec3::ZERO,yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    let mut adult=Vec::new();vertices(&mut adult,&h,Species::Donkey,false,1.,0.,0.,Some(1317),[1.,0.]);
    let mut chested=Vec::new();vertices(&mut chested,&h,Species::Donkey,true,1.,0.,0.,Some(1317),[1.,0.]);
    assert_eq!(chested.len(),adult.len()+72);assert!(chested[..adult.len()].iter().zip(&adult).all(|(a,b)|a.position==b.position&&a.uv==b.uv));
    assert!(adult.iter().all(|v|v.tile==1317&&v.uv.iter().all(|x|x.is_finite()&&*x>0.&&*x<1.)));
    let mut baby=Vec::new();vertices(&mut baby,&h,Species::Donkey,false,0.5,0.,0.,Some(1317),[1.,0.]);assert_eq!(baby.len(),adult.len());
    assert!(adult.iter().zip(&baby).all(|(a,b)|a.position.into_iter().zip(b.position).all(|(x,y)|(x*0.5-y).abs()<1e-6)));
    let mut walked=Vec::new();vertices(&mut walked,&h,Species::Donkey,false,1.,0.7,0.35,Some(1317),[1.,0.]);assert!(walked.iter().zip(&adult).any(|(a,b)|a.position!=b.position));
    let mut skeleton=Vec::new();vertices(&mut skeleton,&h,Species::Skeleton,true,1.,0.,0.,Some(1317),[1.,0.]);
    assert!(skeleton.len()>adult.len());assert!(skeleton.iter().all(|v|v.tile==1319));
    assert!(adult.iter().map(|v|v.position[1]).fold(0.,f32::max)>1.6);
    println!("EQUINE_VISUAL_CORE_OK donkey_long_ears=1 chest_additional_72=1 baby_scale=1 gait=1 skeleton_distinct=1 uv_bounded=1");
}
#[cfg(test)]
#[test]
#[ignore="software GPU, not Acer benchmark or user's screen"]
fn equine_actual_gpu_original_variants(){
    use wgpu::*;
    use crate::math::{mat_mul,perspective,view_matrix};
    let mut u=Uniforms::zeroed();u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
    u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
    let eye=Vec3::new(2.2,1.5,-3.2);let target=Vec3::new(0.,0.85,0.);
    u.mvp=mat_mul(perspective(0.72,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
    let sheets=crate::texpack::fallback_equine_sheets();let start=crate::texture::atlas_layers();
    let rig_test::Scene{device,queue,format,opaque,ib,..}=rig_test::scene_with_extra(&u,&sheets);
    let width=256u32;let height=256u32;
    let texture=device.create_texture(&TextureDescriptor{label:None,size:Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=texture.create_view(&Default::default());let depth=Gfx::make_depth(&device,width,height);
    let vb=device.create_buffer(&BufferDescriptor{label:None,size:131072,usage:BufferUsages::VERTEX|BufferUsages::COPY_DST,mapped_at_creation:false});
    let body=HorseRecord{id:1,pos:Vec3::ZERO,yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    let mut images=Vec::new();
    for(kind,chested)in[(Species::Donkey,false),(Species::Donkey,true),(Species::Mule,true),(Species::Skeleton,false),(Species::Zombie,false)]{
        let mut verts=Vec::new();vertices(&mut verts,&body,kind,chested,1.,0.,0.,Some(start),[1.,0.]);
        queue.write_buffer(&vb,0,bytemuck::cast_slice(&verts));let mut e=device.create_command_encoder(&Default::default());
        { let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&opaque);pass.set_bind_group(0,&ib,&[]);pass.set_vertex_buffer(0,vb.slice(..));pass.draw(0..verts.len()as u32,0..1); }
        let b=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(width*height*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&texture,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:&b,layout:ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},Extent3d{width,height,depth_or_array_layers:1});
        queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();b.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
        let image=b.slice(..).get_mapped_range().to_vec();b.unmap();assert!(image.chunks_exact(4).filter(|p|p[0]!=0||p[1]!=0||p[2]!=0).count()>100);images.push(image);
    }
    for i in 0..images.len(){for j in i+1..images.len(){assert_ne!(images[i],images[j]);}}
    println!("EQUINE_GPU_OK actual_world_shader=1 five_distinct=1 chest_visible=1 original_fallback=1 no_acer_claim=1");
}
