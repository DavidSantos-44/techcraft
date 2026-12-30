// Original bounded Spider evidence extractor. Reads only authenticated local class metadata.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace TechCraft.LocalEggEvidence {
internal sealed class SpiderReport {
    internal static readonly string[] Keys={
        "spider_type_field_binding","spider_type_category","spider_size_width_f32_bits","spider_size_height_f32_bits",
        "spider_factory_target","spider_placement_registration","spider_placement_type_field","spider_heightmap_field",
        "spider_predicate_target","spider_predicate_dispatch","spider_static_predicate_semantics",
        "spider_finalize_declarations","spider_finalize_super","spider_group_constructor","spider_group_condition","spider_group_return",
        "spider_jockey_creation","spider_jockey_mount","spider_jockey_rng_receiver","spider_jockey_roll",
        "spider_effect_group_action","spider_effect_rng_argument","spider_effect_group_draw_receiver","spider_effect_group_draw_bound","spider_effect_apply","spider_effect_rng_receiver","spider_effect_roll",
        "spider_rng_order","spider_rng_persistence","spider_biome_weights"
    };
    internal readonly SortedDictionary<string,string> Facts=new SortedDictionary<string,string>(StringComparer.Ordinal);
    internal readonly SortedSet<string> Reasons=new SortedSet<string>(StringComparer.Ordinal);
    internal readonly Provenance Source=new Provenance();internal string Version="";
    internal SpiderReport(){foreach(string k in Keys)Facts.Add(k,null);}
    internal void Known(string key,string value){
        if(value==null)return;
        Guard.Need(Facts.ContainsKey(key)&&value.Length<=320&&Regex.IsMatch(value,@"^[A-Za-z0-9_.$<>,:;()\[\]+\->=]+$"),"report_schema");
        string old=Facts[key];Guard.Need(old==null||old==value,"fact_ambiguous");Facts[key]=value;
    }
    internal string Status{get{return Reasons.Count==0&&Facts.Values.All(x=>x!=null)&&Source.Side=="client_manifest_self_match"?"OBSERVED_LOCAL":"INSUFFICIENT";}}
    internal byte[] Encode(){
        var b=new StringBuilder();b.Append("{\"schema\":\"tc-spider-local-evidence-v1\",\"status\":").Append(Json.Quote(Status)).Append(",\"version\":").Append(Json.Quote(Version));
        b.Append(",\"source\":{\"side\":").Append(Json.Quote(Source.Side)).Append(",\"jar_sha1\":").Append(Json.Quote(Source.JarSha1)).Append(",\"jar_sha256\":").Append(Json.Quote(Source.JarSha256))
            .Append(",\"mapping_sha1\":").Append(Json.Quote(Source.MapSha1)).Append(",\"mapping_sha256\":").Append(Json.Quote(Source.MapSha256)).Append("}");
        b.Append(",\"reasons\":[");bool first=true;foreach(string r in Reasons){if(!first)b.Append(',');first=false;Guard.Need(Regex.IsMatch(r,@"^[a-z_]+$")&&r.Length<=64,"report_schema");b.Append(Json.Quote(r));}
        b.Append("],\"facts\":{");first=true;foreach(var f in Facts){if(!first)b.Append(',');first=false;b.Append(Json.Quote(f.Key)).Append(":{\"state\":").Append(Json.Quote(f.Value==null?"unknown":"known"));
            if(f.Value!=null)b.Append(",\"value\":").Append(Json.Quote(f.Value));b.Append('}');}
        b.Append("}}\n");byte[] bytes=new UTF8Encoding(false).GetBytes(b.ToString());Guard.Need(bytes.Length<=16384,"report_size");return bytes;
    }
}
internal sealed class SpiderEvidence {
    internal const string E="net/minecraft/world/entity/", L="net/minecraft/world/level/", Spider=E+"monster/Spider", Monster=E+"monster/Monster", Skeleton=E+"monster/Skeleton",
        Group=Spider+"$SpiderEffectsGroupData", EntityType=E+"EntityType", Builder=EntityType+"$Builder", Category=E+"MobCategory",
        Placements=E+"SpawnPlacements", Predicate=Placements+"$SpawnPredicate", Height=L+"levelgen/Heightmap$Types", Placement=E+"SpawnPlacementType", PlacementTypes=E+"SpawnPlacementTypes";
    private static readonly HashSet<string> allow=new HashSet<string>(new[]{Spider,Monster,Skeleton,E+"monster/AbstractSkeleton",Group,EntityType,Builder,EntityType+"$EntityFactory",Category,
        Placements,Predicate,Placements+"$Type",Placement,PlacementTypes,Height,E+"Mob",E+"PathfinderMob",E+"LivingEntity",E+"Entity",E+"SpawnGroupData",E+"MobSpawnType",
        "net/minecraft/world/DifficultyInstance","net/minecraft/core/BlockPos","net/minecraft/core/Holder","net/minecraft/world/effect/MobEffectInstance","net/minecraft/world/effect/MobEffects",
        "net/minecraft/util/RandomSource","net/minecraft/world/level/levelgen/LegacyRandomSource",L+"Level",L+"LevelAccessor",L+"ServerLevelAccessor","net/minecraft/server/level/ServerLevel"});
    internal static bool Allowed(string n){return n!=null&&allow.Contains(n);}
    private readonly Catalog cat;internal SpiderEvidence(Catalog c){cat=c;}
    private string D(string ret,params string[] args){return "("+String.Concat(args.Select(cat.Names.Type).ToArray())+")"+cat.Names.Type(ret);}
    private static string Human(Member m){return m==null?null:m.Owner.Replace('/','.')+"."+m.Name;}
    private static bool ExactMember(Member a,Member b){return a!=null&&b!=null&&a.Key==b.Key;}
    private ClassDef C(string n){return cat.LoadOriginal(n);}
    private Member NamedField(string owner,string name){
        var x=cat.Names.NamedAll(owner,name).Where(m=>!m.Desc.StartsWith("(",StringComparison.Ordinal)).ToList();
        if(x.Count!=1)return null;int flags;return C(owner).Fields.TryGetValue(x[0].Alias+"|"+x[0].Desc,out flags)&&(flags&8)!=0?x[0]:null;
    }
    private static string Fld(Member m){return m==null?null:"field:"+m.Owner+"."+m.Name+"@static";}
    private static string FieldName(V v,string owner){
        if(v==null)return null;string head="field:"+owner+".",tail="@static";
        if(!v.Origin.StartsWith(head,StringComparison.Ordinal)||!v.Origin.EndsWith(tail,StringComparison.Ordinal))return null;
        string n=v.Origin.Substring(head.Length,v.Origin.Length-head.Length-tail.Length);
        return Regex.IsMatch(n,@"^[A-Za-z0-9_$]+$")?owner.Replace('/','.')+"."+n:null;
    }
    private static int Pc(V v,string prefix) {
        int n;return v!=null&&v.Origin.StartsWith(prefix,StringComparison.Ordinal)&&Int32.TryParse(v.Origin.Substring(prefix.Length),NumberStyles.None,CultureInfo.InvariantCulture,out n)?n:-1;
    }
    private static bool Same(V a,V b){return a!=null&&b!=null&&a.Same(b)&&!a.Origin.Contains("?");}
    private static bool Origin(V v,Call c){string o=c==null?null:c.ResultOrigin();return v!=null&&o!=null&&v.Origin==o;}
    private static Call AtOrigin(Flow f,V v){
        var hits=f.Calls.Values.Where(c=>Origin(v,c)).ToList();return hits.Count==1?hits[0]:null;
    }
    private static string F32(V v){
        uint bits;if(v==null||!Regex.IsMatch(v.Origin,@"^f32:[0-9a-f]{8}$")||!UInt32.TryParse(v.Origin.Substring(4),NumberStyles.HexNumber,CultureInfo.InvariantCulture,out bits))return null;
        float n=BitConverter.ToSingle(BitConverter.GetBytes(bits),0);return !Single.IsNaN(n)&&!Single.IsInfinity(n)?bits.ToString("x8",CultureInfo.InvariantCulture):null;
    }
    private static string Int(V v){
        int n;return v!=null&&v.Origin.StartsWith("num:",StringComparison.Ordinal)&&Int32.TryParse(v.Origin.Substring(4),NumberStyles.Integer,CultureInfo.InvariantCulture,out n)?n.ToString(CultureInfo.InvariantCulture):null;
    }
    private static string PositiveF32(V v){
        string x=F32(v);if(x==null)return null;float n=BitConverter.ToSingle(BitConverter.GetBytes(UInt32.Parse(x,NumberStyles.HexNumber,CultureInfo.InvariantCulture)),0);
        return n>0?x:null;
    }
    // Only the standard static no-capture lambda metafactory with an
    // exactly matching direct SAM/type/target descriptor is a fact.
    // A constructor handle, capture, bridge, wrapper or unrelated target
    // remains opaque; never execute or emit the referenced code.
    internal static Member DirectStaticReference(Catalog cat,ClassDef c,CP indy){
        Guard.Need(indy.Tag==18&&c.Bootstraps!=null&&indy.A>=0&&indy.A<c.Bootstraps.Length,"bootstrap_format");
        CP nt=c.C(indy.B);Guard.Need(nt.Tag==12,"bootstrap_format");
        var site=Sig.Parse(c.U(nt.B));var b=c.Bootstraps[indy.A];CP h=c.C(b.Handle);Guard.Need(h.Tag==15,"bootstrap_format");
        var raw=c.RawMember(h.B);
        const string metafactory="(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";
        if(h.A!=6||raw.Item1!="java/lang/invoke/LambdaMetafactory"||raw.Item2!="metafactory"||raw.Item3!=metafactory||b.Args.Length!=3||site.Args.Count!=0)return null;
        CP sam=c.C(b.Args[0]),target=c.C(b.Args[1]),inst=c.C(b.Args[2]);
        if(sam.Tag!=16||target.Tag!=15||inst.Tag!=16||target.A!=6)return null;
        string desc=c.U(sam.A),actual=c.U(inst.A);
        if(desc==null||desc!=actual||!site.Ret.StartsWith("L",StringComparison.Ordinal)||!site.Ret.EndsWith(";",StringComparison.Ordinal))return null;
        string iface=site.Ret.Substring(1,site.Ret.Length-2);
        if(cat.Names.Original(iface)!=Predicate)return null;
        var im=cat.Load(iface).Exact(c.U(nt.A),desc);if(im==null||(im.Flags&8)!=0||(im.Flags&0x400)==0)return null;
        var t=c.RawMember(target.B);if(t.Item3!=desc)return null;
        var member=cat.Resolve(t.Item1,t.Item2,t.Item3);if(member==null||!Allowed(member.Owner))return null;
        var m=cat.LoadOriginal(member.Owner).Exact(member.Alias,member.Desc);
        if(m==null||(m.Flags&8)==0||(m.Flags&0x400)!=0||m.Code==null)return null;
        return member;
    }
    // Scan all methods in the actual owner for direct uses of its exact
    // private register method; only one static-init root is accepted.
    private MethodDef RootFor(ClassDef owner,Member register){
        var hits=new List<MethodDef>();foreach(var m in owner.Methods){
            if(m.Code==null)continue;bool found=false;
            for(int p=0;p<m.Code.Length;){Ins i=Flow.Decode(m.Code,p);p=i.Next;
                if(i.Op<182||i.Op>185)continue;var raw=owner.RawMember(i.Arg);
                if(raw.Item1==owner.Alias&&raw.Item2==register.Alias&&raw.Item3==register.Desc)found=true;
            }
            if(found)hits.Add(m);
        }
        for(int i=1;i<owner.Pool.Length;i++){
            CP h=owner.Pool[i];if(h==null||h.Tag!=15)continue;
            var raw=owner.RawMember(h.B);if(raw.Item1==owner.Alias&&raw.Item2==register.Alias&&raw.Item3==register.Desc)return null;
        }
        return hits.Count==1&&hits[0].Name=="<clinit>"&&hits[0].Desc=="()V"&&(hits[0].Flags&8)!=0?hits[0]:null;
    }
    internal void Registry(SpiderReport r){
        ClassDef c=C(Placements);
        var methods=cat.Names.NamedAll(Placements,"register").Where(m=>{
            var sig=Sig.Parse(m.Desc);
            return sig.Args.Count==4&&sig.Ret=="V"&&sig.Args[0]==cat.Names.Type(EntityType.Replace('/','.'))
                &&sig.Args[2]==cat.Names.Type(Height.Replace('/','.'))&&sig.Args[3]==cat.Names.Type(Predicate.Replace('/','.'))
                &&(sig.Args[1]==cat.Names.Type(Placement.Replace('/','.'))||sig.Args[1]==cat.Names.Type((Placements+"$Type").Replace('/','.')));
        }).ToList();if(methods.Count!=1)return;
        Member reg=methods[0];MethodDef decl=c.Exact(reg.Alias,reg.Desc);
        if(decl==null||(decl.Flags&10)!=10)return;
        MethodDef root=RootFor(c,reg);if(root==null)return;Flow f=Flow.Analyze(cat,c,root);if(!f.Complete)return;
        var all=f.Calls.Values.Where(x=>x.RawOwner==c.Alias&&x.RawName==reg.Alias&&x.RawDesc==reg.Desc).ToList();
        if(all.Count==0||all.Any(x=>!ExactMember(x.M,reg)||x.Args.Length!=4||FieldName(x.Args[0],EntityType)==null))return;
        if(f.Calls.Values.Any(x=>x.M==null||x.RawOwner==c.Alias&&!ExactMember(x.M,reg)))return;
        Member type=NamedField(EntityType,"SPIDER");if(type==null)return;
        var selected=all.Where(x=>x.Args[0].Origin==Fld(type)).ToList();if(selected.Count!=1)return;Call call=selected[0];
        if(!f.AllNormalExitsAfter(call.PC)||f.OnCycle(call.PC))return;
        string placement=FieldName(call.Args[1],PlacementTypes)??FieldName(call.Args[1],Placements+"$Type");
        string height=FieldName(call.Args[2],Height);
        if(placement==null||height==null)return;
        r.Known("spider_placement_type_field",placement);r.Known("spider_heightmap_field",height);
        int pc=Pc(call.Args[3],"indy:");Member predicate;
        if(pc>=0&&f.DynamicTargets.TryGetValue(pc,out predicate)&&f.Dominates(pc,call.PC)&&!f.OnCycle(pc)){
            r.Known("spider_placement_registration","unique_unconditional_direct");
            r.Known("spider_predicate_target",Human(predicate));r.Known("spider_predicate_dispatch","direct_static_no_capture");
        }
    }
    internal void Dimensions(SpiderReport r){
        ClassDef c=C(EntityType);Member field=NamedField(EntityType,"SPIDER");if(field==null)return;
        int flags;if(!c.Fields.TryGetValue(field.Alias+"|"+field.Desc,out flags)||(flags&0x18)!=0x18)return;
        MethodDef root=c.Exact("<clinit>","()V");if(root==null)return;
        // No second putstatic to this exact field anywhere in its owner.
        foreach(var m in c.Methods){
            if(m.Code==null||m==root)continue;
            for(int p=0;p<m.Code.Length;){Ins i=Flow.Decode(m.Code,p);p=i.Next;
                if(i.Op==179){var raw=c.RawMember(i.Arg);if(raw.Item1==c.Alias&&raw.Item2==field.Alias&&raw.Item3==field.Desc)return;}
            }
        }
        Flow f=Flow.Analyze(cat,c,root);if(!f.Complete)return;
        var writes=f.Writes.Where(w=>ExactMember(w.Item1,field)).ToList();if(writes.Count==0||writes.Any(w=>w.Item4!=writes[0].Item4||!Same(w.Item3,writes[0].Item3)))return;
        var write=writes[0];if(!f.AllNormalExitsAfter(write.Item4)||f.OnCycle(write.Item4))return;
        Call register=AtOrigin(f,write.Item3);if(register==null||!register.Is(EntityType,"register")||!f.Dominates(register.PC,write.Item4))return;
        if(Sig.Parse(register.M.Desc).Ret!=field.Desc)return;
        var linked=register.Args.Select(x=>AtOrigin(f,x)).Where(x=>x!=null&&x.M!=null&&x.M.Owner==Builder).ToList();
        if(linked.Count!=1)return;
        Call node=linked[0],sized=null,of=null;var seen=new HashSet<int>();
        string bd=cat.Names.Type(Builder.Replace('/','.'));
        while(node!=null&&seen.Count<24&&seen.Add(node.PC)){
            if(node.M==null||node.M.Owner!=Builder||Sig.Parse(node.M.Desc).Ret!=bd||!f.Dominates(node.PC,register.PC)||f.OnCycle(node.PC))return;
            if(node.M.Name=="sized"){if(sized!=null||node.Args.Length!=2||node.M.Desc!="(FF)"+bd)return;sized=node;}
            if(node.M.Name=="of"&&node.Receiver==null){of=node;break;}
            node=AtOrigin(f,node.Receiver);
        }
        if(of==null||sized==null||!f.Before(of,sized))return;
        string wbits=PositiveF32(sized.Args[0]),hbits=PositiveF32(sized.Args[1]);if(wbits==null||hbits==null)return;
        r.Known("spider_type_field_binding","unique_unconditional_builder_write");
        r.Known("spider_size_width_f32_bits",wbits);r.Known("spider_size_height_f32_bits",hbits);
        var categories=of.Args.Select(x=>FieldName(x,Category)).Where(x=>x!=null).ToList();if(categories.Count==1)r.Known("spider_type_category",categories[0]);
        // Entity factory constructor handles are intentionally not
        // resolved by this static-method-only collector.
    }
    private string FinalizeDesc(){return D(E.Replace('/','.')+"SpawnGroupData",L.Replace('/','.')+"ServerLevelAccessor","net.minecraft.world.DifficultyInstance",E.Replace('/','.')+"MobSpawnType",E.Replace('/','.')+"SpawnGroupData");}
    private string Chain(string desc,out ClassDef spider,out MethodDef own,out Member target){
        spider=null;own=null;target=cat.Names.Named(E+"Mob","finalizeSpawn",desc);if(target==null)return null;
        var list=new List<string>();var seen=new HashSet<string>();string alias=cat.Names.Alias(Spider);
        while(alias!=null&&seen.Add(alias)&&seen.Count<=8){
            string name=cat.Names.Original(alias);
            if(name!=Spider&&name!=Monster&&name!=E+"PathfinderMob"&&name!=E+"Mob")return null;
            ClassDef c=cat.Load(alias);MethodDef m=c.Exact(target.Alias,desc);
            if(m!=null&&(m.Flags&10)!=0)return null;
            if(name==Spider){spider=c;own=m;}
            list.Add(name.Substring(name.LastIndexOf('/')+1)+":"+(m!=null?"declared":"inherited"));
            if(name==E+"Mob")return m!=null?String.Join(">",list.ToArray()):null;
            alias=c.Super;
        }return null;
    }
    private Call Unique(Flow f,Func<Call,bool> test){var list=f.Calls.Values.Where(test).ToList();return list.Count==1?list[0]:null;}
    private static string Condition(Flow f,int pc,int action){
        string outcome=f.SpiderOutcome(pc,action);if(outcome==null)return null;
        return "op"+f.Instructions[pc].Op.ToString(CultureInfo.InvariantCulture)+":"+outcome;
    }
    private sealed class Roll {internal Call Draw;internal string Receiver,Rule;}
    private Roll DirectRoll(Flow f,Call action){
        if(action==null)return null;var found=new List<Roll>();
        foreach(var d in f.Calls.Values.Where(x=>x.M!=null&&(x.M.Name=="nextInt"||x.M.Name=="nextFloat"||x.M.Name=="nextDouble")
            &&(x.M.Owner=="net/minecraft/util/RandomSource"||x.M.Owner==L+"levelgen/LegacyRandomSource"))){
            string receiver=Evidence.Receiver(d);if(receiver==null||d.ResultOrigin()==null)continue;
            foreach(var pair in f.SpiderBranches){
                if(!f.Dominates(d.PC,pair.Key))continue;string condition=Condition(f,pair.Key,action.PC);if(condition==null)continue;
                V[] a=pair.Value;string rule=null;
                if(d.M.Name=="nextInt"&&d.M.Desc=="(I)I"&&d.Args.Length==1){
                    string bound=Int(d.Args[0]);int n;if(bound==null||!Int32.TryParse(bound,out n)||n<=0)continue;
                    if(a.Length==1&&Origin(a[0],d))rule="int:"+bound+":lhs:0:"+condition;
                    if(a.Length==2&&Origin(a[0],d)&&Int(a[1])!=null)rule="int:"+bound+":lhs:"+Int(a[1])+":"+condition;
                    if(a.Length==2&&Origin(a[1],d)&&Int(a[0])!=null)rule="int:"+bound+":rhs:"+Int(a[0])+":"+condition;
                }else if(d.M.Name=="nextFloat"&&d.M.Desc=="()F"&&a.Length==1){
                    int cmp=Pc(a[0],"cmp:");var cmpRows=f.Compares.Where(x=>x.Item4==cmp).ToList();
                    if(cmp>=0&&cmpRows.Count>0&&cmpRows.All(x=>x.Item1==cmpRows[0].Item1&&Same(x.Item2,cmpRows[0].Item2)&&Same(x.Item3,cmpRows[0].Item3))){
                        var row=cmpRows[0];if((row.Item1==149||row.Item1==150)&&f.Dominates(d.PC,cmp)&&f.Dominates(cmp,pair.Key)){
                            if(Origin(row.Item2,d)&&F32(row.Item3)!=null)rule="float:"+F32(row.Item3)+":lhs:cmp"+row.Item1+":"+condition;
                            if(Origin(row.Item3,d)&&F32(row.Item2)!=null)rule="float:"+F32(row.Item2)+":rhs:cmp"+row.Item1+":"+condition;
                        }
                    }
                }
                if(rule!=null)found.Add(new Roll{Draw=d,Receiver=receiver,Rule=rule});
            }
        }
        return found.Count==1?found[0]:null;
    }
    internal void Finalizer(SpiderReport r){
        ClassDef c;MethodDef own;Member target;string desc=FinalizeDesc(),chain=Chain(desc,out c,out own,out target);
        if(chain==null)return;r.Known("spider_finalize_declarations",chain);
        if(c==null||own==null)return;Flow f=Flow.Analyze(cat,c,own);if(!f.Complete||!f.ResolvedAll)return;
        Call sup=Unique(f,x=>x.M!=null&&x.M.Name=="finalizeSpawn"&&x.M.Desc==desc&&x.RawOwner==c.Super&&x.Receiver!=null&&x.Receiver.Origin=="this"&&f.Instructions[x.PC].Op==183);
        if(sup!=null&&f.AllNormalExitsAfter(sup.PC)&&!f.OnCycle(sup.PC))r.Known("spider_finalize_super",Human(sup.M));
        Call group=Unique(f,x=>x.Is(Group,"<init>")&&x.Receiver!=null&&x.Receiver.Origin.StartsWith("new:"+Group+"#",StringComparison.Ordinal));
        if(group!=null&&!f.OnCycle(group.PC)){
            r.Known("spider_group_constructor",Human(group.M));
            var branches=f.SpiderBranches.Where(x=>x.Value.Length==1&&x.Value[0].Origin=="arg3"&&(f.Instructions[x.Key].Op==198||f.Instructions[x.Key].Op==199)&&Condition(f,x.Key,group.PC)!=null).ToList();
            if(branches.Count==1)r.Known("spider_group_condition",Condition(f,branches[0].Key,group.PC));
        }
        if(f.SpiderReturns.Count>0&&f.SpiderReturns.Values.All(v=>v.Origin=="arg3"||Origin(v,sup)||(group!=null&&Same(v,group.Receiver))))
            r.Known("spider_group_return","source_or_constructed_group");
        Call create=Unique(f,x=>x.Is(EntityType,"create")&&x.Receiver!=null&&x.Receiver.Origin==Fld(NamedField(EntityType,"SKELETON")));
        Call mount=create==null?null:Unique(f,x=>x.M!=null&&x.M.Name=="startRiding"&&Origin(x.Receiver,create)&&x.Args.Length>0&&x.Args[0].Origin=="this");
        if(create!=null){r.Known("spider_jockey_creation",Human(create.M));if(mount!=null&&f.Dominates(create.PC,mount.PC))r.Known("spider_jockey_mount",Human(mount.M));}
        Roll jockey=DirectRoll(f,create);if(jockey!=null){r.Known("spider_jockey_rng_receiver",jockey.Receiver);r.Known("spider_jockey_roll",jockey.Rule);}
        Call effect=Unique(f,x=>x.Is(Group,"setRandomEffect")&&x.Receiver!=null&&(group==null||Same(x.Receiver,group.Receiver)));
        if(effect!=null){
            r.Known("spider_effect_group_action",Human(effect.M));
            var rng=effect.Args.Select(a=>Evidence.Receiver(new Call{Receiver=a})).Where(x=>x!=null).ToList();
            if(rng.Count==1)r.Known("spider_effect_rng_argument",rng[0]);
            // Separately inspect the real group method declaration. A
            // direct bounded draw can be reported without interpreting
            // a switch/effect table or assuming its downstream outcome.
            var groupClass=C(Group);var groupMethod=groupClass.Exact(effect.M.Alias,effect.M.Desc);
            if(groupMethod!=null){
                Flow gf=Flow.Analyze(cat,groupClass,groupMethod);
                if(gf.Complete&&gf.ResolvedAll){
                    Call draw=Unique(gf,x=>x.Is("net/minecraft/util/RandomSource","nextInt")&&x.M.Desc=="(I)I");
                    if(draw!=null&&draw.Args.Length==1&&gf.AllNormalExitsAfter(draw.PC)&&!gf.OnCycle(draw.PC)){
                        string bound=Int(draw.Args[0]),receiver=Evidence.Receiver(draw);int n;
                        if(receiver!=null&&bound!=null&&Int32.TryParse(bound,out n)&&n>0){
                            r.Known("spider_effect_group_draw_receiver",receiver);r.Known("spider_effect_group_draw_bound",bound);
                        }
                    }
                }
            }
        }
        Call apply=Unique(f,x=>x.M!=null&&x.M.Name=="addEffect"&&x.Receiver!=null&&x.Receiver.Origin=="this"&&x.Args.Length>0);
        if(apply!=null&&group!=null&&f.Dominates(group.PC,apply.PC)&&apply.Args[0].Origin.StartsWith("new:net/minecraft/world/effect/MobEffectInstance#",StringComparison.Ordinal))
            r.Known("spider_effect_apply",Human(apply.M));
        Roll effectRoll=DirectRoll(f,effect);if(effectRoll!=null){r.Known("spider_effect_rng_receiver",effectRoll.Receiver);r.Known("spider_effect_roll",effectRoll.Rule);}
        if(jockey!=null&&effectRoll!=null){if(f.Before(jockey.Draw,effectRoll.Draw))r.Known("spider_rng_order","jockey_before_effect");else if(f.Before(effectRoll.Draw,jockey.Draw))r.Known("spider_rng_order","effect_before_jockey");}
    }
    internal void Inspect(SpiderReport r){
        // A structurally unsupported sub-proof stays unknown. Input
        // authentication and malformed class errors are not positive facts.
        foreach(Action proof in new Action[]{()=>Registry(r),()=>Dimensions(r),()=>Finalizer(r)}){
            try{proof();}catch(Refusal e){
                if(e.Reason!="mapping_missing"&&e.Reason!="class_scope"&&e.Reason!="class_or_version_missing")throw;
            }
        }
        // Static predicate semantics, complete RNG persistence, factory
        // constructor and named biome weights are intentionally unknown.
    }
}
internal static class SpiderCollector {
    internal static SpiderReport Collect(string root,string explicitMap){
        var r=new SpiderReport();
        try{
            string dir=Collector.VersionDir(root);Guard.NoLinks(dir);Manifest manifest;
            using(FileStream f=Guard.Open(Path.Combine(dir,"1.21.1.json"),1048576))manifest=Manifest.Read(Guard.Read(f,1048576));
            using(FileStream jar=Guard.Open(Path.Combine(dir,"1.21.1.jar"),Collector.JarLimit)){
                string sh=Guard.Hash(jar,true),sha=Guard.Hash(jar,false);Guard.Need(sh==manifest.ClientHash,"jar_hash");
                using(var z=new LocalZip(jar)){
                    Manifest.Embedded(z);r.Version="1.21.1";r.Source.Side="client_manifest_self_match";r.Source.JarSha1=sh;r.Source.JarSha256=sha;
                    string mp=Collector.MappingPath(root,explicitMap);if(mp==null){r.Reasons.Add("missing_map");return r;}
                    using(FileStream map=Guard.Open(mp,Collector.MapLimit)){
                        string mh=Guard.Hash(map,true),ms=Guard.Hash(map,false);Guard.Need(mh==manifest.MapHash,"mapping_hash");
                        byte[] raw=Guard.Read(map,(int)Collector.MapLimit);Names n=Names.Read(raw);Array.Clear(raw,0,raw.Length);
                        var c=new Catalog(n,z,false,true);c.LoadOriginal(SpiderEvidence.Spider);c.LoadOriginal(SpiderEvidence.EntityType);c.LoadOriginal(SpiderEvidence.Placements);
                        r.Source.MapSha1=mh;r.Source.MapSha256=ms;new SpiderEvidence(c).Inspect(r);
                        Guard.Need(Guard.Hash(map,true)==mh&&Guard.Hash(map,false)==ms,"changed_input");
                    }
                }Guard.Need(Guard.Hash(jar,true)==sh&&Guard.Hash(jar,false)==sha,"changed_input");
            }
            if(r.Facts.Values.Any(x=>x==null))r.Reasons.Add("incomplete_facts");
        }catch(Refusal e){var n=new SpiderReport();n.Version=r.Version;n.Source.Side=r.Source.Side;n.Source.JarSha1=r.Source.JarSha1;n.Source.JarSha256=r.Source.JarSha256;if(e.Reason=="changed_input")n=new SpiderReport();n.Reasons.Add(e.Reason);r=n;}
        catch(Exception){r=new SpiderReport();r.Reasons.Add("io_or_format");}
        return r;
    }
    internal static void WriteNew(string path,SpiderReport r){
        string p=Guard.Exact(path);Guard.NoLinks(Path.GetDirectoryName(p));byte[] bytes=r.Encode();
        using(var file=new FileStream(p,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
            Guard.Need(Guard.EqualPath(Guard.HandlePath(file),p),"handle_path");Guard.NoLinks(p);file.Write(bytes,0,bytes.Length);file.Flush(true);
        }
    }
}
internal static class LocalSpiderEvidence {
    internal static int Run(string[] args){
        SpiderReport report;
        try{
            string root=null,map=null;
            for(int i=0;i<args.Length;i++){
                if(args[i]=="--root"&&root==null&&i+1<args.Length)root=args[++i];
                else if(args[i]=="--mapping"&&map==null&&i+1<args.Length)map=args[++i];
                else throw new Refusal("arguments");
            }
            Guard.Need(Guard.Windows,"unsupported_platform");
            string profile=Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),appdata=Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
            Guard.Need(!String.IsNullOrWhiteSpace(profile)&&!String.IsNullOrWhiteSpace(appdata),"version_install_missing");
            string selected=Collector.Pick(new[]{Path.Combine(profile,"curseforge","minecraft","Install"),Path.Combine(appdata,".minecraft")},root);
            report=SpiderCollector.Collect(selected,map);
        }catch(Refusal e){report=new SpiderReport();report.Reasons.Add(e.Reason);}catch(Exception){report=new SpiderReport();report.Reasons.Add("io_or_format");}
        try{
            string name="Evidencia-Aranha-Java-"+DateTime.UtcNow.ToString("yyyyMMdd-HHmmss-fff",CultureInfo.InvariantCulture)+".json";
            SpiderCollector.WriteNew(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,name),report);Console.WriteLine(report.Status);return report.Status=="OBSERVED_LOCAL"?0:2;
        }catch(Exception){Console.WriteLine("INSUFFICIENT");return 3;}
    }
}
}
