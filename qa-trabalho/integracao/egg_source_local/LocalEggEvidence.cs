// Original offline factual collector. No network, game execution, or dumps.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Win32.SafeHandles;

namespace TechCraft.LocalEggEvidence {
internal sealed class Refusal : Exception {
    internal readonly string Reason;
    internal Refusal(string reason) { Reason=reason; }
}
internal static class Guard {
    internal static void Need(bool ok,string reason) {if(!ok)throw new Refusal(reason);}
    internal static bool Windows {get {return Environment.OSVersion.Platform==PlatformID.Win32NT;}}
    internal static string Exact(string s) {return Path.GetFullPath(s).TrimEnd(Path.DirectorySeparatorChar,Path.AltDirectorySeparatorChar);}
    internal static bool EqualPath(string a,string b) {return string.Equals(a,b,Windows?StringComparison.OrdinalIgnoreCase:StringComparison.Ordinal);}
    internal static void NoLinks(string path) {
        string p=Path.GetFullPath(path);
        while(!String.IsNullOrEmpty(p)){
            FileAttributes a=File.GetAttributes(p);
            Need((a&FileAttributes.ReparsePoint)==0,"reparse_path");
            string prev=Path.GetDirectoryName(p);
            if(prev==null||prev==p)break;
            p=prev;
        }
    }
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    private static extern uint GetFinalPathNameByHandle(SafeFileHandle h,StringBuilder p,uint n,uint flags);
    [DllImport("libc", SetLastError=true)]
    private static extern IntPtr readlink(string path,byte[] buffer,UIntPtr length);
    internal static string HandlePath(FileStream f){
        if(Windows){
            var b=new StringBuilder(32768);
            uint n=GetFinalPathNameByHandle(f.SafeFileHandle,b,(uint)b.Capacity,0);
            Need(n>0&&n<b.Capacity,"handle_path");
            string s=b.ToString();
            if(s.StartsWith(@"\\?\UNC\",StringComparison.OrdinalIgnoreCase))s=@"\\"+s.Substring(8);
            else if(s.StartsWith(@"\\?\",StringComparison.OrdinalIgnoreCase))s=s.Substring(4);
            return Exact(s);
        }
        var buf=new byte[32768];
        string fd="/proc/self/fd/"+f.SafeFileHandle.DangerousGetHandle().ToInt64().ToString(CultureInfo.InvariantCulture);
        long len=readlink(fd,buf,(UIntPtr)buf.Length).ToInt64();
        Need(len>0&&len<buf.Length,"handle_path");
        string final=new UTF8Encoding(false,true).GetString(buf,0,(int)len);
        Need(!final.EndsWith(" (deleted)",StringComparison.Ordinal),"handle_path");return Exact(final);
    }
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    private static extern SafeFileHandle CreateFile(string p,uint access,uint share,IntPtr security,uint disposition,uint flags,IntPtr template);
    [DllImport("kernel32.dll",SetLastError=true)] private static extern uint GetFileType(SafeFileHandle h);
    [StructLayout(LayoutKind.Sequential)]
    private struct FileInfoNative{public uint Attributes,CreationLow,CreationHigh,AccessLow,AccessHigh,WriteLow,WriteHigh,Volume,SizeHigh,SizeLow,Links,IndexHigh,IndexLow;}
    [DllImport("kernel32.dll",SetLastError=true)] private static extern bool GetFileInformationByHandle(SafeFileHandle h,out FileInfoNative i);
    [DllImport("libc",SetLastError=true)] private static extern int open(string path,int flags);
    [DllImport("libc",SetLastError=true)] private static extern int statx(int fd,string path,int flags,uint mask,byte[] buffer);
    internal static FileStream Open(string path,long max) {
        string p=Exact(path);NoLinks(p);
        var a=File.GetAttributes(p);Need((a&(FileAttributes.Directory|FileAttributes.ReparsePoint|FileAttributes.Device))==0,"nonregular_file");
        FileStream f=null;SafeFileHandle h=null;
        try{
            if(Windows){
                // OPEN_EXISTING, read/share read only, OPEN_REPARSE_POINT.
                h=CreateFile(p,0x80000000U,1,IntPtr.Zero,3,0x08200000U,IntPtr.Zero);
                Need(h!=null&&!h.IsInvalid&&GetFileType(h)==1,"nonregular_file");
                FileInfoNative i;Need(GetFileInformationByHandle(h,out i)&&(i.Attributes&0x410U)==0,"nonregular_file");
            }else{
                // Linux synthetic validation only: O_RDONLY|NONBLOCK|
                // NOFOLLOW|CLOEXEC, fixed statx ABI checks actual handle.
                int fd=open(p,0x00080000|0x00020000|0x00000800);
                Need(fd>=0,"nonregular_file");h=new SafeFileHandle(new IntPtr(fd),true);
                byte[] b=new byte[256];
                Need(statx(fd,"",0x1000,1,b)==0&&(BitConverter.ToUInt32(b,0)&1)!=0&&(BitConverter.ToUInt16(b,28)&0xf000)==0x8000,"nonregular_file");
            }
            f=new FileStream(h,FileAccess.Read,4096,false);h=null;
            Need(EqualPath(HandlePath(f),p),"handle_path");NoLinks(p);
            Need(f.Length>0&&f.Length<=max,"input_size");return f;
        }catch{if(f!=null)f.Dispose();if(h!=null)h.Dispose();throw;}
    }
    internal static byte[] Read(FileStream f,int max){
        Need(f.Length>0&&f.Length<=max,"input_size");f.Position=0;
        var b=new byte[(int)f.Length];int i=0;
        while(i<b.Length){int n=f.Read(b,i,b.Length-i);Need(n>0,"truncated");i+=n;}
        Need(f.ReadByte()==-1,"changed_input");return b;
    }
    internal static string Hash(Stream s,bool sha1){
        s.Position=0;using(HashAlgorithm h=sha1?(HashAlgorithm)SHA1.Create():SHA256.Create()){
            string hex=BitConverter.ToString(h.ComputeHash(s)).Replace("-","").ToLowerInvariant();s.Position=0;return hex;
        }
    }
    internal static string Text(byte[] b){return new UTF8Encoding(false,true).GetString(b);}
    internal static bool Hex(string s,int n){return s!=null&&s.Length==n&&Regex.IsMatch(s,"^[0-9a-fA-F]+$");}
}
internal sealed class Json {
    private readonly string s;private int p;private int nodes;
    private Json(string s){this.s=s;}
    internal static object Parse(byte[] bytes){var j=new Json(Guard.Text(bytes));object v=j.Value(0);j.Ws();Guard.Need(j.p==j.s.Length,"json_format");return v;}
    private void Ws(){while(p<s.Length&&" \r\n\t".IndexOf(s[p])>=0)p++;}
    private char Peek(){Ws();Guard.Need(p<s.Length,"json_format");return s[p];}
    private void Take(char c){Guard.Need(Peek()==c,"json_format");p++;}
    private string Str(){
        Take('"');var b=new StringBuilder();
        while(p<s.Length){char c=s[p++];if(c=='"')return b.ToString();Guard.Need(c>=32,"json_format");
            if(c=='\\'){
                Guard.Need(p<s.Length,"json_format");c=s[p++];
                if(c=='u'){Guard.Need(p+4<=s.Length,"json_format");ushort u;Guard.Need(UInt16.TryParse(s.Substring(p,4),NumberStyles.HexNumber,CultureInfo.InvariantCulture,out u),"json_format");p+=4;c=(char)u;}
                else {int k="\"\\/bfnrt".IndexOf(c);Guard.Need(k>=0,"json_format");c="\"\\/\b\f\n\r\t"[k];}
            }
            b.Append(c);Guard.Need(b.Length<=262144,"json_size");
        }throw new Refusal("json_format");
    }
    private object Value(int d){
        Guard.Need(d<=32&&++nodes<=200000,"json_size");
        char c=Peek();
        if(c=='"')return Str();
        if(c=='{'){
            p++;var m=new Dictionary<string,object>(StringComparer.Ordinal);if(Peek()=='}'){p++;return m;}
            while(true){string k=Str();Guard.Need(!m.ContainsKey(k),"json_duplicate");Take(':');m.Add(k,Value(d+1));char z=Peek();p++;if(z=='}')return m;Guard.Need(z==',',"json_format");}
        }
        if(c=='['){p++;var l=new List<object>();if(Peek()==']'){p++;return l;}while(true){l.Add(Value(d+1));char z=Peek();p++;if(z==']')return l;Guard.Need(z==',',"json_format");}}
        foreach(string k in new[]{"true","false","null"})if(s.Length-p>=k.Length&&s.Substring(p,k.Length)==k){p+=k.Length;return k=="null"?null:(object)(k=="true");}
        int at=p;while(p<s.Length&&"-+eE.0123456789".IndexOf(s[p])>=0)p++;
        string n=s.Substring(at,p-at);Guard.Need(Regex.IsMatch(n,@"^-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?$"),"json_format");
        return new Number(n);
    }
    internal sealed class Number{internal readonly string V;internal Number(string v){V=v;}}
    internal static Dictionary<string,object> Obj(object x){var d=x as Dictionary<string,object>;Guard.Need(d!=null,"json_format");return d;}
    internal static object Get(Dictionary<string,object> d,string k){object v;Guard.Need(d.TryGetValue(k,out v),"manifest_field_missing");return v;}
    internal static string S(Dictionary<string,object> d,string k){var s=Get(d,k) as string;Guard.Need(s!=null,"json_format");return s;}
    internal static string Quote(string s){
        var b=new StringBuilder("\"");foreach(char c in s){if(c=='"'||c=='\\')b.Append('\\').Append(c);else if(c<32||c>126)b.Append("\\u").Append(((int)c).ToString("x4"));else b.Append(c);}return b.Append('"').ToString();
    }
}
internal sealed class LocalZip : IDisposable {
    private readonly ZipArchive z;private readonly Dictionary<string,ZipArchiveEntry> entries=new Dictionary<string,ZipArchiveEntry>(StringComparer.Ordinal);
    private long opened;internal LocalZip(Stream bytes){
        z=new ZipArchive(bytes,ZipArchiveMode.Read,true);long total=0;int count=0;
        foreach(var e in z.Entries){
            string n=e.FullName;
            Guard.Need(++count<=220000&&n.Length<=1024&&n.Length>0&&!n.Contains("\\")&&!n.Contains("\0")&&!n.Contains(":")&&!n.StartsWith("/")&&!n.Split('/').Any(x=>x==".."||x=="."),"zip_name");
            Guard.Need(!entries.ContainsKey(n),"zip_duplicate");entries.Add(n,e);
            Guard.Need(e.Length>=0&&e.Length<=134217728L&&e.CompressedLength>=0,"zip_size");
            total+=e.Length;Guard.Need(total<=4294967296L,"zip_size");
        }
    }
    internal byte[] Read(string name,int limit){
        ZipArchiveEntry e;Guard.Need(entries.TryGetValue(name,out e),"class_or_version_missing");
        Guard.Need(e.Length>=1&&e.Length<=limit&&opened+e.Length<=48*1024*1024,"zip_size");opened+=e.Length;
        var b=new byte[(int)e.Length];int i=0;
        using(var s=e.Open()){while(i<b.Length){int n=s.Read(b,i,b.Length-i);Guard.Need(n>0,"zip_truncated");i+=n;}Guard.Need(s.ReadByte()==-1,"zip_size");}
        return b;
    }
    internal bool Has(string name){return entries.ContainsKey(name);}
    public void Dispose(){z.Dispose();}
}
internal sealed class Provenance {
    internal string JarSha1="",JarSha256="",MapSha1="",MapSha256="",Side="none";
}
internal sealed class Manifest {
    internal string ClientHash,MapHash;
    internal static Manifest Read(byte[] raw){
        var j=Json.Obj(Json.Parse(raw));Guard.Need(Json.S(j,"id")=="1.21.1"&&!j.ContainsKey("inheritsFrom"),"wrong_version");
        var d=Json.Obj(Json.Get(j,"downloads"));var c=Json.Obj(Json.Get(d,"client"));var m=Json.Obj(Json.Get(d,"client_mappings"));
        string a=Json.S(c,"sha1").ToLowerInvariant(),b=Json.S(m,"sha1").ToLowerInvariant();
        Guard.Need(Guard.Hex(a,40)&&Guard.Hex(b,40),"manifest_hash");return new Manifest{ClientHash=a,MapHash=b};
    }
    internal static void Embedded(LocalZip z){
        var j=Json.Obj(Json.Parse(z.Read("version.json",1048576)));
        Guard.Need(Json.S(j,"id")=="1.21.1","wrong_version");
    }
}

internal sealed class Member {
    internal string Owner,Name,Desc,Alias;
    internal string Key {get{return Owner+"."+Name+Desc;}}
}
internal sealed class Names {
    internal readonly Dictionary<string,string> Classes=new Dictionary<string,string>(StringComparer.Ordinal);
    internal readonly Dictionary<string,string> Reverse=new Dictionary<string,string>(StringComparer.Ordinal);
    private readonly List<string[]> rawMembers=new List<string[]>();
    private readonly Dictionary<string,List<Member>> original=new Dictionary<string,List<Member>>(StringComparer.Ordinal);
    private readonly Dictionary<string,List<Member>> aliases=new Dictionary<string,List<Member>>(StringComparer.Ordinal);
    internal static bool Name(string s){return Regex.IsMatch(s,@"^[A-Za-z_$][A-Za-z0-9_$.]*$");}
    private static string Slashes(string s){return s.Replace('.','/');}
    internal static Names Read(byte[] raw){
        var n=new Names();string owner=null;
        string t=Guard.Text(raw);
        using(var r=new StringReader(t)){string line;int count=0;
            while((line=r.ReadLine())!=null){
                Guard.Need(++count<=2000000&&line.Length<=8192,"mapping_size");
                if(line.Length==0||line.TrimStart().StartsWith("#",StringComparison.Ordinal))continue;
                if(!Char.IsWhiteSpace(line[0])){
                    var m=Regex.Match(line,@"^([A-Za-z_$][A-Za-z0-9_$.]*) -> ([A-Za-z_$][A-Za-z0-9_$.]*):$");
                    Guard.Need(m.Success,"mapping_namespace");owner=Slashes(m.Groups[1].Value);string alias=Slashes(m.Groups[2].Value);
                    Guard.Need(!n.Classes.ContainsKey(owner)&&!n.Reverse.ContainsKey(alias),"mapping_ambiguous");n.Classes.Add(owner,alias);n.Reverse.Add(alias,owner);
                }else{
                    Guard.Need(owner!=null,"mapping_namespace");
                    // ProGuard line ranges are optional. Repeated source-line
                    // aliases are deduplicated only when their exact tuple matches.
                    var m=Regex.Match(line,@"^\s+(?:[0-9]+:[0-9]+:)?([A-Za-z_$][A-Za-z0-9_$.\[\]]*|void) ([A-Za-z_$<>][A-Za-z0-9_$<>]*)(?:\(([^)]*)\)(?::[0-9]+(?::[0-9]+)?)?)? -> ([A-Za-z_$<>][A-Za-z0-9_$<>]*)$");
                    // Some mappings include inlined source method names with
                    // qualifiers; ignore unrecognized unrelated records, never
                    // interpret absence of a mapping row as absence of a method.
                    if(!m.Success)continue;
                    if(!n.rawMembers.Any()||n.rawMembers.Count<750000)
                        n.rawMembers.Add(new[]{owner,m.Groups[1].Value,m.Groups[2].Value,m.Groups[3].Success?m.Groups[3].Value:null,m.Groups[4].Value});
                    else throw new Refusal("mapping_size");
                }
            }
        }
        foreach(var a in n.rawMembers){
            string d=n.Type(a[1]);if(a[3]!=null)d="("+String.Concat(a[3].Length==0?new string[0]:a[3].Split(',').Select(n.Type).ToArray())+")"+d;
            var m=new Member{Owner=a[0],Name=a[2],Alias=a[4],Desc=d};
            n.Add(n.original,m.Owner+"|"+m.Name+"|"+d,m);n.Add(n.aliases,n.Classes[m.Owner]+"|"+m.Alias+"|"+d,m);
        }
        return n;
    }
    private void Add(Dictionary<string,List<Member>> index,string key,Member m){
        List<Member> l;if(!index.TryGetValue(key,out l)){l=new List<Member>();index.Add(key,l);}
        if(!l.Any(x=>x.Owner==m.Owner&&x.Name==m.Name&&x.Alias==m.Alias&&x.Desc==m.Desc))l.Add(m);
    }
    internal string Type(string raw){
        string s=raw.Trim();if(s.EndsWith("[]",StringComparison.Ordinal))return "["+Type(s.Substring(0,s.Length-2));
        switch(s){case "int":return "I";case "boolean":return "Z";case "void":return "V";case "double":return "D";case "float":return "F";case "long":return "J";case "byte":return "B";case "short":return "S";case "char":return "C";}
        string x=Slashes(s),v;return "L"+(Classes.TryGetValue(x,out v)?v:x)+";";
    }
    internal string Alias(string owner){string a;return Classes.TryGetValue(owner,out a)?a:null;}
    internal string Original(string a){string x;return Reverse.TryGetValue(a,out x)?x:(a.StartsWith("java/",StringComparison.Ordinal)?a:null);}
    internal Member Named(string owner,string name,string desc){
        List<Member> l;return original.TryGetValue(owner+"|"+name+"|"+desc,out l)&&l.Count==1?l[0]:null;
    }
    internal IEnumerable<Member> NamedAll(string owner,string name){return original.Values.SelectMany(e=>e).Where(x=>x.Owner==owner&&x.Name==name);}
    internal Member ByAlias(string owner,string alias,string desc){
        List<Member> l;return aliases.TryGetValue(owner+"|"+alias+"|"+desc,out l)&&l.Count==1?l[0]:null;
    }
}
internal sealed class Bin {
    internal readonly byte[] B;internal int P;internal Bin(byte[] b){B=b;}
    private void Need(int n){Guard.Need(n>=0&&P>=0&&P<=B.Length-n,"class_format");}
    internal int U1(){Need(1);return B[P++];}
    internal int U2(){return (U1()<<8)|U1();}
    internal uint U4(){return ((uint)U2()<<16)|(uint)U2();}
    internal ulong U8(){return ((ulong)U4()<<32)|U4();}
    internal byte[] Bytes(int n){Need(n);var b=new byte[n];Buffer.BlockCopy(B,P,b,0,n);P+=n;return b;}
    internal void Skip(int n){Need(n);P+=n;}
    internal int Size(uint n,int max){Guard.Need(n<=max,"class_size");return (int)n;}
}
internal sealed class CP {
    internal int Tag,A,B;internal ulong Number;internal string S;
}
internal sealed class BootstrapDef {internal int Handle;internal int[] Args;}
internal sealed class MethodDef {
    internal string Name,Desc;internal int Flags,MaxStack,MaxLocals,Exceptions;internal byte[] Code;
}
internal sealed class ClassDef {
    internal string Alias,Super;internal string[] Interfaces;internal CP[] Pool;internal BootstrapDef[] Bootstraps;internal readonly List<MethodDef> Methods=new List<MethodDef>();internal readonly Dictionary<string,int> Fields=new Dictionary<string,int>(StringComparer.Ordinal);
    internal CP C(int i){Guard.Need(i>0&&i<Pool.Length&&Pool[i]!=null,"class_format");return Pool[i];}
    internal string U(int i){CP p=C(i);Guard.Need(p.Tag==1,"class_format");return p.S;}
    internal string Class(int i){CP p=C(i);Guard.Need(p.Tag==7,"class_format");return U(p.A);}
    internal CP Ref(int i,int tag){CP p=C(i);Guard.Need(tag==0?(p.Tag==9||p.Tag==10||p.Tag==11):p.Tag==tag,"class_format");return p;}
    internal Tuple<string,string,string> RawMember(int i){
        CP p=Ref(i,0),n=C(p.B);Guard.Need(n.Tag==12,"class_format");return Tuple.Create(Class(p.A),U(n.A),U(n.B));
    }
    internal static ClassDef Read(byte[] bytes,bool spider=false){
        var b=new Bin(bytes);Guard.Need(b.U4()==0xcafebabe,"class_format");b.U2();int major=b.U2();
        Guard.Need(major>=45&&major<=65,"class_version");int count=b.U2();Guard.Need(count>0,"class_format");
        var c=new ClassDef{Pool=new CP[count]};
        for(int i=1;i<count;i++){
            int tag=b.U1();var p=new CP{Tag=tag};c.Pool[i]=p;
            switch(tag){
                case 1: // Modified UTF8 data is accepted only for valid UTF8
                    // signatures and literals; invalid/unusual strings stay unknown.
                    int len=b.U2();byte[] raw=b.Bytes(len);
                    try{p.S=new UTF8Encoding(false,true).GetString(raw);}catch(DecoderFallbackException){p.S=null;}break;
                case 3:case 4:p.Number=b.U4();break;
                case 5:case 6:p.Number=b.U8();Guard.Need(i+1<count,"class_format");i++;break;
                case 7:case 8:case 16:case 19:case 20:p.A=b.U2();break;
                case 9:case 10:case 11:case 12:case 17:case 18:p.A=b.U2();p.B=b.U2();break;
                case 15:p.A=b.U1();p.B=b.U2();break;
                default:throw new Refusal("class_format");
            }
        }
        b.U2();c.Alias=c.Class(b.U2());int sup=b.U2();c.Super=sup==0?null:c.Class(sup);
        int iface=b.U2();c.Interfaces=new string[iface];for(int i=0;i<iface;i++)c.Interfaces[i]=c.Class(b.U2());
        int fields=b.U2();for(int i=0;i<fields;i++){int ff=b.U2();string fn=c.U(b.U2()),fd=c.U(b.U2());Guard.Need(fn!=null&&fd!=null&&!c.Fields.ContainsKey(fn+"|"+fd),"class_format");c.Fields.Add(fn+"|"+fd,ff);SkipAttrs(b,c);}
        int methods=b.U2();var seen=new HashSet<string>(StringComparer.Ordinal);
        for(int i=0;i<methods;i++){
            var m=new MethodDef{Flags=b.U2(),Name=c.U(b.U2()),Desc=c.U(b.U2())};
            Guard.Need(m.Name!=null&&m.Desc!=null&&seen.Add(m.Name+"|"+m.Desc),"class_format");
            int ac=b.U2();for(int j=0;j<ac;j++){
                string n=c.U(b.U2());int len=b.Size(b.U4(),4*1024*1024);int end=b.P+len;
                if(n=="Code"){
                    Guard.Need(m.Code==null,"class_format");m.MaxStack=b.U2();m.MaxLocals=b.U2();
                    m.Code=b.Bytes(b.Size(b.U4(),65535));m.Exceptions=b.U2();b.Skip(m.Exceptions*8);SkipAttrs(b,c);
                    Guard.Need(b.P==end,"class_format");
                }else b.Skip(len);
            }c.Methods.Add(m);
        }
        if(spider)SpiderAttrs(b,c);else SkipAttrs(b,c);
        Guard.Need(b.P==bytes.Length,"class_format");return c;
    }
    private static void SpiderAttrs(Bin b,ClassDef c){
        int n=b.U2();for(int i=0;i<n;i++){
            string name=c.U(b.U2());int len=b.Size(b.U4(),4*1024*1024);
            if(name!="BootstrapMethods"){b.Skip(len);continue;}
            Guard.Need(c.Bootstraps==null,"bootstrap_duplicate");
            var sub=new Bin(b.Bytes(len));int count=sub.U2();Guard.Need(count<=4096,"bootstrap_size");
            c.Bootstraps=new BootstrapDef[count];
            for(int j=0;j<count;j++){
                int h=sub.U2();Guard.Need(c.C(h).Tag==15,"bootstrap_format");
                int argc=sub.U2();Guard.Need(argc<=32,"bootstrap_size");var args=new int[argc];
                for(int k=0;k<argc;k++){args[k]=sub.U2();c.C(args[k]);}
                c.Bootstraps[j]=new BootstrapDef{Handle=h,Args=args};
            }
            Guard.Need(sub.P==sub.B.Length,"bootstrap_format");
        }
    }
    private static void SkipAttrs(Bin b,ClassDef c){int n=b.U2();for(int i=0;i<n;i++){c.U(b.U2());b.Skip(b.Size(b.U4(),4*1024*1024));}}
    internal MethodDef Exact(string alias,string desc){return Methods.SingleOrDefault(m=>m.Name==alias&&m.Desc==desc);}
}
internal sealed class Catalog {
    internal readonly Names Names;private readonly LocalZip zip;private readonly bool synthetic;internal readonly bool SpiderMode;private readonly Dictionary<string,ClassDef> cache=new Dictionary<string,ClassDef>(StringComparer.Ordinal);
    internal Catalog(Names n,LocalZip z,bool syntheticProbe=false,bool spiderMode=false){Names=n;zip=z;synthetic=syntheticProbe;SpiderMode=spiderMode;}
    private bool Allowed(string name){
        if(SpiderMode)return SpiderEvidence.Allowed(name);
        if(synthetic&&name=="tc/probe/Probe")return true;
        return new[]{Evidence.EntityType,Evidence.EntityType+"$EntityFactory",Evidence.Entity,Evidence.Living,Evidence.Mob,Evidence.Pathfinder,Evidence.Age,Evidence.Animal,Evidence.Cow,Evidence.Group,
            Evidence.Random,"net/minecraft/world/level/levelgen/LegacyRandomSource","net/minecraft/world/level/levelgen/RandomSupport",
            "net/minecraft/world/level/Level","net/minecraft/world/level/LevelAccessor","net/minecraft/world/level/ServerLevelAccessor","net/minecraft/server/level/ServerLevel",
            Evidence.Attr+"AttributeSupplier",Evidence.Builder,Evidence.Attributes,Evidence.Instance,Evidence.Modifier,Evidence.Modifier+"$Operation",Evidence.AttrMap,Evidence.DefaultAttrs,Evidence.Tag,"net/minecraft/nbt/ListTag"}.Contains(name);
    }
    internal ClassDef LoadOriginal(string name){string a=Names.Alias(name);Guard.Need(a!=null,"mapping_missing");return Load(a);}
    internal ClassDef Load(string alias){
        ClassDef c;if(cache.TryGetValue(alias,out c))return c;
        Guard.Need(cache.Count<40&&Regex.IsMatch(alias,@"^[A-Za-z0-9_$/]+$")&&Allowed(Names.Original(alias)),"class_scope");
        c=ClassDef.Read(zip.Read(alias+".class",4*1024*1024),SpiderMode);Guard.Need(c.Alias==alias,"class_namespace");cache.Add(alias,c);return c;
    }
    internal Member Resolve(string alias,string name,string desc){
        // Only mapped names or exact Java public names are output. Resolution
        // follows the actual superclass table; no guessing from string aliases.
        var seen=new HashSet<string>();var level=new List<string>{alias};
        while(level.Count>0&&seen.Count<48){
            var found=new List<Member>();var next=new List<string>();
            foreach(string a in level){if(a==null||!seen.Add(a))continue;
                Member m=Names.ByAlias(a,name,desc);if(m!=null){
                    if(!Allowed(m.Owner))continue;
                    ClassDef actual;try{actual=Load(a);}catch(Refusal){continue;}
                    if(desc.StartsWith("(",StringComparison.Ordinal)?actual.Exact(name,desc)!=null:actual.Fields.ContainsKey(name+"|"+desc))found.Add(m);
                    continue;
                }
                if(a==alias&&name=="<init>"&&Allowed(Names.Original(a))){ClassDef cc;try{cc=Load(a);}catch(Refusal){continue;}if(cc.Exact(name,desc)!=null){found.Add(new Member{Owner=Names.Original(a),Name=name,Desc=desc,Alias=name});continue;}}
                if(a.StartsWith("java/",StringComparison.Ordinal)||a=="com/google/common/collect/ImmutableMap$Builder"||a=="com/google/common/collect/ImmutableMap"){if(a==alias)found.Add(new Member{Owner=a,Name=name,Desc=desc,Alias=name});continue;}
                if(!Allowed(Names.Original(a)))continue;
                ClassDef c;try{c=Load(a);}catch(Refusal){continue;}
                if(c.Super!=null)next.Add(c.Super);next.AddRange(c.Interfaces);
            }if(found.Count>0){return found.Select(x=>x.Key).Distinct().Count()==1?found[0]:null;}level=next;
        }return null;
    }
    internal bool FinalField(string owner,string name){
        var candidates=Names.NamedAll(owner,name).Where(x=>!x.Desc.StartsWith("(",StringComparison.Ordinal)).ToList();
        if(candidates.Count!=1)return false;
        try{ClassDef c=LoadOriginal(owner);int flags;return c.Fields.TryGetValue(candidates[0].Alias+"|"+candidates[0].Desc,out flags)&&(flags&0x10)!=0;}
        catch(Refusal){return false;}
    }
    internal Tuple<ClassDef,MethodDef> Named(string owner,string name,string desc){
        var m=Names.Named(owner,name,desc);if(m==null)return null;
        try{ClassDef c=LoadOriginal(owner);MethodDef d=c.Exact(m.Alias,m.Desc);return d==null?null:Tuple.Create(c,d);}catch(Refusal){return null;}
    }
}

internal sealed class V {
    internal readonly int W;internal readonly string Origin;
    internal V(int w,string origin){W=w;Origin=origin!=null&&origin.Length<=512?origin:"?";}
    internal static V Unknown(int w){return new V(w,"?");}
    internal bool Same(V other){return other!=null&&W==other.W&&Origin==other.Origin;}
    internal static V Join(V a,V b){Guard.Need(a.W==b.W,"cfg_shape");return a.Same(b)?a:Unknown(a.W);}
}
internal sealed class Frame {
    internal V[] Locals;internal List<V> Stack=new List<V>();
    internal Frame(int n){Locals=new V[n];}
    internal Frame Copy(){return new Frame(Locals.Length){Locals=(V[])Locals.Clone(),Stack=new List<V>(Stack)};}
    internal bool Merge(Frame b){
        Guard.Need(Stack.Count==b.Stack.Count&&Locals.Length==b.Locals.Length,"cfg_shape");bool changed=false;
        for(int i=0;i<Stack.Count;i++){V v=V.Join(Stack[i],b.Stack[i]);if(!Stack[i].Same(v)){Stack[i]=v;changed=true;}}
        for(int i=0;i<Locals.Length;i++){
            V a=Locals[i],x=b.Locals[i];
            if(a==null)continue;
            if(x==null||a.W!=x.W){Locals[i]=null;changed=true;}
            else {V v=V.Join(a,x);if(!a.Same(v)){Locals[i]=v;changed=true;}}
        }return changed;
    }
    internal V Pop(int width=0){Guard.Need(Stack.Count>0,"cfg_shape");int i=Stack.Count-1;V v=Stack[i];Stack.RemoveAt(i);Guard.Need(width==0||v.W==width,"cfg_shape");return v;}
    internal void Push(V v){Stack.Add(v);}
    internal V Get(int i,int w){Guard.Need(i>=0&&i<Locals.Length,"cfg_shape");V v=Locals[i];return v!=null&&v.W==w?v:V.Unknown(w);}
    internal void Set(int i,V v){Guard.Need(i>=0&&i+v.W<=Locals.Length,"cfg_shape");if(i>0&&Locals[i-1]!=null&&Locals[i-1].W==2)Locals[i-1]=null;Locals[i]=v;if(v.W==2)Locals[i+1]=null;}
}
internal sealed class Sig {
    internal readonly List<string> Args=new List<string>();internal string Ret;
    private static string Type(string s,ref int p){
        int a=p;while(p<s.Length&&s[p]=='[')p++;Guard.Need(p<s.Length,"descriptor");
        char c=s[p++];if(c=='L'){int n=s.IndexOf(';',p);Guard.Need(n>p,"descriptor");p=n+1;}
        else Guard.Need("VZBCSIJFD".IndexOf(c)>=0,"descriptor");
        return s.Substring(a,p-a);
    }
    internal static Sig Parse(string d){
        Guard.Need(d!=null&&d.StartsWith("(",StringComparison.Ordinal),"descriptor");int p=1;var s=new Sig();
        while(p<d.Length&&d[p]!=')')s.Args.Add(Type(d,ref p));
        Guard.Need(p<d.Length&&d[p++]==')',"descriptor");s.Ret=Type(d,ref p);Guard.Need(p==d.Length&&!s.Args.Contains("V"),"descriptor");return s;
    }
    internal static int W(string t){return t=="V"?0:(t=="J"||t=="D"?2:1);}
}
internal sealed class Ins {
    internal int PC,Op,Arg,Arg2,Next;internal int[] Branch;
}
internal sealed class Call {
    internal int PC;internal Member M;internal V Receiver;internal V[] Args;internal string RawOwner,RawName,RawDesc;
    internal bool Is(string owner,string name){return M!=null&&M.Owner==owner&&M.Name==name;}
    internal string ResultOrigin(){
        if(M==null)return null;string result="call:"+M.Owner+"."+M.Name+"@"+(Receiver==null?"static":Receiver.Origin);
        if(Args.Length>0)result+="("+String.Join(",",Args.Select(v=>v.Origin).ToArray())+")";
        return result.Length<=512&&!result.Contains("?")?result:null;
    }
    internal void Merge(Call b){
        if(M==null||b.M==null||M.Key!=b.M.Key)M=null;
        if(Receiver!=null&&b.Receiver!=null)Receiver=V.Join(Receiver,b.Receiver);
        else if(Receiver!=null)Receiver=V.Unknown(Receiver.W);
        for(int i=0;i<Args.Length;i++)Args[i]=V.Join(Args[i],b.Args[i]);
    }
}
internal sealed class Flow {
    internal bool Complete,ResolvedAll;
    internal readonly Dictionary<int,Call> Calls=new Dictionary<int,Call>();
    internal readonly Dictionary<int,Ins> Instructions=new Dictionary<int,Ins>();
    internal readonly HashSet<int> Reach=new HashSet<int>();
    internal readonly List<Tuple<Member,V,V,int>> Writes=new List<Tuple<Member,V,V,int>>();
    internal readonly List<Tuple<int,V,V,int>> Compares=new List<Tuple<int,V,V,int>>();
    internal readonly List<V> Returns=new List<V>();
    internal readonly Dictionary<int,Member> DynamicTargets=new Dictionary<int,Member>();
    internal readonly Dictionary<int,V[]> SpiderBranches=new Dictionary<int,V[]>();
    internal readonly Dictionary<int,V> SpiderReturns=new Dictionary<int,V>();
    internal string UnknownReason="unsupported_cfg";
    private static int U1(byte[] b,int p){Guard.Need(p>=0&&p<b.Length,"class_format");return b[p];}
    private static int U2(byte[] b,int p){return (U1(b,p)<<8)|U1(b,p+1);}
    private static int I2(byte[] b,int p){return unchecked((short)U2(b,p));}
    private static int I4(byte[] b,int p){return (U2(b,p)<<16)|U2(b,p+2);}
    internal static Ins Decode(byte[] b,int pc){
        int op=U1(b,pc),p=pc+1;var x=new Ins{PC=pc,Op=op};
        if(op==16){x.Arg=unchecked((sbyte)U1(b,p));p++;}
        else if(op==17){x.Arg=I2(b,p);p+=2;}
        else if(op==18||(op>=21&&op<=25)||(op>=54&&op<=58)||op==169||op==188){x.Arg=U1(b,p);p++;}
        else if(op==19||op==20||(op>=178&&op<=184)||op==187||op==189||op==192||op==193){x.Arg=U2(b,p);p+=2;}
        else if(op==132){x.Arg=U1(b,p);x.Arg2=unchecked((sbyte)U1(b,p+1));p+=2;}
        else if((op>=153&&op<=168)||op==198||op==199){x.Branch=new[]{pc+I2(b,p)};p+=2;}
        else if(op==185||op==186){x.Arg=U2(b,p);x.Arg2=U2(b,p+2);p+=4;}
        else if(op==197){x.Arg=U2(b,p);x.Arg2=U1(b,p+2);p+=3;}
        else if(op==200||op==201){x.Branch=new[]{pc+I4(b,p)};p+=4;}
        else if(op==170||op==171){
            while((p&3)!=0){U1(b,p);p++;}
            var t=new List<int>{pc+I4(b,p)};p+=4;
            if(op==170){int lo=I4(b,p),hi=I4(b,p+4);p+=8;long n=(long)hi-lo+1;Guard.Need(n>=0&&n<=16384,"class_format");
                for(int i=0;i<n;i++){t.Add(pc+I4(b,p));p+=4;}}
            else {int n=I4(b,p);p+=4;Guard.Need(n>=0&&n<=16384,"class_format");int old=Int32.MinValue;
                for(int i=0;i<n;i++){int k=I4(b,p);Guard.Need(i==0||k>old,"class_format");old=k;t.Add(pc+I4(b,p+4));p+=8;}}
            x.Branch=t.Distinct().ToArray();
        }else if(op==196){int sub=U1(b,p++);x.Op=sub;x.Arg=U2(b,p);p+=2;
            Guard.Need((sub>=21&&sub<=25)||(sub>=54&&sub<=58)||sub==132||sub==169,"class_format");
            if(sub==132){x.Arg2=I2(b,p);p+=2;}
        }else Guard.Need(op<=201,"class_format");
        Guard.Need(p<=b.Length,"class_format");x.Next=p;return x;
    }
    private int[] Successors(Ins i,int len){
        int op=i.Op;if((op>=172&&op<=177)||op==191)return new int[0];
        if(op==167||op==200||op==170||op==171)return i.Branch;
        if(i.Branch!=null)return i.Branch.Concat(new[]{i.Next}).Distinct().ToArray();
        Guard.Need(i.Next<len,"cfg_shape");return new[]{i.Next};
    }
    internal bool Before(Call a,Call b){
        if(!Complete||a==null||b==null||a.PC==b.PC)return false;return Path(a.PC,b.PC)&&!Path(b.PC,a.PC);
    }
    internal bool AllNormalExitsAfter(int eventPc){
        if(!Complete||!Reach.Contains(eventPc))return false;
        var seen=new HashSet<int>();var q=new Queue<int>();q.Enqueue(0);bool normal=false;
        while(q.Count>0){int n=q.Dequeue();if(n==eventPc||!seen.Add(n))continue;Ins i=Instructions[n];
            if(i.Op>=172&&i.Op<=177){normal=true;break;}
            foreach(int x in Successors(i,CodeLength))if(Reach.Contains(x))q.Enqueue(x);}
        return !normal&&Reach.Any(n=>Instructions[n].Op>=172&&Instructions[n].Op<=177&&Path(eventPc,n));
    }
    internal bool Dominates(int from,int to){
        if(!Complete||!Reach.Contains(from)||!Reach.Contains(to))return false;
        var seen=new HashSet<int>();var q=new Queue<int>();q.Enqueue(0);
        while(q.Count>0){int n=q.Dequeue();if(n==from||!seen.Add(n))continue;if(n==to)return false;
            foreach(int x in Successors(Instructions[n],CodeLength))if(Reach.Contains(x))q.Enqueue(x);}
        return Path(from,to);
    }
    internal bool OnCycle(int pc){
        if(!Complete||!Reach.Contains(pc))return true;
        return Successors(Instructions[pc],CodeLength).Any(x=>Reach.Contains(x)&&Path(x,pc));
    }
    internal string SpiderOutcome(int pc,int action){
        if(!Complete||!Reach.Contains(pc)||!Reach.Contains(action)||!Dominates(pc,action)||OnCycle(pc))return null;
        Ins i=Instructions[pc];if(i.Branch==null||i.Branch.Length!=1||i.Branch[0]==i.Next)return null;
        bool take=Path(i.Branch[0],action),fall=Path(i.Next,action);
        return take==fall?null:(take?"taken":"fallthrough");
    }
    private bool Path(int from,int to){
        var seen=new HashSet<int>();var q=new Queue<int>();q.Enqueue(from);
        while(q.Count>0){int n=q.Dequeue();if(!seen.Add(n))continue;if(n==to)return true;
            Ins i=Instructions[n];foreach(int x in Successors(i,CodeLength))if(Reach.Contains(x))q.Enqueue(x);}
        return false;
    }
    private int CodeLength;
    internal List<Call> Find(string owner,string name){return Complete?Calls.Values.Where(x=>x.Is(owner,name)).OrderBy(x=>x.PC).ToList():new List<Call>();}
    internal Call One(string owner,string name){var x=Find(owner,name);return x.Count==1?x[0]:null;}
    internal static Flow Analyze(Catalog cat,ClassDef c,MethodDef m){
        var f=new Flow{ResolvedAll=true};
        try{f.Run(cat,c,m);f.Complete=true;f.UnknownReason="";}catch(Refusal e){f.Complete=false;f.ResolvedAll=false;f.UnknownReason=e.Reason;}
        return f;
    }
    private void Run(Catalog cat,ClassDef c,MethodDef m){
        Guard.Need(m.Code!=null&&m.Code.Length>0&&m.Exceptions==0&&m.MaxLocals<=4096&&m.MaxStack<=4096,"unsupported_cfg");
        CodeLength=m.Code.Length;
        for(int p=0;p<m.Code.Length;){Ins x=Decode(m.Code,p);Instructions.Add(p,x);p=x.Next;}
        foreach(var x in Instructions.Values)foreach(int t in Successors(x,CodeLength))Guard.Need(Instructions.ContainsKey(t),"cfg_shape");
        Frame start=new Frame(m.MaxLocals);int ix=0;var sig=Sig.Parse(m.Desc);
        if((m.Flags&8)==0)start.Set(ix++,new V(1,"this"));
        for(int i=0;i<sig.Args.Count;i++){int w=Sig.W(sig.Args[i]);start.Set(ix,new V(w,"arg"+i.ToString(CultureInfo.InvariantCulture)));ix+=w;}
        var states=new Dictionary<int,Frame>{{0,start}};var q=new Queue<int>();q.Enqueue(0);int steps=0;
        while(q.Count>0){
            Guard.Need(++steps<=220000,"cfg_budget");int pc=q.Dequeue();Reach.Add(pc);Ins x=Instructions[pc];Frame next=states[pc].Copy();
            Exec(cat,c,x,next);
            Guard.Need(next.Stack.Sum(v=>v.W)<=m.MaxStack,"cfg_shape");
            foreach(int t in Successors(x,CodeLength)){
                Frame prev;if(!states.TryGetValue(t,out prev)){states.Add(t,next.Copy());q.Enqueue(t);}
                else if(prev.Merge(next))q.Enqueue(t);
            }
        }
    }
    private static V Num(int w,string n){return new V(w,"num:"+n);}
    private static string Fmt(double v){return v.ToString("R",CultureInfo.InvariantCulture);}
    private V Const(ClassDef c,int i,bool spider){
        CP p=c.C(i);switch(p.Tag){
            case 3:return Num(1,unchecked((int)p.Number).ToString(CultureInfo.InvariantCulture));
            case 4:if(spider)return new V(1,"f32:"+unchecked((uint)p.Number).ToString("x8",CultureInfo.InvariantCulture));return Num(1,((double)BitConverter.ToSingle(BitConverter.GetBytes(unchecked((uint)p.Number)),0)).ToString("R",CultureInfo.InvariantCulture));
            case 5:return Num(2,unchecked((long)p.Number).ToString(CultureInfo.InvariantCulture));
            case 6:if(spider)return new V(2,"f64:"+p.Number.ToString("x16",CultureInfo.InvariantCulture));return Num(2,Fmt(BitConverter.Int64BitsToDouble(unchecked((long)p.Number))));
            case 8:string s=c.U(p.A);return s!=null&&s.Length<=128?new V(1,"str:"+s):V.Unknown(1);
            default:ResolvedAll=false;return V.Unknown(1);
        }
    }
    private static int LoadW(int op,int baseOp){int k=op-baseOp;return k==1||k==3?2:1;}
    private void Exec(Catalog cat,ClassDef c,Ins x,Frame s){
        int op=x.Op;
        if(op==0)return;
        if(op==1){s.Push(new V(1,"null"));return;}
        if(op>=2&&op<=8){s.Push(Num(1,(op-3).ToString(CultureInfo.InvariantCulture)));return;}
        if(op==9||op==10){s.Push(Num(2,(op-9).ToString(CultureInfo.InvariantCulture)));return;}
        if(op>=11&&op<=13){s.Push(cat.SpiderMode?new V(1,"f32:"+BitConverter.ToUInt32(BitConverter.GetBytes((float)(op-11)),0).ToString("x8",CultureInfo.InvariantCulture)):Num(1,(op-11).ToString(CultureInfo.InvariantCulture)));return;}
        if(op==14||op==15){s.Push(cat.SpiderMode?new V(2,"f64:"+unchecked((ulong)BitConverter.DoubleToInt64Bits((double)(op-14))).ToString("x16",CultureInfo.InvariantCulture)):Num(2,(op-14).ToString(CultureInfo.InvariantCulture)));return;}
        if(op==16||op==17){s.Push(Num(1,x.Arg.ToString(CultureInfo.InvariantCulture)));return;}
        if(op>=18&&op<=20){s.Push(Const(c,x.Arg,cat.SpiderMode));return;}
        if(op>=21&&op<=25){s.Push(s.Get(x.Arg,LoadW(op,21)));return;}
        if(op>=26&&op<=45){int g=(op-26)/4;s.Push(s.Get((op-26)%4,g==1||g==3?2:1));return;}
        if(op>=46&&op<=53){s.Pop(1);s.Pop(1);s.Push(V.Unknown(op==47||op==49?2:1));return;}
        if(op>=54&&op<=58){s.Set(x.Arg,s.Pop(LoadW(op,54)));return;}
        if(op>=59&&op<=78){int g=(op-59)/4;s.Set((op-59)%4,s.Pop(g==1||g==3?2:1));return;}
        if(op>=79&&op<=86){s.Pop(op==80||op==82?2:1);s.Pop(1);s.Pop(1);return;}
        if(op==87){s.Pop(1);return;}
        if(op==88){V a=s.Pop();if(a.W==1)s.Pop(1);return;}
        if(op==89){V a=s.Pop(1);s.Push(a);s.Push(a);return;}
        if(op==90){V a=s.Pop(1),b=s.Pop(1);s.Push(a);s.Push(b);s.Push(a);return;}
        if(op==91){V a=s.Pop(1),b=s.Pop();if(b.W==2){s.Push(a);s.Push(b);s.Push(a);}else{V d=s.Pop(1);s.Push(a);s.Push(d);s.Push(b);s.Push(a);}return;}
        if(op==92){V a=s.Pop();if(a.W==2){s.Push(a);s.Push(a);}else{V b=s.Pop(1);s.Push(b);s.Push(a);s.Push(b);s.Push(a);}return;}
        if(op==93||op==94)throw new Refusal("unsupported_cfg");
        if(op==95){V a=s.Pop(1),b=s.Pop(1);s.Push(a);s.Push(b);return;}
        if(op>=96&&op<=115){int k=(op-96)%4,w=k==1||k==3?2:1;s.Pop(w);s.Pop(w);s.Push(V.Unknown(w));return;}
        if(op>=116&&op<=119){int k=op-116,w=k==1||k==3?2:1;s.Pop(w);s.Push(V.Unknown(w));return;}
        if(op>=120&&op<=125){int w=(op&1)==1?2:1;s.Pop(1);s.Pop(w);s.Push(V.Unknown(w));return;}
        if(op>=126&&op<=131){int w=(op&1)==1?2:1;s.Pop(w);s.Pop(w);s.Push(V.Unknown(w));return;}
        if(op==132){s.Set(x.Arg,V.Unknown(1));return;}
        if(op>=133&&op<=147){int[] from={1,1,1,2,2,2,1,1,1,2,2,2,1,1,1};int[] to={2,1,2,1,1,2,1,2,2,1,2,1,1,1,1};s.Pop(from[op-133]);s.Push(V.Unknown(to[op-133]));return;}
        if(op==148||op==151||op==152){V b=s.Pop(2),a=s.Pop(2);Compares.Add(Tuple.Create(op,a,b,x.PC));s.Push(cat.SpiderMode?new V(1,"cmp:"+x.PC.ToString(CultureInfo.InvariantCulture)):V.Unknown(1));return;}
        if(op==149||op==150){V b=s.Pop(1),a=s.Pop(1);Compares.Add(Tuple.Create(op,a,b,x.PC));s.Push(cat.SpiderMode?new V(1,"cmp:"+x.PC.ToString(CultureInfo.InvariantCulture)):V.Unknown(1));return;}
        if((op>=153&&op<=158)||op==198||op==199){V a=s.Pop(1);if(cat.SpiderMode)SpiderBranch(x.PC,new[]{a});return;}
        if(op>=159&&op<=166){V b=s.Pop(1),a=s.Pop(1);if(cat.SpiderMode)SpiderBranch(x.PC,new[]{a,b});return;}
        if(op==167||op==200)return;
        if(op==170||op==171){s.Pop(1);return;}
        if(op>=172&&op<=176){V a=s.Pop(op==173||op==175?2:1);Returns.Add(a);if(cat.SpiderMode){V old;SpiderReturns[x.PC]=SpiderReturns.TryGetValue(x.PC,out old)?V.Join(old,a):a;}return;}
        if(op==177)return;
        if(op>=178&&op<=181){
            var r=c.RawMember(x.Arg);Member m=cat.Resolve(r.Item1,r.Item2,r.Item3);int w=Sig.W(r.Item3);
            Guard.Need(w>0,"descriptor");if(m==null)ResolvedAll=false;
            if(op==178)s.Push(m==null?V.Unknown(w):new V(w,"field:"+m.Owner+"."+m.Name+"@static"));
            else if(op==180){V recv=s.Pop(1);s.Push(m==null||recv.Origin=="?"?V.Unknown(w):new V(w,"field:"+m.Owner+"."+m.Name+"@"+recv.Origin));}
            else{V val=s.Pop(w);V recv=op==181?s.Pop(1):new V(1,"static");Writes.Add(Tuple.Create(m,recv,val,x.PC));}
            return;
        }
        if(op>=182&&op<=185){
            var r=c.RawMember(x.Arg);var sig=Sig.Parse(r.Item3);var args=new V[sig.Args.Count];
            for(int i=args.Length-1;i>=0;i--)args[i]=s.Pop(Sig.W(sig.Args[i]));
            V recv=op==184?null:s.Pop(1);Member m=cat.Resolve(r.Item1,r.Item2,r.Item3);
            if(m==null)ResolvedAll=false;
            var call=new Call{PC=x.PC,M=m,Receiver=recv,Args=args,RawOwner=r.Item1,RawName=r.Item2,RawDesc=r.Item3};Call prev;
            if(Calls.TryGetValue(x.PC,out prev))prev.Merge(call);else Calls.Add(x.PC,call);
            int w=Sig.W(sig.Ret);if(w==0)return;
            if(m==null){s.Push(V.Unknown(w));return;}
            string result="call:"+m.Owner+"."+m.Name+"@"+(recv==null?"static":recv.Origin);
            if(args.Length>0)result+="("+String.Join(",",args.Select(v=>v.Origin).ToArray())+")";
            if(m.Name=="add"&&m.Owner=="net/minecraft/world/entity/ai/attributes/AttributeSupplier$Builder"&&recv!=null)result=recv.Origin;
            s.Push(new V(w,result));return;
        }
        if(op==186&&cat.SpiderMode){
            CP p=c.C(x.Arg);Guard.Need(p.Tag==18&&x.Arg2==0,"bootstrap_format");
            CP nt=c.C(p.B);Guard.Need(nt.Tag==12,"bootstrap_format");
            var sig=Sig.Parse(c.U(nt.B));for(int i=sig.Args.Count-1;i>=0;i--)s.Pop(Sig.W(sig.Args[i]));
            Member target=SpiderEvidence.DirectStaticReference(cat,c,p);
            if(target!=null)DynamicTargets[x.PC]=target;else ResolvedAll=false;
            int w=Sig.W(sig.Ret);if(w>0)s.Push(new V(w,"indy:"+x.PC.ToString(CultureInfo.InvariantCulture)));
            return;
        }
        if(op==187){string a=cat.Names.Original(c.Class(x.Arg));s.Push(a==null?V.Unknown(1):new V(1,"new:"+a+"#"+x.PC.ToString(CultureInfo.InvariantCulture)));return;}
        if(op==188||op==189){s.Pop(1);s.Push(V.Unknown(1));return;}
        if(op==190){s.Pop(1);s.Push(V.Unknown(1));return;}
        if(op==191){s.Pop(1);return;}
        if(op==192){V a=s.Pop(1);s.Push(a);return;}
        if(op==193){s.Pop(1);s.Push(V.Unknown(1));return;}
        if(op==197){Guard.Need(x.Arg2>0,"cfg_shape");for(int i=0;i<x.Arg2;i++)s.Pop(1);s.Push(V.Unknown(1));return;}
        throw new Refusal("unsupported_cfg");
    }
    private void SpiderBranch(int pc,V[] args){
        V[] old;if(!SpiderBranches.TryGetValue(pc,out old)){SpiderBranches[pc]=args;return;}
        Guard.Need(old.Length==args.Length,"cfg_shape");
        for(int i=0;i<args.Length;i++)old[i]=V.Join(old[i],args[i]);
    }
}

internal sealed class Report {
    internal static readonly string[] Keys={
        "cow_finalize_declarations","yaw_rng_receiver","yaw_finalize_ambient_order","age_rng_receiver","age_group_order","age_group_initializer",
        "mob_triangle_rng_receiver","mob_handed_rng_receiver","mob_same_rng_order","triangle_same_receiver_two_doubles","triangle_spread",
        "handed_threshold_compare","handed_less_than","entity_rng_constructor","random_source_provider","cow_follow_range_base","cow_attribute_registry",
        "follow_range_modifier","handed_save_read","attribute_save_read","permanent_modifier_persistence","random_state_persistence"
    };
    internal readonly SortedDictionary<string,string> Facts=new SortedDictionary<string,string>(StringComparer.Ordinal);
    internal readonly SortedSet<string> Reasons=new SortedSet<string>(StringComparer.Ordinal);
    internal readonly Provenance Source=new Provenance();internal string Version="";
    internal Report(){foreach(string k in Keys)Facts.Add(k,null);}
    internal void Known(string key,string v){
        Guard.Need(Facts.ContainsKey(key)&&v!=null&&v.Length<=160&&Regex.IsMatch(v,@"^[A-Za-z0-9_.,:;+\->=]+$"),"report_schema");
        string old=Facts[key];Guard.Need(old==null||old==v,"fact_ambiguous");Facts[key]=v;
    }
    internal string Status{get {return Reasons.Count==0&&Facts.Values.All(x=>x!=null)&&Source.Side=="client_manifest_self_match"?"OBSERVED_LOCAL":"INSUFFICIENT";}}
    internal byte[] Encode(){
        var b=new StringBuilder();
        b.Append("{\"schema\":\"tc-egg-local-evidence-v1\",\"status\":").Append(Json.Quote(Status)).Append(",\"version\":").Append(Json.Quote(Version));
        b.Append(",\"source\":{\"side\":").Append(Json.Quote(Source.Side)).Append(",\"jar_sha1\":").Append(Json.Quote(Source.JarSha1)).Append(",\"jar_sha256\":").Append(Json.Quote(Source.JarSha256))
            .Append(",\"mapping_sha1\":").Append(Json.Quote(Source.MapSha1)).Append(",\"mapping_sha256\":").Append(Json.Quote(Source.MapSha256)).Append("}");
        b.Append(",\"reasons\":[");bool first=true;foreach(string r in Reasons){if(!first)b.Append(',');first=false;Guard.Need(Regex.IsMatch(r,@"^[a-z_]+$")&&r.Length<=64,"report_schema");b.Append(Json.Quote(r));}b.Append("],\"facts\":{");
        first=true;foreach(var f in Facts){if(!first)b.Append(',');first=false;b.Append(Json.Quote(f.Key)).Append(":{\"state\":").Append(Json.Quote(f.Value==null?"unknown":"known"));
            if(f.Value!=null)b.Append(",\"value\":").Append(Json.Quote(f.Value));b.Append('}');}
        b.Append("}}\n");byte[] bytes=new UTF8Encoding(false).GetBytes(b.ToString());Guard.Need(bytes.Length<=16384,"report_size");return bytes;
    }
}
internal sealed class Evidence {
    internal const string EntityType="net/minecraft/world/entity/EntityType",Entity="net/minecraft/world/entity/Entity",
        Mob="net/minecraft/world/entity/Mob",Age="net/minecraft/world/entity/AgeableMob",
        Animal="net/minecraft/world/entity/animal/Animal",Cow="net/minecraft/world/entity/animal/Cow",
        Living="net/minecraft/world/entity/LivingEntity",Pathfinder="net/minecraft/world/entity/PathfinderMob",
        Random="net/minecraft/util/RandomSource",Group="net/minecraft/world/entity/AgeableMob$AgeableMobGroupData",
        Attr="net/minecraft/world/entity/ai/attributes/",Builder=Attr+"AttributeSupplier$Builder",
        Attributes=Attr+"Attributes",Instance=Attr+"AttributeInstance",Modifier=Attr+"AttributeModifier",
        AttrMap=Attr+"AttributeMap",DefaultAttrs=Attr+"DefaultAttributes",Tag="net/minecraft/nbt/CompoundTag";
    private readonly Catalog cat;internal Evidence(Catalog c){cat=c;}
    private string D(string ret,params string[] args){return "("+String.Concat(args.Select(cat.Names.Type).ToArray())+")"+cat.Names.Type(ret);}
    internal string FinalizeDesc(){return D("net.minecraft.world.entity.SpawnGroupData","net.minecraft.world.level.ServerLevelAccessor","net.minecraft.world.DifficultyInstance","net.minecraft.world.entity.MobSpawnType","net.minecraft.world.entity.SpawnGroupData");}
    private Flow Get(string owner,string name,string desc){
        var m=cat.Named(owner,name,desc);return m==null?null:Flow.Analyze(cat,m.Item1,m.Item2);
    }
    private Flow Literal(string owner,string name,string desc){
        try{var c=cat.LoadOriginal(owner);var m=c.Exact(name,desc);return m==null?null:Flow.Analyze(cat,c,m);}catch(Refusal){return null;}
    }
    internal string Declarations(){
        string d=FinalizeDesc();Member target=cat.Names.Named(Mob,"finalizeSpawn",d);if(target==null)return null;
        var allowed=new Dictionary<string,string>{{Cow,"Cow"},{Animal,"Animal"},{Age,"AgeableMob"},{Pathfinder,"PathfinderMob"},{Mob,"Mob"}};
        string alias=cat.Names.Alias(Cow);var seen=new HashSet<string>();var list=new List<string>();
        try{
            while(alias!=null&&seen.Add(alias)&&seen.Count<=8){
                string owner=cat.Names.Original(alias),label;
                if(owner==null||!allowed.TryGetValue(owner,out label))return null;
                ClassDef c=cat.Load(alias);MethodDef m=c.Exact(target.Alias,d);
                // A method with same JVM name+descriptor on the actual
                // superclass chain is an override, not a map-row guess.
                if(m!=null&&(m.Flags&(2|8))!=0)return null;
                list.Add(label+":"+(m!=null?"declared":"inherited"));
                if(owner==Mob)return m!=null?String.Join(">",list.ToArray()):null;
                alias=c.Super;
            }
        }catch(Refusal){return null;}return null;
    }
    internal static string Receiver(Call c){
        if(c==null||c.Receiver==null)return null;string o=c.Receiver.Origin;
        if(o=="?"||o.Contains("?"))return null;
        if(o=="this")return "this_rng";
        if(o=="field:"+Entity+".random@this"||o=="field:"+Mob+".random@this"||o=="field:"+Age+".random@this")return "entity_field_rng";
        if(o.StartsWith("field:"+Entity+".random@call:"+EntityType+".create@",StringComparison.Ordinal))return "spawned_entity_field_rng";
        if(o.StartsWith("field:"+Mob+".random@call:"+EntityType+".create@",StringComparison.Ordinal))return "spawned_entity_field_rng";
        if(new[]{"net/minecraft/world/level/Level","net/minecraft/world/level/LevelAccessor","net/minecraft/world/level/ServerLevelAccessor","net/minecraft/server/level/ServerLevel"}.Any(a=>o=="call:"+a+".getRandom@arg0"))return "level_argument_rng";
        if(o.StartsWith("call:"+Random+".create@static",StringComparison.Ordinal))return "fresh_random_source";
        if(Regex.IsMatch(o,@"^arg[0-9]+$"))return "argument_rng:"+o.Substring(3);
        return null;
    }
    private static bool Numeric(V v,double expected){double n;return v!=null&&v.Origin.StartsWith("num:",StringComparison.Ordinal)&&Double.TryParse(v.Origin.Substring(4),NumberStyles.Float,CultureInfo.InvariantCulture,out n)&&n==expected;}
    private static string Number(V v){
        double n;if(v==null||!v.Origin.StartsWith("num:",StringComparison.Ordinal)||!Double.TryParse(v.Origin.Substring(4),NumberStyles.Float,CultureInfo.InvariantCulture,out n)
            ||Double.IsNaN(n)||Double.IsInfinity(n)||Math.Abs(n)>1000000)return null;
        return n.ToString("R",CultureInfo.InvariantCulture);
    }
    private static void Add(Report r,string k,string v){if(v!=null)r.Known(k,v);}
    private static bool SameReceiver(Call a,Call b){return a!=null&&b!=null&&a.Receiver!=null&&b.Receiver!=null&&a.Receiver.Origin!="?"&&!a.Receiver.Origin.Contains("?")&&a.Receiver.Same(b.Receiver);}
    private bool SameInstance(Call a,Call b){
        if(!SameReceiver(a,b))return false;string o=a.Receiver.Origin;
        if(o=="this"||Regex.IsMatch(o,@"^arg[0-9]+$"))return true;
        foreach(string owner in new[]{Entity,Mob,Age})
            if(o=="field:"+owner+".random@this")return cat.FinalField(owner,"random");
        return false;
    }
    private Flow Creation(){
        return Get(EntityType,"create",D("net.minecraft.world.entity.Entity","net.minecraft.server.level.ServerLevel","java.util.function.Consumer","net.minecraft.core.BlockPos","net.minecraft.world.entity.MobSpawnType","boolean","boolean"));
    }
    private static bool IsStaticField(V v,string owner,string field){return v!=null&&v.Origin=="field:"+owner+"."+field+"@static";}
    internal void Inspect(Report r){
        Add(r,"cow_finalize_declarations",Declarations());
        Flow yaw=Creation();
        if(yaw!=null&&yaw.Complete){
            Call draw=yaw.One(Random,"nextFloat"),fin=yaw.One(Mob,"finalizeSpawn"),voice=yaw.One(Mob,"playAmbientSound");
            if(draw!=null&&draw.M.Desc=="()F"){
                string receiver=Receiver(draw);var factory=yaw.Find(EntityType,"create");
                if(receiver!="spawned_entity_field_rng"||(factory.Count==1&&factory[0].M.Desc==D("net.minecraft.world.entity.Entity","net.minecraft.world.level.Level")))Add(r,"yaw_rng_receiver",receiver);
            }if(draw!=null&&draw.M.Desc=="()F"&&fin!=null&&fin.M.Desc==FinalizeDesc()&&voice!=null&&voice.M.Desc=="()V"&&yaw.Before(draw,fin)&&yaw.Before(fin,voice))r.Known("yaw_finalize_ambient_order","yaw>finalize>ambient_if_all_reached");
        }
        Flow age=Get(Age,"finalizeSpawn",FinalizeDesc());
        if(age!=null&&age.Complete){
            Call draw=age.One(Random,"nextFloat"),group=age.One(Group,"getGroupSize"),chance=age.One(Group,"getBabySpawnChance"),set=age.One(Age,"setAge"),inc=age.One(Group,"increaseGroupSizeByOne");
            if(draw!=null&&draw.M.Desc=="()F")Add(r,"age_rng_receiver",Receiver(draw));
            if(age.Before(group,draw)&&age.Before(draw,chance)&&age.Before(chance,set)&&age.Before(set,inc)&&set.Args.Length==1&&Numeric(set.Args[0],-24000))
                r.Known("age_group_order","group_size>float>chance>age_neg24000>increment_if_reached");
            var ctor=age.Find(Group,"<init>");
            if(ctor.Count==1&&ctor[0].Args.Length==1&&(Numeric(ctor[0].Args[0],1)||Numeric(ctor[0].Args[0],0))){
                Flow cf=Literal(Group,"<init>",D("void","boolean"));
                if(cf!=null&&cf.Complete&&cf.ResolvedAll){
                    // Constructor parameter recorded as actual receiver/field write,
                    // not inferred from the presence of a constructor signature.
                    var writes=cf.Writes.Where(x=>x.Item1!=null&&x.Item1.Owner==Group&&x.Item1.Name=="shouldSpawnBaby").ToList();
                    bool written=writes.Count>0&&writes.All(x=>x.Item2.Origin=="this"&&x.Item3.Origin=="arg0")&&writes.Any(x=>cf.AllNormalExitsAfter(x.Item4));
                    if(written)r.Known("age_group_initializer",Numeric(ctor[0].Args[0],1)?"constructor_boolean_true":"constructor_boolean_false");
                }
            }
        }
        Flow mob=Get(Mob,"finalizeSpawn",FinalizeDesc());
        if(mob!=null&&mob.Complete){
            Call triangle=mob.One(Random,"triangle"),hand=mob.One(Random,"nextFloat"),set=mob.One(Mob,"setLeftHanded");
            if(triangle!=null&&triangle.M.Desc=="(DD)D")Add(r,"mob_triangle_rng_receiver",Receiver(triangle));if(hand!=null&&hand.M.Desc=="()F")Add(r,"mob_handed_rng_receiver",Receiver(hand));
            if(SameInstance(triangle,hand)&&mob.Before(triangle,hand)&&mob.Before(hand,set))r.Known("mob_same_rng_order","triangle>hand>setter_if_reached_same_receiver");
            if(triangle!=null&&triangle.M.Desc=="(DD)D"&&triangle.Args.Length==2&&Numeric(triangle.Args[0],0)&&Numeric(triangle.Args[1],0.11485000000000001))
                r.Known("triangle_spread","0.11485");
            if(hand!=null&&hand.M.Desc=="()F"&&hand.ResultOrigin()!=null&&mob.Compares.GroupBy(c=>c.Item4).Any(g=>g.All(c=>(c.Item1==149||c.Item1==150)&&
                ((c.Item2.Origin==hand.ResultOrigin()&&Numeric(c.Item3,(double)0.05f))||(c.Item3.Origin==hand.ResultOrigin()&&Numeric(c.Item2,(double)0.05f))))))
                r.Known("handed_threshold_compare","0.05f");
            if(HandedBranch(mob,hand,set))r.Known("handed_less_than","draw_lt_0.05_sets_true");
            Call mod=mob.One(Instance,"addPermanentModifier");var ctors=mob.Find(Modifier,"<init>");
            var attributes=mob.Calls.Values.Where(x=>x.M!=null&&(x.M.Owner==Mob||x.M.Owner==Living)&&x.M.Name=="getAttribute"&&x.Receiver!=null&&x.Receiver.Origin=="this"&&x.Args.Length==1&&IsStaticField(x.Args[0],Attributes,"FOLLOW_RANGE")).ToList();
            if(mod!=null&&mod.Args.Length==1&&mod.Receiver!=null&&ctors.Count==1&&ctors[0].Receiver!=null&&mod.Args[0].Same(ctors[0].Receiver)
                &&triangle!=null&&triangle.M.Desc=="(DD)D"&&triangle.ResultOrigin()!=null&&ctors[0].Args.Length==3&&IsStaticField(ctors[0].Args[0],Mob,"RANDOM_SPAWN_BONUS_ID")
                &&ctors[0].Args[1].Origin==triangle.ResultOrigin()&&IsStaticField(ctors[0].Args[2],Modifier+"$Operation","ADD_MULTIPLIED_BASE")
                &&attributes.Count==1&&attributes[0].ResultOrigin()!=null&&mod.Receiver.Origin==attributes[0].ResultOrigin()&&mob.Before(triangle,ctors[0])&&mob.Before(ctors[0],mod))
                r.Known("follow_range_modifier","permanent_random_spawn_bonus_add_multiplied_base");
        }
        Flow tri=Get(Random,"triangle",D("double","double","double"));
        if(tri!=null&&tri.Complete){var ds=tri.Find(Random,"nextDouble");if(ds.Count==2&&SameReceiver(ds[0],ds[1])&&ds[0].M.Desc=="()D"&&ds[1].M.Desc=="()D"&&ds[0].Receiver.Origin=="this"&&tri.Before(ds[0],ds[1]))r.Known("triangle_same_receiver_two_doubles","this_next_double_twice");}
        Add(r,"entity_rng_constructor",EntityRandom());
        Add(r,"random_source_provider",RandomProvider());
        Add(r,"cow_follow_range_base",FollowRange(Cow,"createAttributes",new HashSet<string>()));
        Add(r,"cow_attribute_registry",Registry());
        Add(r,"handed_save_read",Handed());
        Add(r,"attribute_save_read",AttributeIo());
        Add(r,"permanent_modifier_persistence",PermanentIo());
        // The source random state absence is not inferred from selected
        // hooks. A complete recursive save/read proof is still required.
        // A comparison constant alone never proves the boolean branch;
        // HandedBranch recognizes only the exact validated JVM form.
    }
    internal static bool HandedBranch(Flow f,Call draw,Call set){
        if(f==null||!f.Complete||draw==null||draw.M.Desc!="()F"||set==null||set.M.Desc!="(Z)V"||set.Args.Length!=1)return false;
        foreach(var group in f.Compares.GroupBy(c=>c.Item4)){
            if(draw.ResultOrigin()==null||!group.All(item=>item.Item1==150&&item.Item2.Origin==draw.ResultOrigin()&&Numeric(item.Item3,(double)0.05f)))continue;
            var comparison=group.First();
            Ins cmp=f.Instructions[comparison.Item4],branch=f.Instructions[cmp.Next];
            if(branch.Op!=156||branch.Branch==null||branch.Branch.Length!=1)continue;
            Ins yes=f.Instructions[branch.Next],no=f.Instructions[branch.Branch[0]];
            if(yes.Op!=4||no.Op!=3)continue;Ins go=f.Instructions[yes.Next];
            if(go.Op==167&&go.Branch.Length==1&&go.Branch[0]==set.PC&&no.Next==set.PC&&f.Dominates(draw.PC,cmp.PC)&&f.Dominates(cmp.PC,set.PC))return true;
        }return false;
    }
    private string EntityRandom(){
        try{
            ClassDef c=cat.LoadOriginal(Entity);var ct=c.Methods.Where(m=>m.Name=="<init>").ToList();if(ct.Count==0)return null;
            var observed=new List<string>();
            foreach(MethodDef m in ct){
                Flow f=Flow.Analyze(cat,c,m);if(!f.Complete)return null;
                var wr=f.Writes.Where(x=>x.Item1!=null&&x.Item1.Owner==Entity&&x.Item1.Name=="random").ToList();
                if(wr.Count==0||!wr.Any(w=>f.AllNormalExitsAfter(w.Item4)))return null;
                foreach(var w in wr)if(w.Item2.Origin!="this"||w.Item3.Origin!="call:"+Random+".create@static")return null;
                observed.Add("each_ctor_assigns_randomsource_create");
            }
            return observed.Count==ct.Count?observed[0]:null;
        }catch(Refusal){return null;}
    }
    private string RandomProvider(){
        Flow f=Get(Random,"create",D("net.minecraft.util.RandomSource"));if(f==null||!f.Complete||f.Returns.Count==0)return null;
        if(f.Returns.All(x=>x.Origin.StartsWith("new:net/minecraft/world/level/levelgen/LegacyRandomSource#",StringComparison.Ordinal))){
            var c=f.Find("net/minecraft/world/level/levelgen/LegacyRandomSource","<init>");
            if(c.Count==1&&c[0].Args.Length==1&&c[0].Args[0].Origin=="call:net/minecraft/world/level/levelgen/RandomSupport.generateUniqueSeed@static")return "legacy_random_unique_seed_provider";
        }return null;
    }
    private string FollowRange(string owner,string method,HashSet<string> seen){
        if(!seen.Add(owner+"."+method)||seen.Count>7)return null;
        Flow f=Get(owner,method,D("net.minecraft.world.entity.ai.attributes.AttributeSupplier$Builder"));
        if(f==null||!f.Complete||!f.ResolvedAll||f.Returns.Count==0)return null;
        var adds=f.Find(Builder,"add");
        if(f.Calls.Values.Any(x=>x.M==null||!((x.M.Owner==Builder&&(x.M.Name=="add"||x.M.Name=="<init>"))||(x.M.Owner==Attr+"AttributeSupplier"&&x.M.Name=="builder")||
            ((x.M.Owner==Animal||x.M.Owner==Age||x.M.Owner==Pathfinder||x.M.Owner==Mob||x.M.Owner==Living)&&new[]{"createAttributes","createMobAttributes","createLivingAttributes"}.Contains(x.M.Name)))))return null;
        if(adds.Any(x=>x.Args.Length<1||x.Args[0].Origin=="?"||!x.Args[0].Origin.StartsWith("field:"+Attributes+".",StringComparison.Ordinal)))return null;
        var hit=adds.Where(x=>IsStaticField(x.Args[0],Attributes,"FOLLOW_RANGE")).ToList();
        if(hit.Count==1&&hit[0].Args.Length==2&&hit[0].Receiver!=null&&f.AllNormalExitsAfter(hit[0].PC)&&f.Returns.All(x=>x.Same(hit[0].Receiver)))return Number(hit[0].Args[1]);
        if(hit.Count!=0)return null;
        var parents=f.Calls.Values.Where(x=>x.M!=null&&(x.M.Owner==Animal||x.M.Owner==Age||x.M.Owner==Pathfinder||x.M.Owner==Mob||x.M.Owner==Living)
            &&new[]{"createAttributes","createMobAttributes","createLivingAttributes"}.Contains(x.M.Name)).ToList();
        if(parents.Count!=1)return null;
        string token="call:"+parents[0].M.Owner+"."+parents[0].M.Name+"@static";
        if(!f.AllNormalExitsAfter(parents[0].PC)||!f.Returns.All(x=>x.Origin==token)||adds.Any(x=>x.Receiver==null||x.Receiver.Origin!=token))return null;
        return FollowRange(parents[0].M.Owner,parents[0].M.Name,seen);
    }
    private string Registry(){
        Flow f=Literal(DefaultAttrs,"<clinit>","()V");if(f==null||!f.Complete||!f.ResolvedAll)return null;
        var puts=f.Calls.Values.Where(x=>x.M!=null&&x.M.Name=="put"&&
            (x.M.Owner=="java/util/Map"||x.M.Owner=="com/google/common/collect/ImmutableMap$Builder")&&x.Args.Length==2).ToList();
        if(puts.Any(x=>x.Args[0].Origin=="?"||x.Args[0].Origin.Contains("?")||!x.Args[0].Origin.StartsWith("field:"+EntityType+".",StringComparison.Ordinal)))return null;
        var rows=puts.Where(x=>IsStaticField(x.Args[0],EntityType,"COW")).ToList();
        var cow=f.Find(Cow,"createAttributes");
        if(rows.Count!=1||cow.Count!=1||rows[0].Receiver==null||cow[0].ResultOrigin()==null||!f.AllNormalExitsAfter(rows[0].PC))return null;
        var built=f.Find(Builder,"build").Where(x=>x.Receiver!=null&&x.Receiver.Origin==cow[0].ResultOrigin()).ToList();
        if(built.Count!=1||built[0].ResultOrigin()==null||rows[0].Args[1].Origin!=built[0].ResultOrigin()||!f.Before(cow[0],built[0])||!f.Before(built[0],rows[0]))return null;
        string fieldPrefix="field:"+DefaultAttrs+".",field=null,recv=rows[0].Receiver.Origin;
        if(recv.StartsWith(fieldPrefix,StringComparison.Ordinal)&&recv.EndsWith("@static",StringComparison.Ordinal))
            field=recv.Substring(fieldPrefix.Length,recv.Length-fieldPrefix.Length-7);
        else{
            var tableBuild=f.Find("com/google/common/collect/ImmutableMap$Builder","build").Where(x=>x.Receiver!=null&&x.Receiver.Origin==recv).ToList();
            if(tableBuild.Count!=1||tableBuild[0].ResultOrigin()==null||!f.Before(rows[0],tableBuild[0]))return null;
            var stores=f.Writes.Where(x=>x.Item1!=null&&x.Item1.Owner==DefaultAttrs&&x.Item2.Origin=="static"&&x.Item3.Origin==tableBuild[0].ResultOrigin()).ToList();
            if(stores.Count!=1||!f.AllNormalExitsAfter(stores[0].Item4))return null;
            field=stores[0].Item1.Name;
        }
        if(field==null||!cat.FinalField(DefaultAttrs,field))return null;
        // Prove lookup reads this same actual stored registry field;
        // direct put on a temporary map is not a registration proof.
        Flow lookup=Get(DefaultAttrs,"getSupplier",D("net.minecraft.world.entity.ai.attributes.AttributeSupplier","net.minecraft.world.entity.EntityType"));
        if(lookup==null||!lookup.Complete||!lookup.ResolvedAll||lookup.Returns.Count==0)return null;
        var gets=lookup.Calls.Values.Where(x=>x.M!=null&&x.M.Name=="get"&&x.Receiver!=null&&x.Receiver.Origin==fieldPrefix+field+"@static"
            &&x.Args.Length==1&&x.Args[0].Origin=="arg0").ToList();
        if(gets.Count!=1||gets[0].ResultOrigin()==null||!lookup.AllNormalExitsAfter(gets[0].PC)||!lookup.Returns.All(x=>x.Origin==gets[0].ResultOrigin()))return null;
        // No unclassified calls may mutate the same stored table in the
        // inspected initializer. Other source implementations stay unknown.
        if(f.Calls.Values.Any(x=>x.M==null||!((x.M.Owner=="java/util/HashMap"&&x.M.Name=="<init>")||(x.M.Owner=="java/util/Map"&&x.M.Name=="put")
            ||(x.M.Owner=="com/google/common/collect/ImmutableMap$Builder"&&(x.M.Name=="put"||x.M.Name=="build"))
            ||(x.M.Owner=="com/google/common/collect/ImmutableMap"&&x.M.Name=="builder")||(x.M.Owner==Builder&&x.M.Name=="build")
            ||(x.M.Owner==Cow&&x.M.Name=="createAttributes"&&x.Receiver==null))))return null;
        return "cow_registered_own_attribute_builder";
    }
    private string Handed(){
        string d=D("void","net.minecraft.nbt.CompoundTag");
        Flow write=Get(Mob,"addAdditionalSaveData",d),read=Get(Mob,"readAdditionalSaveData",d);
        if(write==null||read==null||!write.Complete||!read.Complete)return null;
        var w=write.Find(Tag,"putBoolean").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="arg0"&&x.Args.Length==2&&x.Args[0].Origin=="str:LeftHanded"&&x.Args[1].Origin=="call:"+Mob+".isLeftHanded@this").ToList();
        var s=read.Find(Mob,"setLeftHanded").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="this"&&x.Args.Length==1&&x.Args[0].Origin=="call:"+Tag+".getBoolean@arg0(str:LeftHanded)").ToList();
        return w.Count==1&&s.Count==1?"Mob_LeftHanded_boolean_write_read_if_reached":null;
    }
    private string AttributeIo(){
        string d=D("void","net.minecraft.nbt.CompoundTag");
        Flow w=Get(Living,"addAdditionalSaveData",d),r=Get(Living,"readAdditionalSaveData",d);
        if(w==null||r==null||!w.Complete||!r.Complete)return null;
        var wg=w.Find(Living,"getAttributes").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="this"&&x.Args.Length==0).ToList();
        var rg=r.Find(Living,"getAttributes").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="this"&&x.Args.Length==0).ToList();
        if(wg.Count!=1||rg.Count!=1||wg[0].ResultOrigin()==null||rg[0].ResultOrigin()==null)return null;
        var saves=w.Find(AttrMap,"save").Where(x=>x.Receiver!=null&&x.Receiver.Origin==wg[0].ResultOrigin()&&x.Args.Length==0).ToList();
        if(saves.Count!=1||saves[0].ResultOrigin()==null)return null;
        var ww=w.Find(Tag,"put").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="arg0"&&x.Args.Length==2&&
            (x.Args[0].Origin=="str:attributes"||x.Args[0].Origin=="str:Attributes")&&x.Args[1].Origin==saves[0].ResultOrigin()).ToList();
        if(ww.Count!=1)return null;string key=ww[0].Args[0].Origin;
        var reads=r.Find(Tag,"getList").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="arg0"&&x.Args.Length>0&&x.Args[0].Origin==key).ToList();
        if(reads.Count!=1||reads[0].ResultOrigin()==null)return null;
        var rr=r.Find(AttrMap,"load").Where(x=>x.Receiver!=null&&x.Receiver.Origin==rg[0].ResultOrigin()&&x.Args.Length==1&&x.Args[0].Origin==reads[0].ResultOrigin()).ToList();
        return rr.Count==1?"LivingEntity_AttributeMap_save_read_if_reached_"+(key=="str:attributes"?"lowercase":"uppercase"):null;
    }
    private string PermanentIo(){
        // Require known direct carrier chain, not the mere presence of
        // class/member names. Complex iteration may remain unresolved.
        Flow w=Get(Instance,"save",D("net.minecraft.nbt.CompoundTag")),r=Get(Instance,"load",D("void","net.minecraft.nbt.CompoundTag"));
        if(w==null||r==null||!w.Complete||!r.Complete||!w.ResolvedAll||!r.ResolvedAll)return null;
        var ms=w.Find(Modifier,"save").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="field:"+Instance+".permanentModifiers@this"&&x.Args.Length==0).ToList();
        if(ms.Count!=1||ms[0].ResultOrigin()==null)return null;
        var ws=w.Find(Tag,"put").Where(x=>x.Args.Length==2&&x.Args[0].Origin.StartsWith("str:",StringComparison.Ordinal)&&x.Args[1].Origin==ms[0].ResultOrigin()).ToList();
        if(ws.Count!=1)return null;string key=ws[0].Args[0].Origin;
        var reads=r.Find(Tag,"getCompound").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="arg0"&&x.Args.Length==1&&x.Args[0].Origin==key).ToList();
        if(reads.Count!=1||reads[0].ResultOrigin()==null)return null;
        var ml=r.Find(Modifier,"load").Where(x=>x.Receiver==null&&x.Args.Length==1&&x.Args[0].Origin==reads[0].ResultOrigin()).ToList();
        if(ml.Count!=1||ml[0].ResultOrigin()==null)return null;
        var rs=r.Find(Instance,"addPermanentModifier").Where(x=>x.Receiver!=null&&x.Receiver.Origin=="this"&&x.Args.Length==1&&x.Args[0].Origin==ml[0].ResultOrigin()).ToList();
        if(rs.Count!=1)return null;
        Flow install=Get(Instance,"addPermanentModifier",D("void","net.minecraft.world.entity.ai.attributes.AttributeModifier"));
        if(install==null||!install.Complete||!install.ResolvedAll)return null;
        var stores=install.Writes.Where(x=>x.Item1!=null&&x.Item1.Owner==Instance&&x.Item1.Name=="permanentModifiers").ToList();
        bool direct=stores.Count>0&&stores.All(x=>x.Item2.Origin=="this"&&x.Item3.Origin=="arg0")&&stores.Any(x=>install.AllNormalExitsAfter(x.Item4));
        var puts=install.Calls.Values.Where(x=>x.M!=null&&x.M.Owner=="java/util/Map"&&x.M.Name=="put"&&x.Receiver!=null&&x.Receiver.Origin=="field:"+Instance+".permanentModifiers@this"&&x.Args.Length==2&&x.Args[1].Origin=="arg0").ToList();
        return direct||(puts.Count==1&&install.AllNormalExitsAfter(puts[0].PC))?"AttributeInstance_permanent_modifier_direct_save_read":null;
    }
}

internal static class Collector {
    internal const long JarLimit=256L*1024*1024,MapLimit=64L*1024*1024;
    internal static string VersionDir(string root){return Path.Combine(Guard.Exact(root),"versions","1.21.1");}
    internal static string Pick(string[] candidates,string explicitRoot){
        var possible=new List<string>();
        foreach(string raw in candidates){
            if(String.IsNullOrWhiteSpace(raw))continue;string root=Guard.Exact(raw);
            if(possible.Any(x=>Guard.EqualPath(x,root)))continue;
            if(explicitRoot!=null&&!Guard.EqualPath(Guard.Exact(explicitRoot),root))continue;
            string dir=VersionDir(root);
            if(File.Exists(Path.Combine(dir,"1.21.1.json"))||File.Exists(Path.Combine(dir,"1.21.1.jar")))possible.Add(root);
        }
        Guard.Need(possible.Count!=0,"version_install_missing");
        Guard.Need(possible.Count==1,"ambiguous_root");return possible[0];
    }
    internal static string MappingPath(string root,string supplied){
        if(String.IsNullOrWhiteSpace(supplied))return null;
        string p=Guard.Exact(supplied),v=Guard.Exact(VersionDir(root));
        Guard.Need(Guard.EqualPath(Path.GetDirectoryName(p),v)&&
            (String.Equals(Path.GetFileName(p),"client_mappings.txt",Guard.Windows?StringComparison.OrdinalIgnoreCase:StringComparison.Ordinal)||
             String.Equals(Path.GetFileName(p),"1.21.1-client-mappings.txt",Guard.Windows?StringComparison.OrdinalIgnoreCase:StringComparison.Ordinal)),"mapping_path");
        Guard.Need(File.Exists(p),"missing_map");return p;
    }
    internal static Report Collect(string root,string explicitMap){
        var r=new Report();
        try{
            string dir=VersionDir(root);Guard.NoLinks(dir);
            Manifest manifest;
            using(FileStream f=Guard.Open(Path.Combine(dir,"1.21.1.json"),1048576))manifest=Manifest.Read(Guard.Read(f,1048576));
            using(FileStream jar=Guard.Open(Path.Combine(dir,"1.21.1.jar"),JarLimit)){
                string sh=Guard.Hash(jar,true),sha=Guard.Hash(jar,false);
                Guard.Need(sh==manifest.ClientHash,"jar_hash");
                using(var z=new LocalZip(jar)){
                    Manifest.Embedded(z);
                    r.Version="1.21.1";r.Source.Side="client_manifest_self_match";r.Source.JarSha1=sh;r.Source.JarSha256=sha;
                    string mp=MappingPath(root,explicitMap);
                    if(mp==null){r.Reasons.Add("missing_map");return r;}
                    using(FileStream map=Guard.Open(mp,MapLimit)){
                        string mh=Guard.Hash(map,true),ms=Guard.Hash(map,false);Guard.Need(mh==manifest.MapHash,"mapping_hash");
                        byte[] raw=Guard.Read(map,(int)MapLimit);
                        Names n=Names.Read(raw);Array.Clear(raw,0,raw.Length);
                        // The exact side's namespace must resolve both
                        // core expected classes and their real class tables.
                        var c=new Catalog(n,z);c.LoadOriginal(Evidence.Cow);c.LoadOriginal(Evidence.Mob);c.LoadOriginal(Evidence.EntityType);c.LoadOriginal(Evidence.Random);
                        r.Source.MapSha1=mh;r.Source.MapSha256=ms;
                        new Evidence(c).Inspect(r);
                        Guard.Need(Guard.Hash(map,true)==mh&&Guard.Hash(map,false)==ms,"changed_input");
                    }
                }
                Guard.Need(Guard.Hash(jar,true)==sh&&Guard.Hash(jar,false)==sha,"changed_input");
            }
            if(r.Facts.Values.Any(x=>x==null))r.Reasons.Add("incomplete_facts");
        }catch(Refusal e){
            // Never publish partial facts on authentication/format failure.
            var n=new Report();n.Version=r.Version;n.Source.Side=r.Source.Side;n.Source.JarSha1=r.Source.JarSha1;n.Source.JarSha256=r.Source.JarSha256;
            if(e.Reason=="changed_input"){n=new Report();}
            n.Reasons.Add(e.Reason);r=n;
        }catch(Exception){r=new Report();r.Reasons.Add("io_or_format");}
        return r;
    }
    internal static void WriteNew(string path,Report r){
        string p=Guard.Exact(path);Guard.NoLinks(Path.GetDirectoryName(p));
        byte[] bytes=r.Encode();
        using(var file=new FileStream(p,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
            Guard.Need(Guard.EqualPath(Guard.HandlePath(file),p),"handle_path");
            Guard.NoLinks(p);file.Write(bytes,0,bytes.Length);file.Flush(true);
        }
    }
}
internal static class LocalEggEvidence {
    private static Report Problem(string reason){var r=new Report();r.Reasons.Add(reason);return r;}
    public static int Main(string[] args){
        // Explicit separate target only. Cow default is unchanged.
        if(args.Length>=2&&args[0]=="--target"&&args[1]=="spider")return LocalSpiderEvidence.Run(args.Skip(2).ToArray());
        Report report;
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
            var known=new[]{Path.Combine(profile,"curseforge","minecraft","Install"),Path.Combine(appdata,".minecraft")};
            string selected=Collector.Pick(known,root);
            report=Collector.Collect(selected,map);
        }catch(Refusal e){report=Problem(e.Reason);}catch(Exception){report=Problem("io_or_format");}
        try{
            string dir=AppDomain.CurrentDomain.BaseDirectory;
            string name="Evidencia-Ovos-Java-"+DateTime.UtcNow.ToString("yyyyMMdd-HHmmss-fff",CultureInfo.InvariantCulture)+".json";
            Collector.WriteNew(Path.Combine(dir,name),report);
            Console.WriteLine(report.Status);return report.Status=="OBSERVED_LOCAL"?0:2;
        }catch(Exception){Console.WriteLine("INSUFFICIENT");return 3;}
    }
}
}
