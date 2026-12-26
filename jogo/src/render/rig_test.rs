use super::*;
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

pub(super) struct Scene {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    pub pl: wgpu::PipelineLayout,
    pub layout: wgpu::BindGroupLayout,
    pub opaque: wgpu::RenderPipeline,
    pub ib: wgpu::BindGroup,
    pub ub: wgpu::Buffer,
}
pub(super) fn scene(u: &Uniforms) -> Scene {
    use wgpu::*;
    let instance = Instance::new(InstanceDescriptor {
        backends: util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),
        ..Default::default()
    });
    let hardware=std::env::var_os("ASTRA_HARDWARE_BENCH").is_some();
    let adapter=if hardware{
        pollster::block_on(instance.request_adapter(&RequestAdapterOptions{
            power_preference:PowerPreference::HighPerformance,force_fallback_adapter:false,compatible_surface:None,
        })).expect("No real high performance hardware adapter")
    }else{pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).unwrap()};
    let caps = adapter.limits();
    let info = adapter.get_info();
    if hardware{assert_eq!(info.device_type,DeviceType::DiscreteGpu,"Hardware comparator requires a real discrete GPU, never a software adapter");println!("RIG_HARDWARE_ADAPTER name={} vendor={:#06x} device={:#06x} backend={:?} driver={} type={:?}",info.name,info.vendor,info.device,info.backend,info.driver,info.device_type);}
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

    let sampler = Gfx::make_atlas_sampler(&device, GraphicsPreset::Bonito.settings());
    let shadow = Gfx::make_shadow_view(&device, 32);
    let shadow_sampler = Gfx::make_shadow_sampler(&device, GraphicsPreset::Bonito.settings());
    let ub = device.create_buffer_init(&BufferInitDescriptor {
        label: None,
        contents: bytemuck::bytes_of(u),
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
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
    let opaque = make_pipeline(
        &device,
        format,
        &pl,
        &module,
        BlendState::REPLACE,
        true,
        Some(Face::Back),
    );
    println!("Adapter {:?}", info);
    Scene {
        device,
        queue,
        format,
        pl,
        layout: original_layout,
        opaque,
        ib,
        ub,
    }
}
