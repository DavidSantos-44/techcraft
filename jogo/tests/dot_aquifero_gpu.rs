//! Valida pixels do shader de mundo real. Texturas são cores de teste.
#![cfg(feature = "render")]
use bytemuck::{Pod, Zeroable};
use wgpu::{util::DeviceExt, *};

const SIDE: u32 = 64;
const ROW: u32 = SIDE * 4;
const TARGET: TextureFormat = TextureFormat::Rgba8UnormSrgb;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Point {
    pos: [f32; 3],
    normal: [f32; 3],
    color: [f32; 4],
    uv: [f32; 2],
    tile: u32,
    light: [f32; 2],
}
const ATTRS: [VertexAttribute; 6] = vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 4 => Uint32, 5 => Float32x2
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Scene {
    projection: [[f32; 4]; 4],
    light_projection: [[f32; 4]; 4],
    camera: [f32; 4],
    fog: [f32; 4],
    light: [f32; 4],
    sun: [f32; 4],
    shadow: [f32; 4],
    animation: [f32; 4],
    water: [u32; 4],
}

fn extent(width: u32, height: u32, layers: u32) -> Extent3d {
    Extent3d {
        width,
        height,
        depth_or_array_layers: layers,
    }
}

fn points() -> Vec<Point> {
    let mut out = Vec::new();
    for (i, (light, flowing)) in [
        ([0.06, 0.0], false),
        ([0.06, 0.82], false),
        ([1., 0.0], false),
        ([0.06, 0.0], true),
    ]
    .into_iter()
    .enumerate()
    {
        let x = -1. + (i as f32 + 0.5) * 0.5;
        let corners = [
            ([x - 0.20, 0., -0.65], [0., 0.]),
            ([x + 0.20, 0., -0.65], [1., 0.]),
            ([x + 0.20, 0., 0.65], [1., 1.]),
            ([x - 0.20, 0., 0.65], [0., 1.]),
        ];
        for index in [0, 1, 2, 0, 2, 3] {
            let (pos, uv) = corners[index];
            out.push(Point {
                pos,
                normal: [0., 1., 0.],
                color: [1., 1., 1., 0.8],
                uv,
                tile: u32::from(jogo_voxel::texture::TILE_WATER) | (u32::from(flowing) << 20),
                light,
            });
        }
    }
    out
}

#[test]
#[ignore = "exige adaptador wgpu; rodar explicitamente na bancada gráfica"]
fn agua_subterranea_nao_reflete_o_ceu_no_shader_de_mundo() {
    assert_eq!(std::mem::size_of::<Scene>(), 240);
    let instance = Instance::new(InstanceDescriptor {
        backends: wgpu::util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
        .expect("adaptador gráfico indisponível");
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(
        &DeviceDescriptor {
            label: Some("QA água céu/tocha"),
            required_features: Features::empty(),
            required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: MemoryHints::default(),
        },
        None,
    ))
    .unwrap();
    let scene = Scene {
        projection: [
            [1., 0., 0., 0.],
            [0.; 4],
            [0., 1., 0., 0.],
            [0., 0., 0.5, 1.],
        ],
        light_projection: [[0.; 4]; 4],
        camera: [0., 0.45, 4., 16.],
        fog: [0.75, 0.78, 0.87, 32.],
        light: [0.85, 0.90, 1.0, 1.0],
        sun: [0., 0.8, -0.6, 0.],
        shadow: [0.; 4],
        animation: [0., 1., 0., 0.],
        water: [0, 1, 0, 0],
    };
    let uniform = device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("uniformes do shader real"),
        contents: bytemuck::bytes_of(&scene),
        usage: BufferUsages::UNIFORM,
    });
    let points = device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("quatro superfícies-control"),
        contents: bytemuck::cast_slice(&points()),
        usage: BufferUsages::VERTEX,
    });
    let make_tex = |size, format, usage| {
        device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let sheet = make_tex(
        extent(1, 1, 2),
        TARGET,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    queue.write_texture(
        ImageCopyTexture {
            texture: &sheet,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        &[73, 108, 158, 213, 73, 108, 158, 213],
        ImageDataLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        extent(1, 1, 2),
    );
    let atlas = sheet.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    });
    let shadow = make_tex(
        extent(1, 1, 1),
        TextureFormat::Depth32Float,
        TextureUsages::TEXTURE_BINDING,
    );
    let shadow = shadow.create_view(&TextureViewDescriptor::default());
    let sampler = device.create_sampler(&SamplerDescriptor::default());
    let compare = device.create_sampler(&SamplerDescriptor {
        compare: Some(CompareFunction::LessEqual),
        ..Default::default()
    });
    let output = make_tex(
        extent(SIDE, SIDE, 1),
        TARGET,
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
    );
    let target = output.create_view(&TextureViewDescriptor::default());
    let sample = |source: &str| {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("shader de mundo"),
            source: ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("passe translúcido aquifero"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Point>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &ATTRS,
                }],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: TARGET,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&atlas),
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
                    resource: BindingResource::Sampler(&compare),
                },
            ],
        });
        let read = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(ROW * SIDE),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut cmds = device.create_command_encoder(&CommandEncoderDescriptor::default());
        {
            let mut pass = cmds.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.set_vertex_buffer(0, points.slice(..));
            pass.draw(0..24, 0..1);
        }
        cmds.copy_texture_to_buffer(
            ImageCopyTexture {
                texture: &output,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            ImageCopyBuffer {
                buffer: &read,
                layout: ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(ROW),
                    rows_per_image: Some(SIDE),
                },
            },
            extent(SIDE, SIDE, 1),
        );
        queue.submit([cmds.finish()]);
        let view = read.slice(..);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        view.map_async(MapMode::Read, move |r| {
            tx.send(r).unwrap();
        });
        device.poll(Maintain::Wait);
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap();
        let result = view.get_mapped_range().to_vec();
        read.unmap();
        result
    };

    let src = jogo_voxel::shaders::world_shader();
    let guarded = "let water_sun = sun_up * clamp((in.light.x - 0.06) / 0.94, 0.0, 1.0);";
    assert_eq!(src.matches(guarded).count(), 1);
    // Controle negativo: reproduz a antiga luz de céu onde não há céu.
    let legacy = sample(&src.replacen(guarded, "let water_sun = sun_up;", 1));
    let now = sample(src);
    let mut samples = [0; 4];
    let mut changed = [0; 4];
    for y in 18..46 {
        for i in 0..4 {
            for x in i * 16 + 4..i * 16 + 12 {
                let at = (y * 64 + x) * 4;
                let new = &now[at..at + 4];
                let old = &legacy[at..at + 4];
                assert!(
                    new[..3].iter().any(|v| *v > 0),
                    "não desenhou a superfície {i}"
                );
                samples[i] += 1;
                changed[i] += usize::from(new != old);
                if i == 0 {
                    assert!(
                        old[2] >= new[2] + 8,
                        "vazamento não reproduzido: {old:?}/{new:?}"
                    );
                }
                if i == 1 {
                    let cave = &now[at - 64..at - 60];
                    assert!(
                        new[0] >= cave[0] + 20,
                        "iluminação de tocha sumiu: {new:?}/{cave:?}"
                    );
                }
            }
        }
    }
    assert_eq!(samples, [224; 4]);
    assert_eq!(changed, [224, 224, 0, 0]);
    println!(
        "AQUIFERO_SHADER_GPU_OK backend={:?} pixels={} caverna={} tocha={} exterior={} corrente={}",
        info.backend,
        samples.iter().sum::<usize>(),
        changed[0],
        changed[1],
        changed[2],
        changed[3]
    );
}
