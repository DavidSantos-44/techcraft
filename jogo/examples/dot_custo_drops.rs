use jogo_voxel::{drops::{DroppedItem,DROP_ARCHIVE_LIMIT},item::{ItemRegistry,ItemStack,ITEM_BUCKET},math::Vec3,save::{world_to_bytes,game_from_bytes},world::World};
use std::{hint::black_box,time::Instant};
fn main(){
    let items=ItemRegistry::new();
    for n in [1,128,DROP_ARCHIVE_LIMIT]{
        let mut world=World::new(55);
        let old=world_to_bytes(&world).len();
        let data:Vec<_>=(0..n).map(|i|DroppedItem::new(ItemStack::new(&items,ITEM_BUCKET,1),Vec3::new(i as f32,70.0,8.5),Vec3::ZERO)).collect();
        let mut times=Vec::new();
        let mut size=0;
        for _ in 0..24{
            let tick=Instant::now();
            world.set_drop_records(black_box(&data),&items).unwrap();
            let enc=world_to_bytes(&world);
            let mut read=game_from_bytes(black_box(&enc)).unwrap().world;
            assert_eq!(read.take_drop_records(),data);
            times.push(tick.elapsed().as_secs_f64()*1e3);
            size=enc.len()-old;
        }
        times.sort_by(f64::total_cmp);
        println!("{n} itens: +{size} B, RAM {} B/cópia, salvar+reler P50 {:.3} P95 {:.3} máx {:.3} ms VM", n*std::mem::size_of::<DroppedItem>(),times[12],times[22],times[23]);
    }
}
