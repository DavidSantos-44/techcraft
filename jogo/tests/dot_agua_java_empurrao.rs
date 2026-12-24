use jogo_voxel::{
    block::{fluid_block, BlockId, FluidKind, AIR, LAVA, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    drops::{update_drops, DroppedItem},
    fluid::{water_flow_direction, water_contact_body},
    item::{Inventory, ItemRegistry, ItemStack, ITEM_STONE},
    math::{IVec3,Vec3},
    physics::Player,
    world::World,
};

fn water(level:u8,falling:bool)->BlockId { fluid_block(FluidKind::Water,level,falling) }
fn v(x:f32,y:f32,z:f32)->Vec3 {Vec3::new(x,y,z)}
const O:IVec3=IVec3::new(8,41,8);
const E:IVec3=IVec3::new(9,41,8);
const W:IVec3=IVec3::new(7,41,8);
const S:IVec3=IVec3::new(8,41,9);
const D:IVec3=IVec3::new(9,40,8);
const U:IVec3=IVec3::new(9,42,8);
fn fixture(own:BlockId, neighbors:&[(IVec3, BlockId)])->World {
    let mut w=World::new(0);
    w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    w.set_block_quiet(O,own);
    for &(p,id) in neighbors { w.set_block_quiet(p,id); }
    w
}

#[test]
fn direcoes_java_1211_medidas_no_cliente_oficial() {
    let cases=[
        ("ar",WATER,vec![],Vec3::ZERO),
        ("gradiente",water(1,false),vec![(W,WATER),(E,water(4,false))],v(1.,0.,0.)),
        ("queda pelo nível abaixo",WATER,vec![(D,WATER)],v(1.,0.,0.)),
        ("queda livre",water(1,true),vec![(E,water(4,false))],v(1.,0.,0.)),
        ("queda junto à parede",water(1,true),vec![(E,water(4,false)),(S,STONE)],v(0.16439899,-0.9863939,0.)),
        ("parede acima",water(1,true),vec![(S,water(4,false)),(U,STONE)],v(0.,-0.9863939,0.16439899)),
        ("queda isolada",water(1,true),vec![],Vec3::ZERO),
        ("ponta rasa",water(7,false),vec![(W,water(4,false))],v(1.,0.,0.)),
        ("lava",WATER,vec![(E,LAVA)],Vec3::ZERO)
    ];
    for (name,own,n,expected) in cases {
        let actual=water_flow_direction(&fixture(own,&n),O);
        assert!((actual-expected).length()<1e-6,"{name}: {actual:?} != {expected:?}");
    }
}

#[test]
fn jogador_e_item_na_beira_rasa_puxados_sem_voo_ou_empurrao_no_ar() {
    let w=fixture(water(7,false),&[(W,water(4,false))]);
    // Centro do corpo em z=7,9 está no ar; a caixa invade z=8.
    let start=v(8.5,41.0,7.9);
    let mut p=Player::new(start);
    p.update(&w,Vec3::ZERO,false,false,0.05);
    assert!(p.in_water && p.pos.x>start.x+0.01,"pé molhado na lateral: {:?}",p.pos);
    let item=v(8.5,41.16,7.92);
    let registry=ItemRegistry::new();
    let stack=ItemStack::new(&registry,ITEM_STONE,1);
    let mut drops=vec![DroppedItem::new(stack,item,Vec3::ZERO)];
    update_drops(&mut drops,&w,v(99.,99.,99.),&mut Inventory::new(),&registry,0.05);
    assert!(drops[0].pos.x>item.x+0.01,"item na lâmina rasa");
    let above=v(8.5,41.20,8.5);
    assert_eq!(water_contact_body(&w,above,0.3,1.8),Vec3::ZERO,"ar acima da lâmina não empurra");
    let mut creative=Player::new(start);
    creative.flying=true;
    creative.update(&w,Vec3::ZERO,false,false,0.05);
    assert_eq!(creative.pos.x,start.x);
    let still=fixture(WATER,&[(W,AIR)]);
    assert_eq!(water_contact_body(&still,v(8.5,41.,8.5),0.3,1.8),Vec3::ZERO);
}

#[test]
#[ignore = "bancada CPU de contato seco"]
fn custo_contato_seco() {
    use std::{hint::black_box, time::Instant};
    let dry=fixture(AIR,&[]);
    let positions:Vec<_>=(0..1409).map(|i|v(2.0+(i%108) as f32*0.1,41.0,2.0+(i/108) as f32*0.9)).collect();
    let run=|full:bool| {
        let start=Instant::now();
        for _ in 0..100 {
            for &pos in black_box(&positions) {
                if full {
                    assert_eq!(black_box(water_contact_body(&dry,pos,0.45,1.4)),Vec3::ZERO);
                } else {
                    let cell=(pos+v(0.,0.4,0.)).block_pos();
                    assert_eq!(black_box(jogo_voxel::fluid::fluid_at(&dry,cell)),None);
                }
            }
        }
        start.elapsed().as_nanos() as f64/(positions.len()*100) as f64
    };
    let mut old=Vec::new();let mut new=Vec::new();
    for i in 0..30 {
        let (a,b)=if i%2==0 {(run(false),run(true))}else{let b=run(true);(run(false),b)};
        old.push(a);new.push(b);
    }
    old.sort_by(f64::total_cmp);new.sort_by(f64::total_cmp);
    eprintln!("CPU seco, 30 pares de 140900 corpos: sonda antiga mediana/P95={:.1}/{:.1} ns, caixa nova={:.1}/{:.1} ns",old[15],old[28],new[15],new[28]);
}
