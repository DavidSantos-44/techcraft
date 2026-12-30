// Original synthetic-only Spider evidence tests. No third-party inputs.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using TechCraft.LocalEggEvidence;

internal static class SyntheticSpiderEvidenceTests {
    private const string E="net.minecraft.world.entity.",L="net.minecraft.world.level.",R="net.minecraft.util.RandomSource",
        ET=E+"EntityType",M=E+"Mob",S=E+"monster.Spider",MON=E+"monster.Monster",G=E+"SpawnGroupData",SG=S+"$SpiderEffectsGroupData",
        P=E+"SpawnPlacements",PT=E+"SpawnPlacementType",PTS=E+"SpawnPlacementTypes",H=L+"levelgen.Heightmap$Types",PR=P+"$SpawnPredicate",
        A=L+"ServerLevelAccessor",D="net.minecraft.world.DifficultyInstance",RE=E+"MobSpawnType",POS="net.minecraft.core.BlockPos",EFF="net.minecraft.world.effect.MobEffectInstance";
    private const string Alias="tc.synthetic.spider.SyntheticSpiderEvidence$";
    private static void Check(bool b,string m){if(!b)throw new Exception("spider synthetic: "+m);}
    private static void Throws(Action f,string reason){try{f();}catch(Refusal e){Check(e.Reason==reason,"expected "+reason+" got "+e.Reason);return;}throw new Exception("expected "+reason);}
    private static string Method(string ret,string name,string alias,params string[] args){return ret+" "+name+"("+String.Join(",",args)+") -> "+alias;}
    private static string Field(string type,string name){return type+" "+name+" -> "+name;}
    private static string Final(){return Method(G,"finalizeSpawn","finalizeSpawn",A,D,RE,G);}
    private static void Class(StringBuilder b,string name,string alias,params string[] rows){
        b.Append(name).Append(" -> ").Append(Alias).Append(alias).Append(":\n");foreach(string row in rows)b.Append("    ").Append(row).Append('\n');
    }
    private static string Map(string registry,string types,string spider){
        var b=new StringBuilder("# original synthetic source mapping only\n");
        Class(b,R,"Rnd",Method("int","nextInt","nextInt","int"),Method("float","nextFloat","nextFloat"));
        Class(b,A,"Access",Method(R,"getRandom","getRandom"));
        Class(b,D,"Difficulty");Class(b,RE,"Reason");Class(b,POS,"Pos");Class(b,G,"Data");Class(b,EFF,"Effect");
        Class(b,E+"Entity","Entity",Method("boolean","startRiding","startRiding",E+"Entity"));
        Class(b,E+"LivingEntity","Living",Method("boolean","addEffect","addEffect",EFF));
        Class(b,M,"Mob",Final());Class(b,E+"PathfinderMob","Pathfinder");
        Class(b,MON,"Monster",Method("boolean","checkMonsterSpawnRules","check",ET,A,RE,POS,R),Method("boolean","wrong","wrong",ET,A,RE,POS,R,"int"));
        Class(b,E+"monster.Skeleton","Skeleton");Class(b,SG,"Group",Method("void","setRandomEffect","setRandomEffect",R));
        Class(b,S,spider,Final());
        Class(b,E+"MobCategory","Category",Field(E+"MobCategory","MONSTER"),Field(E+"MobCategory","OTHER"));
        Class(b,ET+"$EntityFactory","Factory");
        Class(b,ET+"$Builder",types+"$Builder",Method(ET+"$Builder","of","of",ET+"$EntityFactory",E+"MobCategory"),
            Method(ET+"$Builder","sized","sized","float","float"),Method(ET+"$Builder","flag","flag"));
        Class(b,ET,types,Field(ET,"SPIDER"),Field(ET,"SKELETON"),Field(ET,"OTHER"),Method(ET,"register","register","java.lang.String",ET+"$Builder"),Method(E+"Entity","create","create"));
        Class(b,PT,"Placement");Class(b,PTS,"PlacementTypes",Field(PT,"ON_GROUND"));
        Class(b,H,"Height",Field(H,"MOTION_BLOCKING_NO_LEAVES"),Field(H,"OTHER"));
        Class(b,PR,"Pred",Method("boolean","test","test",ET,A,RE,POS,R));
        Class(b,P,registry,Method("void","register","register",ET,PT,H,PR));
        return b.ToString();
    }
    private static byte[] Bytes(string s){return new UTF8Encoding(false).GetBytes(s);}
    private static string Hash(string p,bool sha1){using(var f=File.OpenRead(p))return Guard.Hash(f,sha1);}
    private static void ManifestFile(string p,string jar,string map){
        File.WriteAllBytes(p,Bytes("{\"id\":\"1.21.1\",\"downloads\":{\"client\":{\"sha1\":\""+Hash(jar,true)+"\"},\"client_mappings\":{\"sha1\":\""+Hash(map,true)+"\"}}}"));
    }
    private static SpiderReport Probe(string jar,string registry,string types,string spider,Action<SpiderEvidence,SpiderReport> proof){
        var n=Names.Read(Bytes(Map(registry,types,spider)));using(var f=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(f)){
            var c=new Catalog(n,z,false,true);var r=new SpiderReport();proof(new SpiderEvidence(c),r);return r;
        }
    }
    private static void Fact(SpiderReport r,string key,string expected){Check(r.Facts[key]==expected,key+" expected "+expected+" got "+r.Facts[key]);}
    private static void Unknown(SpiderReport r,string key){Check(r.Facts[key]==null,key+" must stay unknown");}
    private static void Starts(SpiderReport r,string key,string prefix){Check(r.Facts[key]!=null&&r.Facts[key].StartsWith(prefix,StringComparison.Ordinal),key+" got "+r.Facts[key]);}
    private static void SkipMembers(Bin b){
        int n=b.U2();for(int i=0;i<n;i++){b.Skip(6);int attrs=b.U2();for(int j=0;j<attrs;j++){b.Skip(2);b.Skip(b.Size(b.U4(),4*1024*1024));}}
    }
    private static byte[] DuplicateBootstrap(byte[] raw,ClassDef c){
        var b=new Bin(raw);b.Skip(8);int count=b.U2();
        for(int i=1;i<count;i++){
            int tag=b.U1();switch(tag){
                case 1:b.Skip(b.U2());break;
                case 3:case 4:b.Skip(4);break;
                case 5:case 6:b.Skip(8);i++;break;
                case 7:case 8:case 16:case 19:case 20:b.Skip(2);break;
                case 9:case 10:case 11:case 12:case 17:case 18:b.Skip(4);break;
                case 15:b.Skip(3);break;
                default:throw new Exception("synthetic tag");
            }
        }
        b.Skip(6);int interfaces=b.U2();b.Skip(2*interfaces);SkipMembers(b);SkipMembers(b);
        int off=b.P,n=b.U2();Check(n<65535,"attribute count");
        byte[] copy=null;for(int i=0;i<n;i++){int start=b.P;string name=c.U(b.U2());int len=b.Size(b.U4(),4*1024*1024);b.Skip(len);
            if(name=="BootstrapMethods"){Check(copy==null,"one synthetic bootstrap attribute");copy=raw.Skip(start).Take(b.P-start).ToArray();}}
        Check(copy!=null&&b.P==raw.Length,"bootstrap attr");
        var z=raw.Concat(copy).ToArray();z[off]=(byte)((n+1)>>8);z[off+1]=(byte)(n+1);return z;
    }
    private static void BootstrapNegatives(string jar){
        var n=Names.Read(Bytes(Map("Placements","Types","Spider")));using(var f=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(f)){
            var cat=new Catalog(n,z,false,true);string alias=n.Alias(SpiderEvidence.Placements);
            byte[] raw=z.Read(alias+".class",4*1024*1024);var c=ClassDef.Read(raw,true);
            var indy=c.Pool.Where(p=>p!=null&&p.Tag==18).FirstOrDefault(p=>SpiderEvidence.DirectStaticReference(cat,c,p)!=null);
            Check(indy!=null,"actual synthetic static reference");var b=c.Bootstraps[indy.A];
            Member ok=SpiderEvidence.DirectStaticReference(cat,c,indy);Check(ok!=null&&ok.Name=="checkMonsterSpawnRules","exact target");
            int old=b.Args[1];b.Args[1]=b.Args[0];Check(SpiderEvidence.DirectStaticReference(cat,c,indy)==null,"wrong bootstrap argument tag");b.Args[1]=old;
            CP handle=c.C(old);int kind=handle.A;handle.A=5;Check(SpiderEvidence.DirectStaticReference(cat,c,indy)==null,"wrong handle kind");handle.A=kind;
            int wrong=0;for(int i=1;i<c.Pool.Length;i++){CP p=c.Pool[i];if(p!=null&&(p.Tag==10||p.Tag==11)&&c.RawMember(i).Item2=="wrong"){wrong=i;break;}}
            Check(wrong!=0,"actual wrong descriptor reference");int refOld=handle.B;handle.B=wrong;Check(SpiderEvidence.DirectStaticReference(cat,c,indy)==null,"wrong target descriptor");handle.B=refOld;
            int boot=indy.A;indy.A=c.Bootstraps.Length;Throws(()=>SpiderEvidence.DirectStaticReference(cat,c,indy),"bootstrap_format");indy.A=boot;
            var ar=b.Args;b.Args=ar.Take(2).ToArray();Check(SpiderEvidence.DirectStaticReference(cat,c,indy)==null,"wrong bootstrap arity");b.Args=ar;
            Throws(()=>ClassDef.Read(DuplicateBootstrap(raw,c),true),"bootstrap_duplicate");
            Throws(()=>ClassDef.Read(raw.Take(raw.Length-1).ToArray(),true),"class_format");
            Check(SpiderEvidence.DirectStaticReference(cat,c,indy).Key==ok.Key,"synthetic original restored");
        }
    }
    public static int Main(string[] args){
        Check(args.Length==2,"args");string original=Path.GetFullPath(args[0]),root=Path.GetFullPath(args[1]);Check(Directory.Exists(root),"isolated root");
        string dir=Collector.VersionDir(root);Directory.CreateDirectory(dir);
        string jar=Path.Combine(dir,"1.21.1.jar"),map=Path.Combine(dir,"client_mappings.txt"),manifest=Path.Combine(dir,"1.21.1.json");
        File.Copy(original,jar);File.WriteAllBytes(map,Bytes(Map("Placements","Types","Spider")));ManifestFile(manifest,jar,map);
        string jh=Hash(jar,false),mh=Hash(map,false),vh=Hash(manifest,false);
        SpiderReport r=SpiderCollector.Collect(root,map);
        Fact(r,"spider_type_field_binding","unique_unconditional_builder_write");Fact(r,"spider_type_category",E+"MobCategory.MONSTER");
        Fact(r,"spider_size_width_f32_bits","3fa00000");Fact(r,"spider_size_height_f32_bits","3f400000");
        Fact(r,"spider_placement_registration","unique_unconditional_direct");Fact(r,"spider_placement_type_field",PTS+".ON_GROUND");Fact(r,"spider_heightmap_field",H+".MOTION_BLOCKING_NO_LEAVES");
        Fact(r,"spider_predicate_target",MON+".checkMonsterSpawnRules");Fact(r,"spider_predicate_dispatch","direct_static_no_capture");
        Fact(r,"spider_finalize_declarations","Spider:declared>Monster:inherited>PathfinderMob:inherited>Mob:declared");Fact(r,"spider_finalize_super",M+".finalizeSpawn");
        Fact(r,"spider_group_constructor",SG+".<init>");Starts(r,"spider_group_condition","op");Fact(r,"spider_group_return","source_or_constructed_group");
        Fact(r,"spider_jockey_creation",ET+".create");Fact(r,"spider_jockey_mount",E+"Entity.startRiding");Fact(r,"spider_jockey_rng_receiver","level_argument_rng");Starts(r,"spider_jockey_roll","int:7:");
        Fact(r,"spider_effect_group_action",SG+".setRandomEffect");Fact(r,"spider_effect_rng_argument","level_argument_rng");
        Fact(r,"spider_effect_group_draw_receiver","argument_rng:0");Fact(r,"spider_effect_group_draw_bound","11");
        Fact(r,"spider_effect_apply",E+"LivingEntity.addEffect");Fact(r,"spider_effect_rng_receiver","level_argument_rng");Starts(r,"spider_effect_roll","float:3e800000:");
        Fact(r,"spider_rng_order","jockey_before_effect");
        foreach(string key in new[]{"spider_factory_target","spider_static_predicate_semantics","spider_rng_persistence","spider_biome_weights"})Unknown(r,key);
        Check(r.Status=="INSUFFICIENT"&&r.Source.Side=="client_manifest_self_match"&&r.Source.JarSha256==jh&&r.Source.MapSha256==mh,"partial authenticated result");
        Check(Hash(jar,false)==jh&&Hash(map,false)==mh&&Hash(manifest,false)==vh,"actual input unchanged");
        foreach(string name in new[]{"PlacementDuplicate","PlacementConditional","PlacementUnknown","PlacementCaptured","PlacementAlternate","PlacementWrapper"}){
            SpiderReport bad=Probe(jar,name,"Types","Spider",(e,x)=>e.Registry(x));Unknown(bad,"spider_placement_registration");Unknown(bad,"spider_predicate_target");
        }
        foreach(string name in new[]{"TypesDuplicateSize","TypesWrongWrite","TypesConditionalSize"}){
            SpiderReport bad=Probe(jar,"Placements",name,"Spider",(e,x)=>e.Dimensions(x));Unknown(bad,"spider_type_field_binding");Unknown(bad,"spider_size_width_f32_bits");
        }
        SpiderReport transform=Probe(jar,"Placements","Types","SpiderTransformed",(e,x)=>e.Finalizer(x));
        Unknown(transform,"spider_jockey_roll");Unknown(transform,"spider_effect_roll");
        SpiderReport duplicate=Probe(jar,"Placements","Types","SpiderDuplicate",(e,x)=>e.Finalizer(x));Unknown(duplicate,"spider_jockey_roll");
        BootstrapNegatives(jar);
        string report=Path.Combine(root,"spider-report.json");SpiderCollector.WriteNew(report,r);byte[] outBytes=File.ReadAllBytes(report);
        Check(outBytes.Length<=16384&&!Guard.Text(outBytes).Contains(root)&&!Guard.Text(outBytes).Contains("tc.synthetic")&&!Guard.Text(outBytes).Contains("instructions"),"bounded factual report only");
        try{SpiderCollector.WriteNew(report,r);throw new Exception("overwrote output");}catch(IOException){}
        Check(outBytes.SequenceEqual(File.ReadAllBytes(report)),"CreateNew");
        Check(SpiderCollector.Collect(root,null).Reasons.Contains("missing_map"),"explicit mapping required");
        File.WriteAllBytes(map,Bytes("# modified\n"+Map("Placements","Types","Spider")));Check(SpiderCollector.Collect(root,map).Reasons.Contains("mapping_hash"),"map hash");
        File.WriteAllBytes(map,Bytes(Map("Placements","Types","UnknownSpider")));ManifestFile(manifest,jar,map);
        Check(SpiderCollector.Collect(root,map).Facts.Values.All(x=>x==null),"namespace mismatch no facts");
        File.WriteAllBytes(map,Bytes(Map("Placements","Types","Spider")));ManifestFile(manifest,jar,map);
        File.WriteAllBytes(manifest,Bytes(File.ReadAllText(manifest).Replace("\"1.21.1\"","\"1.21.8\"")));Check(SpiderCollector.Collect(root,map).Reasons.Contains("wrong_version"),"exact version");
        Console.WriteLine("LOCAL_SPIDER_EVIDENCE_SYNTHETIC_OK exact_registry_static_reference=1 arbitrary_width_height_bits=1 finalize_super_group_jockey_effect_rng=1 unknown_persistence_weights=1 authenticated_inputs_unchanged=1");
        Console.WriteLine("LOCAL_SPIDER_EVIDENCE_REFUSALS_OK duplicate_conditional_unresolved_captured_alternate_wrapper=6 wrong_builder3=1 transformed_duplicate_draws=1 malformed_bootstrap_descriptor_tags_index_arity_duplicate_truncated=1 no_output_overwrite_no_map_hash_namespace_version=1");
        return 0;
    }
}
