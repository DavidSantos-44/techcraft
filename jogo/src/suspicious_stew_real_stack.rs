//! Actual ItemStack optional component, restricted to standalone headless QA.
//! No runtime registry, item durability encoding or default layout change.
use crate::{item::{ItemRegistry,ItemStack},suspicious_stew_core::{Flower,StewSpec},suspicious_stew_stack::ITEM_SUSPICIOUS_STEW};

/// Private, validated data value. A payload comes from the verified recipe
/// identity, not from a carrier address or item durability.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StewPayload(StewSpec);
impl StewPayload{
    pub fn new(spec:StewSpec)->Option<Self>{
        Flower::ALL.into_iter().any(|f|f.spec()==spec).then_some(Self(spec))
    }
    pub fn spec(self)->StewSpec{self.0}
}

pub fn involves(stack:ItemStack)->bool{
    stack.item==ITEM_SUSPICIOUS_STEW||stack.stew_payload.is_some()
}
fn canonical(stack:ItemStack)->bool{
    stack.item==ITEM_SUSPICIOUS_STEW&&stack.count==1&&stack.stew_payload.is_some()
        &&stack.durability.is_none()&&stack.enchants.is_empty()&&stack.shulker_box.is_none()
        &&stack.hive_payload.is_none()&&stack.fish_bucket_health.is_none()
        &&!stack.name.is_some_and(|n|n.is_empty())
}
pub fn valid(stack:ItemStack,registry:&ItemRegistry)->bool{
    canonical(stack)&&registry.get(ITEM_SUSPICIOUS_STEW).is_some_and(|d|d.max_stack==1)
}
pub fn same_components(a:ItemStack,b:ItemStack)->bool{
    canonical(a)&&canonical(b)&&a==b
}
