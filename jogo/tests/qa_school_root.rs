use jogo_voxel::{cod::{self,SCHOOL_QA_SLUG,SCHOOL_QA_ROOT_MARKER,SCHOOL_QA_WORLD_MARKER},shell::WORLD_SAVE_FILE};
use std::path::PathBuf;
#[test]
fn school_root_canonical_scope_marker_and_no_overwrite(){
    let root=std::env::temp_dir().join(format!("tc-school-root-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Guard(root.clone());
    let a=root.join("A");let b=root.join("B");
    let scene=|r:&std::path::Path|{let dir=r.join("mundos").join(SCHOOL_QA_SLUG);
        std::fs::create_dir_all(&dir).unwrap();let path=dir.join(WORLD_SAVE_FILE);std::fs::write(&path,b"fixture").unwrap();path};
    let p=scene(&a);let q=scene(&b);
    assert!(!cod::school_qa_is_save(&a,&p));assert!(!cod::school_qa_is_save(&a,&q));
    cod::school_qa_sign_new(&a,&p).unwrap();cod::school_qa_sign_new(&b,&q).unwrap();
    assert!(cod::school_qa_is_save(&a,&p));assert!(cod::school_qa_is_save(&b,&q));
    assert!(!cod::school_qa_is_save(&a,&q));assert!(!cod::school_qa_is_save(&b,&p));
    let root_marker=a.join(SCHOOL_QA_ROOT_MARKER);let marker=p.parent().unwrap().join(SCHOOL_QA_WORLD_MARKER);
    let root_bytes=std::fs::read(&root_marker).unwrap();let marker_bytes=std::fs::read(&marker).unwrap();
    assert!(cod::school_qa_sign_new(&a,&p).is_err());
    assert_eq!(std::fs::read(&root_marker).unwrap(),root_bytes);assert_eq!(std::fs::read(&marker).unwrap(),marker_bytes);
    std::fs::write(&marker,b"wrong").unwrap();assert!(!cod::school_qa_is_save(&a,&p));
    std::fs::write(&marker,&marker_bytes).unwrap();assert!(cod::school_qa_is_save(&a,&p));
    std::fs::write(&root_marker,b"wrong").unwrap();assert!(!cod::school_qa_is_save(&a,&p));
    std::fs::write(&root_marker,&root_bytes).unwrap();assert!(cod::school_qa_is_save(&a,&p));
    #[cfg(unix)]{
        std::fs::remove_file(&marker).unwrap();std::os::unix::fs::symlink(q.parent().unwrap().join(SCHOOL_QA_WORLD_MARKER),&marker).unwrap();
        assert!(!cod::school_qa_is_save(&a,&p));
    }
    assert_eq!(std::fs::read(&p).unwrap(),b"fixture");
    assert_eq!(std::fs::read(&q).unwrap(),b"fixture");
    println!("SCHOOL_ROOT_SCOPE_OK roots=2 unsigned=1 foreign=2 invalid=2 overwrite=0 bytes_unchanged=2");
}
