//! Teste offscreen de upload parcial, sem janela nem assets. Não é usado pelo App.
use bytemuck::{Pod, Zeroable};
use jogo_voxel::{
    block::{AIR, STONE, WATER},
    chunk::ChunkPos,
    jobs::{MeshPool, PartialBase, PartialResult},
    math::IVec3,
    mesh_publication_probe::{MeshPublicationProbe, Outcome, Ticket, Work},
    meshing::{mesh_snapshot_sections, ChunkSnapshot, Mesh, Vertex},
    occlusion::{Connectivity, SECTIONS_PER_CHUNK},
    world::World,
};
use std::{
    sync::{mpsc::channel, Arc},
    time::Duration,
};
use wgpu::{util::DeviceExt, *};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 4],
    uv: [f32; 2],
    tile: u32,
    light: [f32; 2],
}

impl From<&Vertex> for GpuVertex {
    fn from(v: &Vertex) -> Self {
        Self {
            position: v.position,
            normal: v.normal,
            color: v.color,
            uv: v.uv,
            tile: v.tile,
            light: v.light,
        }
    }
}

fn quad_bytes(mesh: &Mesh) -> [Vec<u8>; 4] {
    let vertices = |vertices: &[Vertex]| {
        let packed: Vec<_> = vertices.iter().map(GpuVertex::from).collect();
        bytemuck::cast_slice(&packed).to_vec()
    };
    [
        vertices(&mesh.vertices),
        bytemuck::cast_slice(&mesh.indices).to_vec(),
        vertices(&mesh.transparent_vertices),
        bytemuck::cast_slice(&mesh.transparent_indices).to_vec(),
    ]
}

type Section = [Option<Arc<Buffer>>; 4];

struct GpuChunk {
    ticket: Option<Ticket>,
    sections: [Section; SECTIONS_PER_CHUNK],
    connectivity: [Connectivity; SECTIONS_PER_CHUNK],
    version: u64,
}

impl Default for GpuChunk {
    fn default() -> Self {
        Self {
            ticket: None,
            sections: Default::default(),
            connectivity: [0; SECTIONS_PER_CHUNK],
            version: 0,
        }
    }
}

impl GpuChunk {
    fn apply(
        &mut self,
        d: &Device,
        target: Ticket,
        work: Work,
        edits: &[Option<Mesh>],
        connectivity: [Connectivity; SECTIONS_PER_CHUNK],
        inject_invalid: bool,
    ) -> bool {
        if edits.len() != SECTIONS_PER_CHUNK
            || match work {
                Work::Full => edits.iter().any(Option::is_none),
                Work::Delta { base } => self.ticket != Some(base),
            }
        {
            return false;
        }

        d.push_error_scope(ErrorFilter::Validation);
        let staged = edits
            .iter()
            .map(|edit| {
                edit.as_ref().map(|mesh| {
                    let bytes = quad_bytes(mesh);
                    std::array::from_fn(|i| {
                        let usage = if i % 2 == 0 {
                            BufferUsages::VERTEX
                        } else {
                            BufferUsages::INDEX
                        };
                        (!bytes[i].is_empty()).then(|| {
                            Arc::new(d.create_buffer_init(&util::BufferInitDescriptor {
                                label: Some("section QA"),
                                contents: &bytes[i],
                                usage: usage | BufferUsages::COPY_SRC,
                            }))
                        })
                    })
                })
            })
            .collect::<Vec<Option<Section>>>();
        if inject_invalid {
            let _ = d.create_buffer(&BufferDescriptor {
                label: Some("QA validation control"),
                size: 4,
                usage: BufferUsages::MAP_READ | BufferUsages::INDEX,
                mapped_at_creation: false,
            });
        }
        if pollster::block_on(d.pop_error_scope()).is_some() {
            return false;
        }

        for (i, replacement) in staged.into_iter().enumerate() {
            if let Some(section) = replacement {
                self.sections[i] = section;
            }
        }
        self.connectivity = connectivity;
        self.ticket = Some(target);
        self.version += 1;
        true
    }

    fn drop_buffers(&mut self) {
        *self = Self {
            version: self.version + 1,
            ..Self::default()
        };
    }
}

fn download(d: &Device, q: &Queue, b: &Buffer) -> Vec<u8> {
    let read = d.create_buffer(&BufferDescriptor {
        label: Some("QA readback"),
        size: b.size(),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut cmd = d.create_command_encoder(&Default::default());
    cmd.copy_buffer_to_buffer(b, 0, &read, 0, b.size());
    q.submit([cmd.finish()]);
    let (tx, rx) = channel();
    read.slice(..).map_async(MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    d.poll(Maintain::Wait);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let data = read.slice(..).get_mapped_range().to_vec();
    read.unmap();
    data
}

fn main() {
    let instance = Instance::new(InstanceDescriptor {
        backends: util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
        .expect("bancada exige adaptador offscreen");
    let info = adapter.get_info();
    println!(
        "MESH_GPU_ADAPTER backend={:?} type={:?} name={}",
        info.backend, info.device_type, info.name
    );
    let (device, queue) = pollster::block_on(adapter.request_device(
        &DeviceDescriptor {
            label: Some("QA Mesh"),
            required_features: Features::empty(),
            required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: MemoryHints::default(),
        },
        None,
    ))
    .unwrap();

    let mut gate = MeshPublicationProbe::<PartialBase>::default();
    let mut gpu = GpuChunk::default();
    let mut pool = MeshPool::new(2);
    let mut world = World::new(68);
    let cp = ChunkPos::new(0, 0);
    let capture = |w: &World| ChunkSnapshot::capture_world(w.chunk(cp).unwrap(), w, None);
    let registry = Arc::new(world.registry.clone());
    let clear = [
        IVec3::new(8, 15, 8),
        IVec3::new(8, 16, 8),
        IVec3::new(10, 16, 8),
    ];
    for (pos, block) in clear.into_iter().zip([STONE, STONE, WATER]) {
        world.set_block_quiet(pos, block);
    }
    world.set_block_quiet(IVec3::new(8, 80, 8), STONE);
    let submit = |pool: &mut MeshPool, t: Ticket, w: &World, base: Option<PartialBase>| {
        pool.submit_partial(t, Arc::new(capture(w)), Arc::clone(&registry), None, base)
            .unwrap()
    };
    let receive = |rx: std::sync::mpsc::Receiver<PartialResult>| {
        rx.recv_timeout(Duration::from_secs(10)).unwrap()
    };
    let push = |gpu: &mut GpuChunk,
                gate: &mut MeshPublicationProbe<PartialBase>,
                r: PartialResult,
                fail| {
        gate.publish(r.ticket, r.work, gpu.ticket, r.next, || {
            gpu.apply(&device, r.ticket, r.work, &r.sections, r.connectivity, fail)
        })
    };

    let start = gate.enter(cp);
    assert_eq!(
        push(
            &mut gpu,
            &mut gate,
            receive(submit(&mut pool, start, &world, None)),
            false
        ),
        Outcome::Published
    );
    assert!(gpu.sections[0][0].is_some() && gpu.sections[1][2].is_some());
    let kept_buffer = gpu.sections[5][0].clone().unwrap();
    let water_buffer = gpu.sections[1][2].clone().unwrap();
    let old_bytes = download(&device, &queue, &water_buffer);
    assert!(old_bytes.len() > 0);

    let older = gate.dirty(cp).unwrap();
    let base = gate.base_for(older, gpu.ticket).unwrap().1.clone();
    let late = submit(&mut pool, older, &world, Some(base.clone()));
    for pos in clear {
        world.set_block_quiet(pos, AIR);
    }
    let next = gate.dirty(cp).unwrap();
    let patch = receive(submit(&mut pool, next, &world, Some(base.clone())));
    assert_eq!(patch.sections.iter().flatten().count(), 2);
    assert_eq!(push(&mut gpu, &mut gate, patch, false), Outcome::Published);
    assert_eq!(
        push(&mut gpu, &mut gate, receive(late), false),
        Outcome::Discarded
    );
    assert_eq!(gpu.version, 2);
    assert!(gpu.sections[0]
        .iter()
        .chain(&gpu.sections[1])
        .all(Option::is_none));
    assert!(Arc::ptr_eq(
        &kept_buffer,
        gpu.sections[5][0].as_ref().unwrap()
    ));

    let check = |gpu: &GpuChunk, world: &World| {
        let snap = capture(world);
        let expected = mesh_snapshot_sections(&snap, &registry);
        let connectivity = jogo_voxel::occlusion::connectivity_with_summaries(
            &|x, y, z| snap.block_local(x, y, z),
            &registry,
            snap.section_summaries(),
        );
        assert_eq!(gpu.connectivity, connectivity);
        gpu.sections
            .iter()
            .zip(expected)
            .map(|(parts, mesh)| {
                let expected = quad_bytes(&mesh);
                parts
                    .iter()
                    .zip(&expected)
                    .map(|(gpu, bytes)| {
                        let actual = gpu
                            .as_ref()
                            .map(|b| download(&device, &queue, b))
                            .unwrap_or_default();
                        assert_eq!(&actual, bytes);
                        actual.len()
                    })
                    .sum::<usize>()
            })
            .sum::<usize>()
    };
    let bytes = check(&gpu, &world);
    assert!(bytes > 0);

    world.set_block_quiet(clear[0], STONE);
    let failed = gate.dirty(cp).unwrap();
    let current_base = gate.base_for(failed, gpu.ticket).unwrap().1.clone();
    let patch = receive(submit(
        &mut pool,
        failed,
        &world,
        Some(current_base.clone()),
    ));
    assert_eq!(
        push(&mut gpu, &mut gate, patch, true),
        Outcome::UploadFailed
    );
    assert_eq!(gpu.ticket, Some(next));
    assert_eq!(gpu.version, 2);
    assert!(gpu.sections[0].iter().all(Option::is_none));
    assert!(gate.base_for(failed, gpu.ticket).is_none());
    let pending = receive(submit(&mut pool, failed, &world, Some(current_base)));
    gpu.drop_buffers();
    gate.lose_buffers();
    assert_eq!(push(&mut gpu, &mut gate, pending, false), Outcome::NeedFull);
    assert_eq!(gpu.version, 3);
    assert_eq!(
        push(
            &mut gpu,
            &mut gate,
            receive(submit(&mut pool, failed, &world, None)),
            false
        ),
        Outcome::Published
    );
    assert!(check(&gpu, &world) > bytes);
    println!(
        "MESH_GPU_DELTA_OK cleared=2 retained=1 late=1 rollback=1 rebuilt=1 matching_bytes={bytes}"
    );
}
