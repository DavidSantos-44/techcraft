//! V98: non-default machine-arrow pickup stacks only. PJF1/V78 flight
//! records stay byte-identical. PAC1 references their ordered dimension
//! and vector index; it never changes trajectory, impact or origin.
use super::{crc32,save_version_of,timing_body,write_slot,Reader,SaveError,SaveGame};
use crate::{dimension::Dimension,endgame::{EndgameState,ProjectileKind,ProjectileOrigin},
    item::{ItemRegistry,ItemStack,ITEM_NAME_BYTES}};
pub(crate) const VERSION:u32=98;
const FOOTER:&[u8;4]=b"PAF1";
const MAGIC:&[u8;4]=b"PAC1";
const MAX_PER_DIM:usize=1024; // V78's existing safety bound
const MAX_ROWS:usize=3*MAX_PER_DIM;
const MIN_ROW:usize=1+4+10;
const MAX_ROW:usize=MIN_ROW+ITEM_NAME_BYTES;

pub(super) fn wrap_game<'a>(mut base:Vec<u8>,states:impl IntoIterator<Item=(Dimension,&'a EndgameState)>)->Vec<u8>{
    let mut records=Vec::new();
    for (dim,state) in states{
        for (index,p) in state.projectiles.iter().enumerate(){
            if let Some(stack)=p.arrow_pickup{records.push((dim.id(),index as u32,stack));}
        }
    }
    if records.is_empty(){return base;}
    records.sort_unstable_by_key(|&(dim,index,_)|(dim,index));
    let mut payload=MAGIC.to_vec();payload.extend_from_slice(&(records.len() as u32).to_le_bytes());
    for (dim,index,stack) in records{
        payload.push(dim);payload.extend_from_slice(&index.to_le_bytes());write_slot(&mut payload,Some(stack));
    }
    // Historical save API is infallible; readers reject invalid records
    // before atomic replacement. The exact V78 inner is restored by split.
    let inner=save_version_of(&base).expect("DVXL writer");
    base.truncate(base.len()-4);base.extend_from_slice(&payload);
    base.extend_from_slice(&(payload.len() as u32).to_le_bytes());base.extend_from_slice(&inner.to_le_bytes());
    base.extend_from_slice(FOOTER);base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());base
}

pub(super) fn split_game(data:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    let (body,outer)=timing_body(data)?;
    if outer!=VERSION{return Err(SaveError::CorruptChunk);}
    let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
    if &body[f+8..]!=FOOTER{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if inner!=crate::projectile_archive::VERSION||!(8+MIN_ROW..=8+MAX_ROWS*MAX_ROW).contains(&n){
        return Err(SaveError::CorruptChunk);
    }
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());Ok((base,&body[start..f]))
}

pub(super) fn restore_game(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    if game.versao!=crate::projectile_archive::VERSION||!payload.starts_with(MAGIC){return Err(SaveError::CorruptChunk);}
    let mut r=Reader{data:payload,at:4};
    let count=r.u32()? as usize;
    if !(1..=MAX_ROWS).contains(&count)||count>(payload.len()-r.at)/MIN_ROW{return Err(SaveError::CorruptChunk);}
    let items=ItemRegistry::new();let mut previous=None;
    for _ in 0..count{
        let id=r.u8()?;let index=r.u32()? as usize;let key=(id,index);
        let dim=Dimension::from_id(id).ok_or(SaveError::CorruptChunk)?;
        if index>=MAX_PER_DIM||previous.is_some_and(|prior|prior>=key){return Err(SaveError::CorruptChunk);}
        previous=Some(key);
        let start=r.at;let stack=r.slot(VERSION)?.ok_or(SaveError::CorruptChunk)?;
        // Reader::slot is intentionally lenient for old saves. Re-encode
        // here to reject normalization, malformed names and packed bits.
        let mut canonical=Vec::new();write_slot(&mut canonical,Some(stack));
        if canonical!=payload[start..r.at]||crate::dispenser::arrow_pickup_metadata(stack,&items)!=Some(Some(stack)){
            return Err(SaveError::CorruptChunk);
        }
        let end=if dim==game.dimension{&mut game.endgame}else{
            &mut game.others.iter_mut().find(|d|d.dimension==dim).ok_or(SaveError::CorruptChunk)?.endgame
        };
        let p=end.projectiles.get_mut(index).ok_or(SaveError::CorruptChunk)?;
        if p.kind!=ProjectileKind::DispenserArrow||!matches!(p.origin,ProjectileOrigin::Dispenser{..})
            ||!p.recoverable||p.creative_owner||p.arrow_pickup.is_some(){return Err(SaveError::CorruptChunk);}
        p.arrow_pickup=Some(stack);
    }
    if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    game.versao=VERSION;Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{endgame::Projectile,item::{ITEM_ARROW,ITEM_PAPER,ItemName},math::{IVec3,Vec3},
        enchant::Enchantment,world::World,save::{self,game_from_bytes}};
    #[test]
    fn named_arrow_v98_preserves_three_dimensions_order_and_exact_v78_downgrade(){
        let registry=ItemRegistry::new();
        let world=World::new(98101);
        let base=save::game_to_bytes(&world,None,&Default::default());
        let factory=ItemStack::new(&registry,ITEM_ARROW,1);
        let mut accented=ItemStack{name:ItemName::new("Flecha azul"),..factory};
        accented.enchants.set(Enchantment::Unbreaking,2);
        let named=ItemStack{name:ItemName::new("Flecha do fim"),..factory};
        assert_eq!(crate::dispenser::arrow_pickup_metadata(factory,&registry),Some(None));
        let fixture=|x,meta|{let mut p=Projectile::new(ProjectileKind::DispenserArrow,Vec3::new(x,150.5,3.5),
            Vec3::new(13.25,0.1,0.),3.).with_origin(ProjectileOrigin::Dispenser{pos:IVec3::new(2,150,3)});
            p.recoverable=true;p.arrow_pickup=meta;p};
        let mut a=EndgameState::default();let mut b=EndgameState::default();let mut c=EndgameState::default();
        a.projectiles=vec![fixture(4.,Some(accented)),fixture(5.,None)];
        b.projectiles=vec![fixture(6.,None),fixture(7.,Some(named))];
        c.projectiles=vec![fixture(8.,Some(named))];
        let states=[(Dimension::Overworld,&a),(Dimension::Infernal,&b),(Dimension::Final,&c)];
        let flight=crate::projectile_archive::wrap_game(base.clone(),states);
        assert_eq!(save_version_of(&flight),Some(78));
        let outer=wrap_game(flight.clone(),states);let(inner,payload)=split_game(&outer).unwrap();
        assert_eq!(inner,flight);assert_eq!(save_version_of(&outer),Some(VERSION));
        let load=game_from_bytes(&outer).unwrap();assert_eq!(load.versao,VERSION);
        assert_eq!(load.endgame.projectiles,a.projectiles);
        assert_eq!(load.others.iter().find(|e|e.dimension==Dimension::Infernal).unwrap().endgame.projectiles,b.projectiles);
        assert_eq!(load.others.iter().find(|e|e.dimension==Dimension::Final).unwrap().endgame.projectiles,c.projectiles);
        assert_eq!(wrap_game(flight.clone(),[(Dimension::Overworld,&load.endgame),
            (Dimension::Infernal,&load.others.iter().find(|e|e.dimension==Dimension::Infernal).unwrap().endgame),
            (Dimension::Final,&load.others.iter().find(|e|e.dimension==Dimension::Final).unwrap().endgame)]),outer);
        // Reencode corrupt payloads with a valid CRC: duplicates, index,
        // unknown dimension, wrong item, zero count, invalid wear and UTF8.
        let forged=|payload:&[u8],inner:u32|{
            let mut out=flight[..flight.len()-4].to_vec();out.extend_from_slice(payload);
            out.extend_from_slice(&(payload.len()as u32).to_le_bytes());out.extend_from_slice(&inner.to_le_bytes());
            out.extend_from_slice(FOOTER);out[4..8].copy_from_slice(&VERSION.to_le_bytes());
            let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());out
        };
        let mut negatives=0;
        for (offset,value) in [(8,255u8),(9,255),(13,ITEM_PAPER.0 as u8),(15,0),(16,0),(23,0xff)]{
            let mut bad=payload.to_vec();bad[offset]=value;
            if offset==13{bad[14]=(ITEM_PAPER.0>>8)as u8;}
            assert!(game_from_bytes(&forged(&bad,78)).is_err(),"offset={offset}");negatives+=1;
        }
        let row_len=MIN_ROW+accented.name.unwrap().as_str().len();
        let mut duplicate=payload.to_vec();duplicate[4..8].copy_from_slice(&4u32.to_le_bytes());
        duplicate.splice(8+row_len..8+row_len,payload[8..8+row_len].iter().copied());
        assert!(game_from_bytes(&forged(&duplicate,78)).is_err());negatives+=1;
        assert!(game_from_bytes(&forged(payload,98)).is_err());negatives+=1;
        let mut invalid=outer.clone();let n=invalid.len();invalid[n-1]^=1;assert!(game_from_bytes(&invalid).is_err());negatives+=1;
        let mut bad_a=a.clone();bad_a.projectiles[0].kind=ProjectileKind::PlayerArrow;bad_a.projectiles[0].origin=ProjectileOrigin::Player;
        let wrong=[(Dimension::Overworld,&bad_a),(Dimension::Infernal,&b),(Dimension::Final,&c)];
        assert!(game_from_bytes(&wrap_game(crate::projectile_archive::wrap_game(base.clone(),wrong),wrong)).is_err());negatives+=1;
        for s in [&mut a,&mut b,&mut c]{for p in &mut s.projectiles{p.arrow_pickup=None;}}
        let plain=[(Dimension::Overworld,&a),(Dimension::Infernal,&b),(Dimension::Final,&c)];
        let downgraded=crate::projectile_archive::wrap_game(base,plain);
        assert_eq!(downgraded,flight);assert_eq!(wrap_game(downgraded.clone(),plain),flight);
        assert!(game_from_bytes(&flight).unwrap().endgame.projectiles.iter().all(|p|p.arrow_pickup.is_none()));
        println!("ARROW_PICKUP_V98_CORE_OK dimensions=3 metadata=3 plain=2 malformed={negatives} exact_v78=1 reencode=1 downgraded=1");
    }
}
