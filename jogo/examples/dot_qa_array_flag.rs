//! Confere o caminho real não-test com o mesmo feature do pacote.
fn main(){
    println!("ENTITY_ARRAY_RUNTIME_OK enabled={}",jogo_voxel::mob_model::qa_face_array_enabled()as u8);
}
