//! Prova offscreen; não contém nem exporta textura de Minecraft.
use bytemuck::{Pod, Zeroable};
use jogo_voxel::{
    block::{AIR, STONE},
    cat_qa::{use_cat, visual::atlas::CatAtlas, Cat, CatUse, PlayerUse},
    chunk::{Chunk, ChunkPos},
    item::{Inventory, ItemRegistry, ItemStack, ITEM_COD},
    math::{IVec3, Vec3},
    survival::GameMode,
    texture::{tile_mip, MIP_LEVELS, TILE_SIZE},
    world::World,
};
use std::{
    num::{NonZeroU32, NonZeroU64},
    path::Path,
};
use wgpu::{util::DeviceExt, *};

const WIDTH: u32 = 128;
const HEIGHT: u32 = 96;
const ROW: u32 = WIDTH * 4; // múltiplo de COPY_BYTES_PER_ROW_ALIGNMENT
const CLEAR: [u8; 4] = [8, 11, 19, 255];
const SHADER: &str = r#"
@group(0) @binding(0) var image: texture_2d_array<f32>;
@group(0) @binding(1) var texels: sampler;
struct Output {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) tile: u32,
};
@vertex fn vs(@location(0) clip: vec3f, @location(1) uv: vec2f, @location(2) tile: u32) -> Output {
    return Output(vec4f(clip, 1.0), uv, tile);
}
@fragment fn fs(in: Output) -> @location(0) vec4f {
    let color = textureSampleGrad(image, texels, in.uv, i32(in.tile), dpdx(in.uv), dpdy(in.uv));
    if color.a < 0.5 { discard; }
    return color;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Point {
    clip: [f32; 3],
    uv: [f32; 2],
    tile: u32,
}
const ATTRIBUTES: [VertexAttribute; 3] = vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Uint32];

fn points(cat: &Cat, atlas: &CatAtlas) -> Vec<Point> {
    let camera = Vec3::new(1.8, 1.2, -2.3);
    let center = Vec3::new(0., 0.34, 0.08);
    let front = (center - camera).normalized();
    let right = front.cross(Vec3::new(0., 1., 0.)).normalized();
    let up = right.cross(front);
    atlas
        .triangles(cat, 0., true)
        .unwrap()
        .map(|v| {
            let p = v.position - cat.pos() - center;
            Point {
                clip: [
                    p.dot(right) * 2.23 * HEIGHT as f32 / WIDTH as f32,
                    p.dot(up) * 2.23,
                    0.5 + p.dot(front) * 0.35,
                ],
                uv: v.uv,
                tile: u32::from(atlas.tile()),
            }
        })
        .collect()
}

fn world_cat() -> (World, [Cat; 1], PlayerUse) {
    let mut world = World::new(77);
    world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    world.set_block_quiet(IVec3::new(3, 19, 4), STONE);
    let cat = Cat::spawn(&world, NonZeroU32::new(1).unwrap(), IVec3::new(3, 20, 4)).unwrap();
    let input = PlayerUse {
        player: NonZeroU64::new(1).unwrap(),
        mode: GameMode::Survival,
        eye: Vec3::new(3.5, 20.45, 1.5),
        direction: Vec3::new(0., 0., 1.),
        reach: 4.,
    };
    (world, [cat], input)
}

fn extent(width: u32, height: u32, depth: u32) -> Extent3d {
    Extent3d {
        width,
        height,
        depth_or_array_layers: depth,
    }
}

struct SceneGpu {
    device: Device,
    queue: Queue,
    pipe: RenderPipeline,
    bind: BindGroup,
    color: Texture,
    depth: Texture,
}
impl SceneGpu {
    fn new(atlas: &[u8], layers: u32) -> Result<Self, String> {
        let instance = Instance::new(InstanceDescriptor {
            backends: wgpu::util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),
            ..Default::default()
        });
        let adapter =
            pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
                .ok_or("nenhum adaptador wgpu para a bancada")?;
        let (device, queue) = pollster::block_on(adapter.request_device(
            &DeviceDescriptor {
                label: Some("QA gato offscreen"),
                required_features: Features::empty(),
                required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
                memory_hints: MemoryHints::default(),
            },
            None,
        ))
        .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        println!(
            "CAT_GPU_ADAPTER backend={:?} type={:?} name={}",
            info.backend, info.device_type, info.name
        );
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("atlas QA gato"),
            size: extent(TILE_SIZE, TILE_SIZE, layers),
            mip_level_count: MIP_LEVELS,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for layer in 0..layers {
            for level in 0..MIP_LEVELS {
                let (side, rgba) = tile_mip(atlas, layer as u16, level);
                queue.write_texture(
                    ImageCopyTexture {
                        texture: &texture,
                        mip_level: level,
                        origin: Origin3d {
                            x: 0,
                            y: 0,
                            z: layer,
                        },
                        aspect: TextureAspect::All,
                    },
                    &rgba,
                    ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(side * 4),
                        rows_per_image: Some(side),
                    },
                    extent(side, side, 1),
                );
            }
        }
        let atlas = texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = device.create_sampler(&SamplerDescriptor::default());
        let code = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("sonda de atlas QA"),
            source: ShaderSource::Wgsl(SHADER.into()),
        });
        let color = device.create_texture(&TextureDescriptor {
            label: Some("QA cor"),
            size: extent(WIDTH, HEIGHT, 1),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = device.create_texture(&TextureDescriptor {
            label: Some("QA profundidade"),
            size: extent(WIDTH, HEIGHT, 1),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Depth24Plus,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let pipe = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("QA modelo do gato"),
            layout: None,
            vertex: VertexState {
                module: &code,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Point>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                }],
            },
            fragment: Some(FragmentState {
                module: &code,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth24Plus,
                depth_write_enabled: true,
                depth_compare: CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: Some("atlas e sampler QA"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&atlas),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            pipe,
            bind,
            color,
            depth,
        })
    }

    fn draw(&self, points: &[Point]) -> Result<Vec<u8>, String> {
        let src = self.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("gato"),
            contents: bytemuck::cast_slice(points),
            usage: BufferUsages::VERTEX,
        });
        let dst = self.device.create_buffer(&BufferDescriptor {
            label: Some("QA readback"),
            size: u64::from(ROW * HEIGHT),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        let color = self.color.create_view(&TextureViewDescriptor::default());
        let depth = self.depth.create_view(&TextureViewDescriptor::default());
        let clear = CLEAR.map(|byte| f64::from(byte) / 255.);
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("QA gato"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &color,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color {
                            r: clear[0],
                            g: clear[1],
                            b: clear[2],
                            a: clear[3],
                        }),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, src.slice(..));
            pass.draw(0..points.len() as u32, 0..1);
        }
        enc.copy_texture_to_buffer(
            ImageCopyTexture {
                texture: &self.color,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            ImageCopyBuffer {
                buffer: &dst,
                layout: ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(ROW),
                    rows_per_image: Some(HEIGHT),
                },
            },
            extent(WIDTH, HEIGHT, 1),
        );
        self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let view = dst.slice(..);
        view.map_async(MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device.poll(Maintain::Wait);
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let bytes = view.get_mapped_range().to_vec();
        dst.unmap();
        Ok(bytes)
    }
}

fn report(pixels: &[u8]) -> (usize, usize, usize) {
    let mut rows = [0; HEIGHT as usize];
    let (mut red, mut blue) = (0, 0);
    for (at, p) in pixels.chunks_exact(4).enumerate() {
        if p == CLEAR {
            continue;
        }
        let row = at / WIDTH as usize;
        rows[row] += 1;
        // Camada vizinha é verde. O gato precisa sair da camada azul/vermelha.
        assert!(p[1] < p[0].max(p[2]), "cor vizinha lida: {p:?}");
        if p[0] > p[2] {
            red += 1;
        } else {
            blue += 1;
        }
    }
    (red, blue, rows.into_iter().filter(|&n| n > 0).count())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let jar = args
        .next()
        .ok_or("informe apenas o JAR sintético de QA gerado pela ferramenta")?;
    if args.next().is_some() {
        return Err("use apenas um caminho de fixture".into());
    }
    let mut pages = [0, 255, 0, 255].repeat((TILE_SIZE * TILE_SIZE) as usize);
    let atlas = CatAtlas::append(&mut pages, 2, 0, true, Some(Path::new(&jar)))?
        .ok_or("sem camada de gato")?;
    assert_eq!(atlas.tile(), 1);
    let gpu = SceneGpu::new(&pages, 2)?;
    let (mut world, mut cats, input) = world_cat();
    let standing = gpu.draw(&points(&cats[0], &atlas))?;
    let mut hand = Inventory::new();
    hand.slots[0] = Some(ItemStack::new(&ItemRegistry::new(), ITEM_COD, 2));
    let wall = IVec3::new(3, 20, 3);
    world.set_block_quiet(wall, STONE);
    assert_eq!(
        use_cat(&world, &mut cats, &mut hand, input, || 0),
        CatUse::Ignored
    );
    assert_eq!(hand.slots[0].unwrap().count, 2);
    world.set_block_quiet(wall, AIR);
    assert_eq!(
        use_cat(&world, &mut cats, &mut hand, input, || 0),
        CatUse::Tamed(cats[0].id())
    );
    assert_eq!(hand.slots[0].unwrap().count, 1);
    let seated = gpu.draw(&points(&cats[0], &atlas))?;
    let a = report(&standing);
    let b = report(&seated);
    assert!(
        a.0 > 40 && a.1 > 40 && b.0 > 40 && b.1 > 40,
        "cores faltando: {a:?} {b:?}"
    );
    let different = standing
        .chunks_exact(4)
        .zip(seated.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        different > 100 && a.2 > b.2,
        "poses indistintas: {a:?} {b:?} pixels diferentes={different}"
    );
    hand.slots[0] = None;
    assert_eq!(
        use_cat(&world, &mut cats, &mut hand, input, || 0),
        CatUse::OrderedSit(false)
    );
    assert_eq!(gpu.draw(&points(&cats[0], &atlas))?, standing);
    println!(
        "CAT_GPU_FRAME_OK stand={} sit={} heights={},{} changed={different}",
        a.0 + a.1,
        b.0 + b.1,
        a.2,
        b.2
    );
    Ok(())
}
