// Standalone QA for the actual math module; no window, GPU or game codegen.
// rustc -O --test --edition=2021 --cfg 'feature="qa-frustum-positive-mask"' jogo/qa/frustum-mask-headless.rs
#![allow(dead_code)]
#[path="../src/math.rs"]
mod math;

#[cfg(all(test,not(feature="qa-frustum-positive-mask")))]
#[test]
fn no_feature_uses_old_frustum(){
    use math::*;
    let f=Frustum::from_view_proj(perspective(1.,1.5,0.1,180.));
    let sample=Aabb::block(IVec3::new(0,0,-20));
    let (bytes,visible)=math::with_full_frustum!(&f,|clip|(std::mem::size_of_val(clip),clip.intersects_aabb(sample)));
    assert_eq!(bytes,std::mem::size_of::<Frustum>());
    assert_eq!(visible,f.intersects_aabb(sample));
    println!("FRUSTUM_MASK_NO_FEATURE_OK bytes={bytes} legacy=1");
}
