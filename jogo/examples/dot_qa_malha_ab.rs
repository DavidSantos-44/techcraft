use jogo_voxel::mesh_ab_scene::{prepare_fresh,SEED};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("informe uma pasta nova")?);
    let scene=prepare_fresh(&root)?;
    println!("MESH_AB_SCENE_READY seed={SEED} edit_x={} edit_y_f3={} edit_z={} camera={:?}",
        scene.edit.x,scene.f3_y(),scene.edit.z,scene.camera);
    Ok(())
}
