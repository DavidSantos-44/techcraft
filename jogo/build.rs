// Windows' default executable stack is too small for nested DVXL profiles in
// debug builds (STATUS_STACK_OVERFLOW 0xC00000FD on real V111 root check).
// Reserve the same 8 MiB as the ordinary Linux main stack. This is a virtual
// reservation, not an eager allocation, and applies only to the game bin and disposable QA examples.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return;}
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref(){
        Ok("msvc")=>{
            println!("cargo:rustc-link-arg-bin=jogo-voxel-david=/STACK:8388608");
            println!("cargo:rustc-link-arg-examples=/STACK:8388608");
        },
        Ok("gnu")=>{
            println!("cargo:rustc-link-arg-bin=jogo-voxel-david=-Wl,--stack,8388608");
            println!("cargo:rustc-link-arg-examples=-Wl,--stack,8388608");
        },
        _=>{}
    }
}
