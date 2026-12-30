fn main(){
    let kind=std::env::args().nth(1).expect("one pristine witness kind");
    assert_eq!(std::env::args().count(),2);
    let bytes=jogo_voxel::cartography_table_native::author(&kind).expect("canonical private cartography table witness");
    use std::io::Write;std::io::stdout().lock().write_all(&bytes).unwrap();
}
