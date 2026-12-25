use super::super::*;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
fn make_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    blend: wgpu::BlendState,
    depth_write: bool,
    cull: Option<wgpu::Face>,
) -> wgpu::RenderPipeline {
    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0=>Float32x3,1=>Float32x3,2=>Float32x4,3=>Float32x2,4=>Uint32,5=>Float32x2],
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("QA entity-only variation"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: "vs_main",
            compilation_options: Default::default(),
            buffers: &[vertex_layout],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: "fs_main",
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: cull,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: depth_write,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

#[test]
#[ignore = "manual software Vulkan comparison"]
fn umbra_offscreen() {
    use wgpu::*;
    let instance = Instance::new(InstanceDescriptor {
        backends: util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),
        ..Default::default()
    });
    let adapter =
        pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).unwrap();
    let caps = adapter.limits();
    let info = adapter.get_info();
    let integrated_layers = crate::texture::atlas_layers();
    assert!(caps.max_texture_array_layers >= integrated_layers);
    let mut limits = Limits::downlevel_defaults().using_resolution(caps.clone());
    limits.max_texture_array_layers = integrated_layers;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &DeviceDescriptor {
            label: Some("QA entity actual render"),
            required_features: Features::empty(),
            required_limits: limits,
            memory_hints: MemoryHints::default(),
        },
        None,
    ))
    .unwrap();

    let combined = crate::texture::generate_atlas();

    let make_atlas = |name: &str, n: u32, bytes: &[u8]| {
        let tex = device.create_texture(&TextureDescriptor {
            label: Some(name),
            size: Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: n,
            },
            mip_level_count: 7,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut scratch = crate::texture::MipScratch::new();
        for tile in 0..n as u16 {
            scratch.visit(bytes, tile, |level, side, pixels| {
                queue.write_texture(
                    ImageCopyTexture {
                        texture: &tex,
                        mip_level: level,
                        origin: Origin3d {
                            x: 0,
                            y: 0,
                            z: tile as u32,
                        },
                        aspect: TextureAspect::All,
                    },
                    pixels,
                    ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(side * 4),
                        rows_per_image: Some(side),
                    },
                    Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                );
            });
        }
        tex.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        })
    };
    let iv = make_atlas("oracle integrated", integrated_layers, &combined);

    let sampler = Gfx::make_atlas_sampler(&device, GraphicsPreset::default().settings());
    let shadow = Gfx::make_shadow_view(&device, 32);
    let shadow_sampler = Gfx::make_shadow_sampler(&device, GraphicsPreset::default().settings());
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    u.mvp = [
        [0.18, 0., 0., 0.],
        [0., 0.16, 0., 0.],
        [0., 0., -0.1, 0.],
        [0., -0.28, 0.5, 1.],
    ];
    if portrait {
        u.mvp = [
            [0.18, 0., 0., 0.],
            [0., 0.384, 0., 0.],
            [0., 0., -0.1, 0.],
            [0., -0.75, 0.5, 1.],
        ];
    }
    u.light_mvp = u.mvp;
    u.camera_pos = [0., 0., 2., 100.];
    u.fog_color = [0.15, 0.2, 0.3, 200.];
    u.light_color = [1., 1., 1., 1.];
    u.sun_dir = [0., 1., 0., 0.];
    u.anim_params = [0., 1., 0., 0.];
    u.water_sprite_layers = water_sprite_layers(0);
    let ub = device.create_buffer_init(&BufferInitDescriptor {
        label: None,
        contents: bytemuck::bytes_of(&u),
        usage: BufferUsages::UNIFORM,
    });
    let format = TextureFormat::Rgba8UnormSrgb;
    let original_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            BindGroupLayoutEntry {
                binding: 1,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: true },
                    view_dimension: TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            BindGroupLayoutEntry {
                binding: 2,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Sampler(SamplerBindingType::Filtering),
                count: None,
            },
            BindGroupLayoutEntry {
                binding: 3,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Depth,
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            BindGroupLayoutEntry {
                binding: 4,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Sampler(SamplerBindingType::Comparison),
                count: None,
            },
        ],
    });
    let world_bind = |atlas: &TextureView| {
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &original_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: ub.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(atlas),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(&shadow),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::Sampler(&shadow_sampler),
                },
            ],
        })
    };
    let ib = world_bind(&iv);
    let pl = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[&original_layout],
        push_constant_ranges: &[],
    });
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(crate::shaders::world_shader().into()),
    });
    let mut rig = umbra::Renderer::new(&device, format, &pl);
    let opaque = make_pipeline(
        &device,
        format,
        &pl,
        &module,
        BlendState::REPLACE,
        true,
        Some(Face::Back),
    );
    let mut app = App::build(AudioEngine::silent_for_test);
    app.player.pos = Vec3::new(0., 0., -6.);
    let point = Vec3::ZERO;
    let mut mob = Mob::new(MobKind::Enderman, point, 9);
    mob.yaw = std::f32::consts::PI;
    mob.vel.x = 2.;
    let (width, height): (u32, u32) = if portrait { (1536, 720) } else { (512, 512) };
    let tex = device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&TextureViewDescriptor::default());
    let depth = Gfx::make_depth(&device, width, height);
    let vb = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 648 * 9 * std::mem::size_of::<GpuVertex>() as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut vertices = Vec::with_capacity(648 * 9);
    println!("Adapter {:?}", info);
    for run in if portrait { 1..2 } else { 0..12 } {
        let new = run % 2 == 1;
        let start = Instant::now();
        for frame in if portrait { 0..2 } else { 0..100 } {
            vertices.clear();
            app.umbra.borrow_mut().clear();
            for i in 0..if portrait { 3 } else { 9 } {
                mob.id = i + 1;
                mob.walk_phase = frame as f32 * 0.055 + i as f32;
                mob.pos = Vec3::new(
                    ((i % 3) as f32 - 1.) * 3.65,
                    ((i / 3) as f32 - 1.) * 4.15,
                    0.,
                );
                mob.aggro_timer = if i % 3 == 1 { 10. } else { 0. };
                if portrait {
                    mob.pos = Vec3::new((i as f32 - 1.) * 3.55, 0., 0.);
                    mob.yaw = std::f32::consts::PI + [0.24, 0., -0.78][i as usize];
                    mob.vel = Vec3::ZERO;
                    app.umbra.borrow_mut().add(
                        &mob,
                        app.player.eye(),
                        frame as f32,
                        [1., 0.],
                        false,
                        i == 2,
                        &mut vertices,
                    );
                } else if new {
                    app.umbra_instance(&mob, frame as f32 / 60., &mut vertices);
                } else {
                    app.mob_vertices(&mut vertices, &mob);
                }
            }
            if new {
                rig.upload(&queue, &app.umbra.borrow());
            }
            if !vertices.is_empty() {
                queue.write_buffer(&vb, 0, bytemuck::cast_slice(&vertices));
            }
            let mut e = device.create_command_encoder(&Default::default());
            {
                let mut pass = e.begin_render_pass(&RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Clear(Color {
                                r: 0.11,
                                g: 0.135,
                                b: 0.18,
                                a: 1.,
                            }),
                            store: StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &depth,
                        depth_ops: Some(Operations {
                            load: LoadOp::Clear(1.),
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                if new {
                    rig.draw(&mut pass, &ib);
                }
                if !vertices.is_empty() {
                    pass.set_pipeline(&opaque);
                    pass.set_bind_group(0, &ib, &[]);
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.draw(0..vertices.len() as u32, 0..1);
                }
            }
            queue.submit([e.finish()]);
            device.poll(Maintain::Wait);
        }
        if !portrait {
            println!(
                "run {run} new {new} fps {}",
                100. / start.elapsed().as_secs_f64()
            );
        }
    }

    let read = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut e = device.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(
        ImageCopyTexture {
            texture: &tex,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        ImageCopyBuffer {
            buffer: &read,
            layout: ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([e.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    read.slice(..).map_async(MapMode::Read, move |r| {
        tx.send(r).unwrap();
    });
    device.poll(Maintain::Wait);
    rx.recv().unwrap().unwrap();
    let image = read.slice(..).get_mapped_range();
    assert!(
        image
            .chunks_exact(4)
            .filter(|p| p[2] > 180 && p[1] < 100)
            .count()
            > 50
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
