// Original synthetic-only tests; not compiled into the user collector.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using TechCraft.LocalEggEvidence;

internal static class SyntheticEvidenceTests {
    private const string E="net.minecraft.world.entity.", A=E+"animal.", AT=E+"ai.attributes.", R="net.minecraft.util.RandomSource",
        L="net.minecraft.world.level.", SL="net.minecraft.server.level.ServerLevel", TAG="net.minecraft.nbt.CompoundTag",
        G=E+"SpawnGroupData", GROUP=E+"AgeableMob$AgeableMobGroupData";
    private const string ALIAS="tc.synthetic.SyntheticEvidence$";
    private static void Check(bool v,string what){if(!v)throw new Exception("synthetic assertion: "+what);}
    private static void Throws(Action a,string reason){try{a();}catch(Refusal e){Check(e.Reason==reason,reason+" got "+e.Reason);return;}throw new Exception("expected "+reason);}
    private static void Class(StringBuilder b,string name,string alias,params string[] rows){
        b.Append(name).Append(" -> ").Append(ALIAS).Append(alias).Append(":\n");
        foreach(string row in rows)b.Append("    ").Append(row).Append('\n');
    }
    private static string Method(string ret,string original,string alias,params string[] args){return ret+" "+original+"("+String.Join(",",args)+") -> "+alias;}
    private static string Field(string type,string name){return type+" "+name+" -> "+name;}
    private static string Final(){return Method(G,"finalizeSpawn","finalizeSpawn",L+"ServerLevelAccessor","net.minecraft.world.DifficultyInstance",E+"MobSpawnType",G);}
    private static string Mapping(string cowAlias){
        var b=new StringBuilder("# original synthetic mapping, no third-party content\n");
        Class(b,R,"Rnd",Method("float","nextFloat","nextFloat"),Method("double","nextDouble","nextDouble"),
            Method("double","triangle","triangle","double","double"),Method(R,"create","create"));
        Class(b,L+"levelgen.RandomSupport","Seed",Method("long","generateUniqueSeed","unique"));
        Class(b,L+"levelgen.LegacyRandomSource","Legacy");
        Class(b,G,"GroupData");
        Class(b,GROUP,"AgeGroup",Field("boolean","shouldSpawnBaby"),Method("boolean","isShouldSpawnBaby","isShouldSpawnBaby"),
            Method("int","getGroupSize","getGroupSize"),Method("float","getBabySpawnChance","getBabySpawnChance"),Method("void","increaseGroupSizeByOne","increaseGroupSizeByOne"));
        Class(b,"net.minecraft.world.DifficultyInstance","Difficulty");
        Class(b,E+"MobSpawnType","Reason");Class(b,"net.minecraft.core.BlockPos","Pos");
        Class(b,L+"ServerLevelAccessor","Access",Method(R,"getRandom","getRandom"));
        Class(b,L+"Level","Level",Method(R,"getRandom","getRandom"),Field(R,"random"));
        Class(b,SL,"Server");
        Class(b,AT+"Attribute","Key");
        Class(b,AT+"Attributes","Attributes",Field(AT+"Attribute","FOLLOW_RANGE"),Field(AT+"Attribute","MAX_HEALTH"));
        Class(b,AT+"AttributeSupplier","Supplier");
        Class(b,AT+"AttributeSupplier$Builder","Supplier$Builder",Method(AT+"AttributeSupplier$Builder","add","add",AT+"Attribute","double"),Method(AT+"AttributeSupplier","build","build"));
        Class(b,AT+"AttributeModifier","Modifier",Method(TAG,"save","save"),Method(AT+"AttributeModifier","load","load",TAG));
        Class(b,AT+"AttributeModifier$Operation","Modifier$Operation",Field(AT+"AttributeModifier$Operation","ADD_MULTIPLIED_BASE"));
        Class(b,AT+"AttributeInstance","Instance",Field(AT+"AttributeModifier","permanentModifiers"),Method("boolean","hasModifier","hasModifier","java.lang.Object"),
            Method("void","addPermanentModifier","addPermanentModifier",AT+"AttributeModifier"),Method(TAG,"save","save"),Method("void","load","load",TAG));
        Class(b,"net.minecraft.nbt.ListTag","ListTag");
        Class(b,TAG,"Tag",Method("java.lang.Object","put","put","java.lang.String","java.lang.Object"),Method("void","putBoolean","putBoolean","java.lang.String","boolean"),
            Method("boolean","getBoolean","getBoolean","java.lang.String"),Method("net.minecraft.nbt.ListTag","getList","getList","java.lang.String","int"),
            Method(TAG,"getCompound","getCompound","java.lang.String"));
        Class(b,AT+"AttributeMap","AttrMap",Method("net.minecraft.nbt.ListTag","save","save"),Method("void","load","load","net.minecraft.nbt.ListTag"));
        Class(b,E+"Entity","Entity",Field(R,"random"));
        Class(b,E+"LivingEntity","Living",Field(AT+"AttributeMap","attributes"),Method(AT+"AttributeMap","getAttributes","getAttributes"),
            Method("void","addAdditionalSaveData","addAdditionalSaveData",TAG),Method("void","readAdditionalSaveData","readAdditionalSaveData",TAG));
        Class(b,E+"Mob","Mob",Field("java.lang.Object","RANDOM_SPAWN_BONUS_ID"),Field(AT+"AttributeInstance","instance"),Field("boolean","left"),
            Method(AT+"AttributeInstance","getAttribute","getAttribute",AT+"Attribute"),Method("void","setLeftHanded","setLeftHanded","boolean"),Method("boolean","isLeftHanded","isLeftHanded"),
            Final(),Method("void","playAmbientSound","playAmbientSound"),Method(AT+"AttributeSupplier$Builder","createMobAttributes","createMobAttributes"),
            Method("void","addAdditionalSaveData","addAdditionalSaveData",TAG),Method("void","readAdditionalSaveData","readAdditionalSaveData",TAG));
        Class(b,E+"PathfinderMob","Pathfinder");
        Class(b,E+"AgeableMob","Age",Field("int","age"),Method("void","setAge","setAge","int"),Final());
        Class(b,A+"Animal","Animal",Method(AT+"AttributeSupplier$Builder","createLivingAttributes","createLivingAttributes"));
        // Deliberately do not include finalize mapping row for either
        // Cow alias. Actual JVM declaration table proves the difference.
        if(cowAlias=="ConditionalCow")Class(b,A+"Cow",cowAlias,Field("boolean","choice"),Method(AT+"AttributeSupplier$Builder","createAttributes","createAttributes"));
        else Class(b,A+"Cow",cowAlias,Method(AT+"AttributeSupplier$Builder","createAttributes","createAttributes"));
        Class(b,E+"EntityType","EntityType",Field(E+"EntityType","COW"),Method(E+"Entity","create","create",L+"Level"),
            Method(E+"Entity","create","create",SL,"java.util.function.Consumer","net.minecraft.core.BlockPos",E+"MobSpawnType","boolean","boolean"));
        Class(b,AT+"DefaultAttributes","DefaultAttrs",Field("java.util.Map","ROWS"),Method(AT+"AttributeSupplier","getSupplier","getSupplier",E+"EntityType"));
        Class(b,"tc.probe.Probe","Probe",Method("float","same","same",R,"boolean"),Method("float","mixed","mixed",R,R,"boolean"),
            Method("double","category2","category2",R),Method("float","sample","sample",R),Method("double","sample","sample",R,"double"),
            Method("void","conditionalHand","conditionalHand",E+"Mob",R,"boolean"),Method("float","transformFloat","transformFloat","float"),Method("void","transformedHand","transformedHand",E+"Mob",R),Method("java.lang.Runnable","unsupported","unsupported"));
        return b.ToString();
    }
    private static string Hash(string path,bool sha1){using(var f=File.OpenRead(path))return Guard.Hash(f,sha1);}
    private static byte[] Bytes(string s){return new UTF8Encoding(false).GetBytes(s);}
    private static void Write(string path,string text){File.WriteAllBytes(path,Bytes(text));}
    private static void ManifestFile(string path,string jar,string map){
        Write(path,"{\"id\":\"1.21.1\",\"downloads\":{\"client\":{\"sha1\":\""+Hash(jar,true)+"\"},\"client_mappings\":{\"sha1\":\""+Hash(map,true)+"\"}}}");
    }
    private static Flow MethodFlow(Catalog c,string name,string desc){
        var p=c.Named("tc/probe/Probe",name,desc);Check(p!=null,"method descriptor "+name);return Flow.Analyze(c,p.Item1,p.Item2);
    }
    private static void Fact(Report r,string key,string expected){Check(r.Facts[key]==expected,key+" expected "+expected+" observed "+(r.Facts[key]??"unknown"));}
    private static void EvidenceTests(string jar,string map){
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            var n=Names.Read(File.ReadAllBytes(map));var c=new Catalog(n,z,true);var e=new Evidence(c);string d=n.Type(R);
            Check(e.Declarations()=="Cow:inherited>Animal:inherited>AgeableMob:declared>PathfinderMob:inherited>Mob:declared","actual no override vs declaration");
            var same=MethodFlow(c,"same","("+d+"Z)F");var mixed=MethodFlow(c,"mixed","("+d+d+"Z)F");
            Check(same.Complete&&Evidence.Receiver(same.One(Evidence.Random,"nextFloat"))=="argument_rng:0","same control-flow provenance");
            Check(mixed.Complete&&Evidence.Receiver(mixed.One(Evidence.Random,"nextFloat"))==null,"mixed control-flow unknown");
            var cat2=MethodFlow(c,"category2","("+d+")D");
            var ds=cat2.Find(Evidence.Random,"nextDouble");
            Check(cat2.Complete&&ds.Count==2&&Evidence.Receiver(ds[0])=="argument_rng:0"&&Evidence.Receiver(ds[1])=="argument_rng:0"&&cat2.Before(ds[0],ds[1]),"category2 and order");
            Check(MethodFlow(c,"sample","("+d+")F").Find(Evidence.Random,"nextFloat").Count==1,"explicit overload float");
            Check(MethodFlow(c,"sample","("+d+"D)D").Find(Evidence.Random,"nextDouble").Count==1,"explicit overload double");
            Check(!MethodFlow(c,"unsupported","()Ljava/lang/Runnable;").Complete,"unsupported invokedynamic unknown");
            Check(c.FinalField(Evidence.Entity,"random"),"actual final RNG field");
            var bypass=MethodFlow(c,"conditionalHand","("+n.Type(E+"Mob")+d+"Z)V");
            Check(bypass.Complete&&!Evidence.HandedBranch(bypass,bypass.One(Evidence.Random,"nextFloat"),bypass.One(Evidence.Mob,"setLeftHanded")),"alternate branch must not claim handed predicate");
            var transformed=MethodFlow(c,"transformedHand","("+n.Type(E+"Mob")+d+")V");
            Check(transformed.Complete&&!Evidence.HandedBranch(transformed,transformed.One(Evidence.Random,"nextFloat"),transformed.One(Evidence.Mob,"setLeftHanded")),"transformed comparison operand must stay unknown");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            var c=new Catalog(Names.Read(Bytes(Mapping("OverrideCow"))),z);string chain=new Evidence(c).Declarations();
            Check(chain!=null&&chain.StartsWith("Cow:declared>",StringComparison.Ordinal),"actual override despite omitted map row");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            var c=new Catalog(Names.Read(Bytes(Mapping("MissingCow"))),z);
            Check(new Evidence(c).Declarations()==null,"no inference from missing class");
        }
    }
    private static void PrecisionTests(string jar){
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            string m=Mapping("Cow").Replace(E+"Entity -> "+ALIAS+"Entity:",E+"Entity -> "+ALIAS+"MutableEntity:");
            var c=new Catalog(Names.Read(Bytes(m)),z);Check(!c.FinalField(Evidence.Entity,"random"),"mutable field cannot prove same RNG instance");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            var c=new Catalog(Names.Read(Bytes(Mapping("ConditionalCow"))),z);var r=new Report();new Evidence(c).Inspect(r);
            Check(r.Facts["cow_follow_range_base"]==null,"conditional attribute overwrite not unconditional base");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            string m=Mapping("Cow").Replace(AT+"DefaultAttributes -> "+ALIAS+"DefaultAttrs:",AT+"DefaultAttributes -> "+ALIAS+"BadDefaultAttrs:");
            var c=new Catalog(Names.Read(Bytes(m)),z);var r=new Report();new Evidence(c).Inspect(r);
            Check(r.Facts["cow_attribute_registry"]==null,"duplicate Cow registration not exact");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            string m=Mapping("Cow").Replace(AT+"AttributeInstance -> "+ALIAS+"Instance:",AT+"AttributeInstance -> "+ALIAS+"BadInstance:");
            var c=new Catalog(Names.Read(Bytes(m)),z);var r=new Report();new Evidence(c).Inspect(r);
            Check(r.Facts["permanent_modifier_persistence"]==null,"no owner store no persistence claim");
        }
    }
    private static void TransformedTests(string jar){
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            string m=Mapping("Cow").Replace(AT+"DefaultAttributes -> "+ALIAS+"DefaultAttrs:",AT+"DefaultAttributes -> "+ALIAS+"TemporaryDefaultAttrs:");
            var c=new Catalog(Names.Read(Bytes(m)),z);var r=new Report();new Evidence(c).Inspect(r);
            Check(r.Facts["cow_attribute_registry"]==null,"temporary map put not stored registry lookup");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            string m=Mapping("Cow").Replace(E+"Mob -> "+ALIAS+"Mob:\n",E+"Mob -> "+ALIAS+"TransformedMob:\n    "+Method("double","transform","transform","double")+"\n");
            var c=new Catalog(Names.Read(Bytes(m)),z);var r=new Report();new Evidence(c).Inspect(r);
            Check(r.Facts["triangle_spread"]=="0.11485"&&r.Facts["follow_range_modifier"]==null,"transformed triangle cannot prove actual modifier");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            string m=Mapping("Cow").Replace(E+"LivingEntity -> "+ALIAS+"Living:\n",E+"LivingEntity -> "+ALIAS+"TransformedLiving:\n    "+Method("java.lang.Object","transform","transform","java.lang.Object")+"\n");
            var c=new Catalog(Names.Read(Bytes(m)),z);var r=new Report();new Evidence(c).Inspect(r);
            Check(r.Facts["attribute_save_read"]==null,"transformed attribute carrier must stay unknown");
        }
        using(var fs=Guard.Open(jar,Collector.JarLimit))using(var z=new LocalZip(fs)){
            string m=Mapping("Cow").Replace(AT+"AttributeInstance -> "+ALIAS+"Instance:\n",AT+"AttributeInstance -> "+ALIAS+"TransformedInstance:\n    "+Method("java.lang.Object","transform","transform","java.lang.Object")+"\n");
            var c=new Catalog(Names.Read(Bytes(m)),z);var r=new Report();new Evidence(c).Inspect(r);
            Check(r.Facts["permanent_modifier_persistence"]==null,"transformed permanent carrier must stay unknown");
        }
    }
    private static void BadZip(string path,string first,string second){
        using(var f=new FileStream(path,FileMode.CreateNew,FileAccess.Write))using(var z=new ZipArchive(f,ZipArchiveMode.Create)){
            foreach(string n in new[]{first,second}){var e=z.CreateEntry(n);using(var s=e.Open())s.WriteByte(5);}
        }
    }
    public static int Main(string[] args){
        Check(args.Length==3,"synthetic args");string originalJar=Path.GetFullPath(args[0]),root=Path.GetFullPath(args[1]),link=args[2];
        Check(Directory.Exists(root),"existing isolated synthetic root");
        string dir=Collector.VersionDir(root);Directory.CreateDirectory(dir);
        string jar=Path.Combine(dir,"1.21.1.jar"),map=Path.Combine(dir,"client_mappings.txt"),manifest=Path.Combine(dir,"1.21.1.json");
        File.Copy(originalJar,jar);Write(map,Mapping("Cow"));ManifestFile(manifest,jar,map);
        string jhash=Hash(jar,false),mhash=Hash(map,false),vhash=Hash(manifest,false);
        EvidenceTests(jar,map);PrecisionTests(jar);TransformedTests(jar);
        Report r=Collector.Collect(root,map);
        Fact(r,"cow_finalize_declarations","Cow:inherited>Animal:inherited>AgeableMob:declared>PathfinderMob:inherited>Mob:declared");
        Fact(r,"yaw_rng_receiver","spawned_entity_field_rng");
        Fact(r,"yaw_finalize_ambient_order","yaw>finalize>ambient_if_all_reached");
        Fact(r,"age_rng_receiver","entity_field_rng");
        Fact(r,"age_group_order","group_size>float>chance>age_neg24000>increment_if_reached");
        Fact(r,"age_group_initializer","constructor_boolean_true");
        Fact(r,"mob_triangle_rng_receiver","entity_field_rng");
        Fact(r,"mob_handed_rng_receiver","entity_field_rng");
        Fact(r,"mob_same_rng_order","triangle>hand>setter_if_reached_same_receiver");
        Fact(r,"triangle_same_receiver_two_doubles","this_next_double_twice");
        Fact(r,"triangle_spread","0.11485");
        Fact(r,"handed_threshold_compare","0.05f");
        Fact(r,"handed_less_than","draw_lt_0.05_sets_true");
        Fact(r,"entity_rng_constructor","each_ctor_assigns_randomsource_create");
        Fact(r,"random_source_provider","legacy_random_unique_seed_provider");
        Fact(r,"cow_follow_range_base","16");
        Fact(r,"cow_attribute_registry","cow_registered_own_attribute_builder");
        Fact(r,"follow_range_modifier","permanent_random_spawn_bonus_add_multiplied_base");
        Fact(r,"handed_save_read","Mob_LeftHanded_boolean_write_read_if_reached");
        Fact(r,"attribute_save_read","LivingEntity_AttributeMap_save_read_if_reached_lowercase");
        Fact(r,"permanent_modifier_persistence","AttributeInstance_permanent_modifier_direct_save_read");
        Check(r.Facts["random_state_persistence"]==null&&r.Status=="INSUFFICIENT"&&r.Reasons.Contains("incomplete_facts"),"absence not inferred");
        Check(r.Source.Side=="client_manifest_self_match"&&r.Source.JarSha256==jhash&&r.Source.MapSha256==mhash,"local weaker provenance");
        Check(Hash(jar,false)==jhash&&Hash(map,false)==mhash&&Hash(manifest,false)==vhash,"inputs read-only");
        string report=Path.Combine(root,"report.json");Collector.WriteNew(report,r);byte[] raw=File.ReadAllBytes(report);
        string text=Guard.Text(raw);Check(raw.Length<=16384&&!text.Contains(root)&&!text.Contains("tc.synthetic")&&!text.Contains("classfile")&&!text.Contains("instructions"),"bounded allowlist output");
        try{Collector.WriteNew(report,r);throw new Exception("overwrote report");}catch(IOException){}
        Check(raw.SequenceEqual(File.ReadAllBytes(report)),"CreateNew preserves output");
        Check(Collector.Collect(root,null).Reasons.Contains("missing_map"),"missing explicit local map");
        Check(Collector.Collect(root,Path.Combine(root,"unrelated.txt")).Reasons.Contains("mapping_path"),"unrelated path refused before read");
        Write(map,"# changed\n"+Mapping("Cow"));Check(Collector.Collect(root,map).Reasons.Contains("mapping_hash"),"map hash mismatch");
        Write(map,Mapping("MissingCow"));ManifestFile(manifest,jar,map);
        Check(Collector.Collect(root,map).Facts.Values.All(x=>x==null),"same hash but missing/wrong class namespace refuses");
        Write(map,Mapping("Cow"));ManifestFile(manifest,jar,map);
        string originalManifest=File.ReadAllText(manifest);Write(manifest,originalManifest.Replace("\"1.21.1\"","\"1.21.8\""));
        Check(Collector.Collect(root,map).Reasons.Contains("wrong_version"),"wrong version");
        Write(manifest,"{\"id\":\"1.21.1\",\"id\":\"1.21.8\"}");Check(Collector.Collect(root,map).Reasons.Contains("json_duplicate"),"duplicate JSON");
        ManifestFile(manifest,jar,map);
        Throws(()=>Names.Read(Bytes(Mapping("Cow")+A+"Cow -> "+ALIAS+"Other:\n")),"mapping_ambiguous");
        string duplicate=Path.Combine(root,"duplicate.jar"),traverse=Path.Combine(root,"traverse.jar");
        BadZip(duplicate,"duplicate.class","duplicate.class");BadZip(traverse,"../escape.class","version.json");
        Throws(()=>{using(var f=Guard.Open(duplicate,Collector.JarLimit))using(var z=new LocalZip(f)){} },"zip_duplicate");
        Throws(()=>{using(var f=Guard.Open(traverse,Collector.JarLimit))using(var z=new LocalZip(f)){} },"zip_name");
        string oversize=Path.Combine(root,"oversize.bin");using(var f=new FileStream(oversize,FileMode.CreateNew))f.SetLength(Collector.JarLimit+1);
        Throws(()=>{using(var f=Guard.Open(oversize,Collector.JarLimit)){} },"input_size");
        string second=Path.Combine(root,"second");Directory.CreateDirectory(Collector.VersionDir(second));
        File.Copy(manifest,Path.Combine(Collector.VersionDir(second),"1.21.1.json"));
        Throws(()=>Collector.Pick(new[]{root,second},null),"ambiguous_root");
        Check(Guard.EqualPath(Collector.Pick(new[]{root,second},root),root),"explicit root disambiguates");
        // Workflow creates only this synthetic junction/symlink, never
        // touches an actual local installation.
        Throws(()=>Guard.NoLinks(link),"reparse_path");
        Console.WriteLine("LOCAL_EGG_EVIDENCE_SYNTHETIC_OK owner_order_overload_override_alias_cfg=1 attributes_handed_native_signatures=1 final_rng_branch_dominance_conditional_registry_store_negatives=1 exact_transformed_values_and_temporary_registry_refused=1");
        Console.WriteLine("LOCAL_EGG_EVIDENCE_REFUSALS_OK no_mapping_guess=1 version_hash_namespace=1 duplicate_traversal_size_path=1 bounded_create_new_readonly=1");
        return 0;
    }
}
