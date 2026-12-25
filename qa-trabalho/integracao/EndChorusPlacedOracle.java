// Direct official numeric placed-feature trace; synthetic terrain/biome, no original assets.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
public class EndChorusPlacedOracle {
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 static String key(jd p){return p.u()+","+p.v()+","+p.w();}
 static int kind(dtc s){return s.a(dga.ku)?1:s.a(dga.kv)?2:s.a(dga.a)?0:s.a(dga.fz)?3:s.a(dga.b)?4:-1;}
 static int value(dtc s,int k){
   if(k==2)return (Integer)s.c(dhd.c);
   int b=0;var props=List.of(dlm.g,dlm.f,dlm.b,dlm.d,dlm.e,dlm.c);
   for(int i=0;i<props.size();i++)if((Boolean)s.c(props.get(i)))b|=1<<i;
   return b;
 }
 static dtc base(int mode,jd p){
   int x=p.u(),y=p.v(),z=p.w();
   if(mode==2&&Math.floorMod(x*3+z,11)==0)return dga.a.o();
   int h=mode==1?6+Math.floorMod(x+2*z,5):6;
   if(y==h&&mode==3&&Math.floorMod(x+z,3)==0)return dga.b.o();
   return y<=h&&y>=0?dga.fz.o():dga.a.o();
 }
 static boolean high(int mode,jd p){return mode!=2||Math.floorMod(p.u()+2*p.w(),3)!=0;}
 public static void main(String[] args)throws Exception{
  init(ab.class);init(akt.class);
  var hm=(dyy.a)Class.forName("dyy$a").getEnumConstants()[4];
  var predicate=hm.e();
  System.err.println("MOTION_BLOCKING stem="+predicate.test(dga.ku.o())+" flower="+predicate.test(dga.kv.o()));
  try(var out=new PrintWriter(args[0])){
   for(int mode=0;mode<4;mode++)for(int seed=0;seed<64;seed++){
    int scenario=mode,ox=(seed%3-1)*16,oz=(seed%5-2)*16;
    Map<String,dtc> map=new HashMap<>();List<String> writes=new ArrayList<>(),probes=new ArrayList<>();
    dds world=(dds)Proxy.newProxyInstance(dds.class.getClassLoader(),new Class<?>[]{dds.class},(o,m,a)->{
      if(a!=null&&a.length>=3&&a[0] instanceof jd pos&&a[1] instanceof dtc st){
       int k=kind(st);if(k!=1&&k!=2)throw new IllegalStateException("unexpected write "+k);
       map.put(key(pos),st);writes.add(key(pos)+","+k+","+value(st,k));return true;
      }
      if(a!=null&&a.length==3&&a[0]==hm&&a[1] instanceof Integer x&&a[2] instanceof Integer z){
        for(int y=63;y>=0;y--){jd p=new jd(x,y,z);if(predicate.test(map.getOrDefault(key(p),base(scenario,p))))return y+1;}
        return 0;
      }
      if(m.getName().equals("I_"))return 0;
      if(m.getName().equals("J_"))return 256;
      if(a!=null&&a.length==1&&a[0] instanceof jd pos){
       dtc st=map.getOrDefault(key(pos),base(scenario,pos));
       if(m.getName().equals("a_"))return st;
       if(m.getName().equals("u"))return st.a(dga.a);
      }
      if(m.isDefault())return InvocationHandler.invokeDefault(o,m,a);
      throw new UnsupportedOperationException(m.toString());});
    var rng=new dzx(new dzz(0L));var dec=rng.a(seed,ox,oz);rng.b(dec,0,9);
    var uf=sun.misc.Unsafe.class.getDeclaredField("theUnsafe");uf.setAccessible(true);var unsafe=(sun.misc.Unsafe)uf.get(null);
    var ctx=(eiw)unsafe.allocateInstance(eiw.class);var lf=eiw.class.getDeclaredField("a");lf.setAccessible(true);lf.set(ctx,world);
    var origin=new jd(ox,0,oz);
    ein.a(bqc.a(0,4)).a_(ctx,rng,origin)
      .flatMap(p->eis.a().a_(ctx,rng,p))
      .flatMap(p->eir.a(hm).a_(ctx,rng,p))
      .forEachOrdered(p->{
        if(!high(scenario,p)){probes.add(key(p)+",B");return;}
        boolean result=new ebp(eep.a).a(new ecg<>(Optional.empty(),world,null,rng,p,eep.b));
        probes.add(key(p)+","+(result?"Y":"N"));
      });
    out.println(mode+" "+seed+" "+ox+" "+oz+" "+String.join(";",probes)+" | "+String.join(";",writes));
   }
  }
 }
}
