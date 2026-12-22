//! Regressão do passe real de entidades. Nenhum asset externo.
use super::*;
use crate::item::{ITEM_DIAMOND, ITEM_SHULKER_BOX, ITEM_STONE, ITEM_WHEAT};
use crate::math::{transform_point, Mat4};
use std::hint::black_box;

fn app_at(eye_base: Vec3) -> App {
    let mut app = App::build(AudioEngine::silent_for_test);
    app.screen = ShellScreen::Playing;
    app.player = Player::new(eye_base);
    app.world = World::new_dimension(61, Dimension::Infernal);
    app
}

fn camera(eye: Vec3, yaw: f32, pitch: f32, fov: f32, aspect: f32) -> Mat4 {
    let mut player = Player::new(eye);
    player.yaw = yaw;
    player.pitch = pitch;
    mat_mul(
        perspective(fov.to_radians(), aspect, 0.1, 192.),
        view_matrix(player.pos, player.look_dir()),
    )
}

fn mix(app: &mut App, count: usize, all_front: bool) {
    let ids = [ITEM_WHEAT, ITEM_DIAMOND];
    let feet = app.player.pos;
    for i in 0..count {
        let x = if all_front {
            (i % 16) as f32 * 0.33 - 2.5
        } else {
            (i % 16) as f32 * 2.15 - 16.0
        };
        let z = if all_front {
            -(10. + (i / 16) as f32 * 3.5)
        } else {
            (i / 16) as f32 * 4.5 - 13.
        };
        let y = 0.35 + (i % 7) as f32 * 0.13;
        let pos = feet + Vec3::new(x, y, z);
        let stack = ItemStack::new(&app.items, ids[i % ids.len()], 1);
        let mut drop = DroppedItem::new(stack, pos, Vec3::ZERO);
        drop.age = (i as f32) * 0.17;
        app.drops.push(drop);
        let mut orb = XpOrb::new(3, pos + Vec3::new(-0.08, 0.15, 0.3));
        orb.age = (i as f32) * 0.039;
        app.orbs.push(orb);
    }
}

/// Oráculo independente em clip space, sem usar Frustum ou a caixa da
/// candidata. Todos os três vértices descartados devem ficar fora pelo
/// mesmo plano, mesmo com a pior deslocação possível do shader.
fn on_one_outside_side(tri: &[GpuVertex], m: Mat4) -> bool {
    for axis in 0..2 {
        for sign in [-1., 1.] {
            let wind_margin = if tri[0].tile == u32::from(crate::texture::TILE_XP_ORB) {
                [0.0; 3]
            } else {
                [0.2125, 0.04675, 0.14875]
            };
            let max_shift = (0..3)
                .map(|i| (m[i][3] + sign * m[i][axis]).abs() * wind_margin[i])
                .sum::<f32>()
                + 0.02;
            if tri.iter().all(|v| {
                let [x, y, z] = v.position;
                let clip = transform_point(m, Vec3::new(x, y, z));
                clip[3] + sign * clip[axis] < -max_shift
            }) {
                return true;
            }
        }
    }
    false
}

fn retained_triangles_are_identical(
    reference: &[GpuVertex],
    candidate: &[GpuVertex],
    m: Mat4,
) -> usize {
    let mut kept = candidate.chunks_exact(3).peekable();
    let mut removed = 0;
    for tri in reference.chunks_exact(3) {
        let same = kept.peek().is_some_and(|next| {
            bytemuck::cast_slice::<_, u8>(next) == bytemuck::cast_slice::<_, u8>(tri)
        });
        if same {
            kept.next();
        } else {
            assert!(
                on_one_outside_side(tri, m),
                "a candidata cortou uma possível face visível: {:?}",
                tri[0].position
            );
            removed += 1;
        }
    }
    assert!(
        kept.next().is_none(),
        "mudou ordem ou bytes dos vértices restantes"
    );
    removed
}

#[test]
fn entity_view_same_visible_triangles_across_cameras() {
    let mut samples = 0;
    let mut removed = 0;
    for shift in [
        Vec3::ZERO,
        Vec3::new(20000., 0., -52000.),
        Vec3::new(70000., 0., 70000.),
    ] {
        let mut app = app_at(Vec3::new(8.5, 80., 8.5) + shift);
        mix(&mut app, 117, false);
        // Materiais de bloco e
        // shulker fora da tela (nunca cortados por presumir o modelo).
        for (id, loc) in [
            (ITEM_STONE, Vec3::new(0., 1., 11.)),
            (ITEM_SHULKER_BOX, Vec3::new(1., 1., 11.)),
        ] {
            app.drops.push(DroppedItem::new(
                ItemStack::new(&app.items, id, 1),
                app.player.pos + loc,
                Vec3::ZERO,
            ));
        }
        for yaw in [0., 0.8, -1.45, 2.4] {
            for pitch in [-0.81, 0.0, 0.47] {
                for (fov, aspect) in [(30., 0.8), (70., 16. / 9.), (110., 21. / 9.)] {
                    let m = camera(app.player.eye(), yaw, pitch, fov, aspect);
                    let view = Frustum::from_view_proj(m);
                    let reference = app.entity_vertices(3.75, Vec::new());
                    let candidate = app.entity_vertices_with_view(3.75, Vec::new(), Some(&view));
                    removed += retained_triangles_are_identical(&reference, &candidate, m);
                    if shift.x > 65_536. {
                        assert_eq!(reference.len(), candidate.len());
                    }
                    samples += 1;
                }
            }
        }
    }
    assert!(removed > 10_000);
    println!("ENTITY_VIEW_CLIP_OK cameras={samples} omitted_triangles={removed}");
}

#[test]
fn entity_view_keeps_edge_and_original_overflow() {
    let mut app = app_at(Vec3::new(8.5, 80., 8.5));
    let m = camera(app.player.eye(), 0., 0., 90., 1.);
    let view = Frustum::from_view_proj(m);
    // Em 90° quadrado, x=-4.07 está fora no centro, mas o orbe cruza.
    let edge = app.player.eye() + Vec3::new(-4.07, 0., -4.);
    app.orbs.push(XpOrb::new(3, edge));
    let edge_frame = app.entity_vertices_with_view(0., Vec::new(), Some(&view));
    assert_eq!(edge_frame.len(), 36);
    assert!(
        retained_triangles_are_identical(&app.entity_vertices(0., Vec::new()), &edge_frame, m) == 0
    );

    // Se a fila antiga chegava ao limite, mantenha exatamente os mesmos
    // primeiros vértices, mesmo com um drop/XP visível depois deles.
    let hide = app.player.pos + Vec3::new(1., 0., 8.);
    for i in 0..1900 {
        app.orbs
            .push(XpOrb::new(3, hide + Vec3::new(i as f32 * 0.001, 0., 0.)));
    }
    app.orbs
        .push(XpOrb::new(3, app.player.pos + Vec3::new(0., 0., -4.)));
    let full = app.entity_vertices(0., Vec::new());
    let tested = app.entity_vertices_with_view(0., Vec::new(), Some(&view));
    assert!(full.len() > ENTITY_CAPACITY);
    assert!(bytemuck::cast_slice::<_, u8>(&full) == bytemuck::cast_slice::<_, u8>(&tested));
    println!(
        "ENTITY_VIEW_CAP_OK vertices={} cap={ENTITY_CAPACITY}",
        full.len()
    );
}

#[test]
fn entity_view_pilot_keeps_default_until_enough_objects_are_outside() {
    let mut app = app_at(Vec3::new(8.5, 80., 8.5));
    let front = camera(app.player.eye(), 0., 0., 70., 16. / 9.);
    let back = camera(app.player.eye(), std::f32::consts::PI, 0., 70., 16. / 9.);
    mix(&mut app, 15, true);
    assert!(app.entity_view_for_frame(back, 1.).is_none(), "30 objetos");
    mix(&mut app, 112, true);
    assert!(app.entity_view_for_frame(front, 1.).is_none());
    assert!(app.entity_view_for_frame(back, 1.).is_some());
    assert!(app.entity_view_for_frame(back, 2.51).is_none());
    assert!(app.entity_view_for_frame(back, f32::NAN).is_none());
    // Um objeto visível individual em meio a dezenas atrás da câmera.
    // A amostra deve apenas habilitar o teste geométrico por objeto.
    app.orbs.push(XpOrb::new(
        3, app.player.eye() + Vec3::new(0., 0., 6.),
    ));
    let view = app.entity_view_for_frame(back, 1.);
    let reference = app.entity_vertices(0., Vec::new());
    let selected = app.entity_vertices_with_view(0., Vec::new(), view.as_ref());
    assert_eq!(selected.len(), 36);
    assert!(retained_triangles_are_identical(&reference, &selected, back) > 0);

    // Mesmo que uma pequena minoria fora da vista passe sem recorte,
    // o caminho original deve manter todos os bytes e a ordem.
    app.orbs.pop();
    app.orbs.push(XpOrb::new(3, app.player.eye() + Vec3::new(0., 0., 6.)));
    let view = app.entity_view_for_frame(front, 1.);
    assert!(view.is_none());
    let default = app.entity_vertices_with_view(0., Vec::new(), view.as_ref());
    let active = app.entity_vertices(0., Vec::new());
    assert!(bytemuck::cast_slice::<_,u8>(&default) == bytemuck::cast_slice::<_,u8>(&active));
    app.goto(ShellScreen::Title);
    assert!(app.entity_view_for_frame(back, 1.).is_none());
    println!("ENTITY_VIEW_PILOT_OK samples=12 bypasses=6 visible_vertices=36");
}

#[test]
#[ignore = "mede CPU, sem janela nem GPU; não é o FPS do Acer"]
fn entity_view_cpu_ab() {
    let width = std::mem::size_of::<GpuVertex>();
    let stats = |v: &mut [u128]| {
        v.sort_unstable();
        (v[v.len() / 2], v[(v.len() * 95) / 100])
    };
    for (label, all_front) in [("mixed", false), ("all_front", true)] {
        let mut app = app_at(Vec3::new(8.5, 80., 8.5));
        mix(&mut app, 112, all_front);
        let m = camera(app.player.eye(), 0., 0., 70., 16. / 9.);
        let mut before = Vec::new();
        let mut after = Vec::new();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for i in 0..1230usize {
            let time = (i % 240) as f32 * 0.02;
            for mode in [i & 1, 1 - (i & 1)] {
                let start = Instant::now();
                if mode == 0 {
                    a = black_box(app.entity_vertices(black_box(time), a));
                } else {
                    let view = app.entity_view_for_frame(black_box(m), black_box(1.));
                    b = black_box(app.entity_vertices_with_view(black_box(time), b, view.as_ref()));
                }
                let ns = start.elapsed().as_nanos();
                if i >= 30 {
                    if mode == 0 {
                        before.push(ns);
                    } else {
                        after.push(ns);
                    }
                }
            }
        }
        let (p50a, p95a) = stats(&mut before);
        let (p50b, p95b) = stats(&mut after);
        println!("ENTITY_VIEW_CPU label={label} before_bytes={} after_bytes={} p50ns={p50a},{p50b} p95ns={p95a},{p95b}",a.len()*width,b.len()*width);
        if all_front {
            assert_eq!(a.len(), b.len());
        } else {
            assert!(a.len() > b.len() * 2);
        }
    }
}

#[test]
#[ignore = "precisa da cópia descartável preparada de QA ovelhas e cores"]
fn geral_ovelhas_cores_preparadas_app() {
    use crate::{dye_palette::DyeColor as C,item::ITEM_SHEARS};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_SHEEP_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter()
        .find(|e|e.slug=="qa-ovelhas-e-cores").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let white_id=(1u64<<63)|101;let red_id=white_id+2;let yellow_id=white_id+4;
    let index=|app:&App,id|app.mobs.iter().position(|m|m.id==id).unwrap();
    assert_eq!(app.mobs.iter().filter(|m|m.farm_kept).count(),3);
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::White);
    assert_eq!(app.mobs[index(&app,red_id)].wool_color(),C::Red);
    assert_eq!(app.mobs[index(&app,yellow_id)].wool_color(),C::Yellow);
    assert_eq!(app.held_stack().unwrap().item,C::Blue.dye());
    assert_eq!(app.held_stack().unwrap().count,4);
    // A câmera de entrada real já mira a branca.
    app.use_right(true);app.use_right(true);
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::Blue);
    assert_eq!(app.held_stack().unwrap().count,3);
    app.survival.inventory.selected=1;
    assert_eq!(app.held_stack().unwrap().item,ITEM_SHEARS);
    let durability=app.held_stack().unwrap().durability.unwrap();
    app.use_right(true);app.use_right(true);
    assert!(app.mobs[index(&app,white_id)].is_sheared());
    assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    assert_eq!(app.drops.len(),1);
    let wool=app.drops[0].stack;
    assert_eq!(wool.item,C::Blue.wool());assert!((1..=3).contains(&wool.count));
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::Blue);
    assert!(app.mobs[index(&app,white_id)].is_sheared());
    assert_eq!(app.drops[0].stack,wool);
    // Abrir portão por interação e andar até a baia dos pais pelos controles reais.
    let gate=IVec3::new(7,app.player.pos.y.round()as i32,10);
    let aim=|app:&mut App,to:Vec3|{
        let d=to-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    app.survival.inventory.selected=8;
    aim(&mut app,Vec3::new(7.5,gate.y as f32+0.8,10.5));
    app.use_right(true);
    assert!(crate::block::gate_info(app.world.get_block(gate)).is_some_and(|(open,_)|open));
    app.player.yaw=-std::f32::consts::FRAC_PI_2;app.player.pitch=0.;
    app.keys.insert(KeyCode::KeyW);
    let mut crossed=false;
    for _ in 0..40{
        app.update(0.05);
        if app.player.pos.x>=8.5{crossed=true;break;}
    }
    app.keys.clear();assert!(crossed,"entrada na baia: {:?}",app.player.pos);
    app.survival.inventory.selected=2;
    assert_eq!(app.held_stack().unwrap().item,ITEM_WHEAT);
    // Escolher uma posição válida da própria baia para mirar cada pai,
    // sem injetar alimento ou estado de reprodução diretamente.
    for id in [red_id,yellow_id] {
        let pos=app.mobs[index(&app,id)].pos;
        let mut clear=false;
        for (dx,dz) in [(0.,2.0),(2.0,0.),(0.,-2.0),(-2.0,0.),(0.,1.5)]{
            let feet=Vec3::new((pos.x+dx).clamp(8.45,12.55),pos.y,(pos.z+dz).clamp(3.45,12.55));
            let old=app.player;
            app.player=Player::new(feet);aim(&mut app,pos+Vec3::new(0.,0.8,0.));
            let hit=nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.);
            if hit.is_some_and(|(i,d)|app.mobs[i].id==id
                &&raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).is_none_or(|h|h.distance>=d)){
                clear=true;break;
            }
            app.player=old;
        }
        assert!(clear,"pai {id} sem mira livre na baia");
        app.use_right(true);app.use_right(true);
    }
    assert_eq!(app.held_stack().unwrap().count,6);
    let mut baby_id=None;
    for _ in 0..180{
        app.update(0.05);
        if let Some(baby)=app.mobs.iter().find(|m|m.kind==MobKind::Sheep&&m.is_juvenile()&&m.wool_color()==C::Orange){
            baby_id=Some(baby.id);break;
        }
    }
    let baby_id=baby_id.expect("cruzamento vermelho/amarelo não gerou cria laranja");
    assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Sheep&&m.is_juvenile()).count(),1);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let baby=&app.mobs[index(&app,baby_id)];
    assert!(baby.is_juvenile());assert_eq!(baby.wool_color(),C::Orange);
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::Blue);
    let wool_units=app.survival.inventory.count_item(C::Blue.wool())+
        app.drops.iter().filter(|d|d.stack.item==C::Blue.wool()).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(wool_units,u32::from(wool.count));
    println!("GENERAL_SHEEP_PREPARED_APP_OK dye=1 shears=1 wool=1 gate_walk=1 wheat=2 orange=1 reopens=2 before_save_unchanged=1");
}
