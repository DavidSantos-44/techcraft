"""Append test-only witnesses to the exact earlier checkout. No decoder changes."""
import subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve()
assert subprocess.check_output(["git","rev-parse","HEAD"],cwd=root,text=True).strip()=="23168d6829458569aadad53ca7e7df1d1ccf689e"
save=root/"jogo/src/save.rs"
ledger=root/"jogo/src/end_city_scene/session_java_qa/ledger.rs"
for p in (save,ledger):
    rel=p.relative_to(root).as_posix()
    assert subprocess.check_output(["git","hash-object",rel],cwd=root,text=True).strip()==subprocess.check_output(["git","rev-parse","HEAD:"+rel],cwd=root,text=True).strip()
text=save.read_text(encoding="utf-8")
anchor="    #[test]\n    fn shulker_v32_preserva_ferido_e_derrotado_com_end_ativo_ou_inativo()"
assert text.count(anchor)==1
test="""    #[test]
    fn shulker_previous_checkout_shk2(){
        let p=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_SHULKER_EXT_WITNESS").unwrap());
        let old=std::fs::read(p.join("legacy-shk1.dvxl")).unwrap();
        let g=game_from_bytes(&old).unwrap();
        assert_eq!(g.endgame.shulkers.records().collect::<Vec<_>>(),[row(11.5),SentryRecord{marker:IVec3::new(2,162,4),..row(0.)}]);
        assert_eq!(snapshot(Dimension::Final,&g.endgame,false),old);
        for f in ["positive-shk2.dvxl","stripped-shk2.dvxl"]{assert!(game_from_bytes(&std::fs::read(p.join(f)).unwrap()).is_err());}
        println!("SHULKER_PREVIOUS_CHECKOUT_SHK2_OK exact_legacy=1 positive_refused=1 stripped_refused=1");
    }

"""
save.write_text(text.replace(anchor,test+anchor),encoding="utf-8")
with ledger.open("a",encoding="utf-8") as f:f.write("""
#[cfg(test)]
#[test]
fn shulker_previous_checkout_esl2(){
    let p=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_SHULKER_EXT_WITNESS").unwrap());
    let old=std::fs::read(p.join("legacy-esl1.bin")).unwrap();
    assert_eq!(Ledger::decode(&old).unwrap().encode(),old);
    for f in ["positive-esl2.bin","stripped-esl2.bin","generated-esl2.bin"]{assert!(Ledger::decode(&std::fs::read(p.join(f)).unwrap()).is_none());}
    println!("SHULKER_PREVIOUS_CHECKOUT_ESL2_OK exact_legacy=1 positive_refused=1 stripped_refused=1 generated_refused=1");
}
""")
assert set(subprocess.check_output(["git","diff","--name-only"],cwd=root,text=True).splitlines())=={"jogo/src/save.rs","jogo/src/end_city_scene/session_java_qa/ledger.rs"}
print("SHULKER_PREVIOUS_TEST_ONLY_HARNESS_OK")
