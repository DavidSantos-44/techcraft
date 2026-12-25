// Numeric witness using official dedicated Java 1.21.1 placement and biome classes; no assets.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
public class EndSmallIslandsOracle {
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 static String key(jd p){return p.u()+","+p.v()+","+p.w();}
 @SuppressWarnings({"unchecked","rawtypes"})
 public static void main(String[] args)throws Exception{
   init(ab.class);init(akt.class);
   var cls=Class.forName("dys$i");var ctor=cls.getDeclaredConstructor(long.class);ctor.setAccessible(true);
   var bc=den.class.getDeclaredConstructor(jm.class,jm.class,jm.class,jm.class,jm.class);bc.setAccessible(true);
   den biomes=(den)bc.newInstance(jm.a("central"),jm.a("highlands"),jm.a("midlands"),jm.a("small"),jm.a("barrens"));
   var samplerClass=Class.forName("def$f");var sc=samplerClass.getDeclaredConstructor(dyr.class,dyr.class,dyr.class,dyr.class,dyr.class,dyr.class,List.class);sc.setAccessible(true);
   var get=den.class.getMethod("getNoiseBiome",int.class,int.class,int.class,samplerClass);
   var weighted=new bqd(bpb.<bpw>a().a(bpt.a(1),3).a(bpt.a(2),1).a());
   var rarity=ejb.a(14);var count=ein.a(weighted);var square=eis.a();var height=eiq.a(dzs.a(55),dzs.a(70));
   var island=new ecb(eep.a);
   var uf=sun.misc.Unsafe.class.getDeclaredField("theUnsafe");uf.setAccessible(true);var unsafe=(sun.misc.Unsafe)uf.get(null);
   var ctx=(eiw)unsafe.allocateInstance(eiw.class);
   var min=dzv.class.getDeclaredField("a");min.setAccessible(true);min.setInt(ctx,0);
   var h=dzv.class.getDeclaredField("b");h.setAccessible(true);h.setInt(ctx,256);
   try(var out=new PrintWriter(args[0])){
    for(long seed:new long[]{0,1,42,-1,Long.MIN_VALUE,0x123456789abcdefL}){
     dyr fn=(dyr)ctor.newInstance(seed);Object sampler=sc.newInstance(fn,fn,fn,fn,fn,fn,List.of());
     ddy manager=new ddy((x,y,z)->{try{return (jm)get.invoke(biomes,x,y,z,sampler);}catch(Exception e){throw new RuntimeException(e);}},ddy.a(seed));
     for(int dz=-16;dz<16;dz++)for(int dx=-16;dx<16;dx++){
       int ox=(dx-80)*16,oz=(dz-80)*16;
       var rng=new dzx(new dzz(0L));long dec=rng.a(seed,ox,oz);rng.b(dec,0,0);
       var probes=new ArrayList<String>();var writes=new ArrayList<String>();
       dds world=(dds)Proxy.newProxyInstance(dds.class.getClassLoader(),new Class<?>[]{dds.class},(p,m,a)->{
        if(a!=null&&a.length>=3&&a[0] instanceof jd pos&&a[1] instanceof dtc st){
          if(!st.a(dga.fz))throw new IllegalStateException("not end stone");writes.add(key(pos));return true;}
        if(m.getName().equals("c_"))return null;
        if(m.isDefault())return InvocationHandler.invokeDefault(p,m,a);
        throw new UnsupportedOperationException(m.toString());});
       rarity.a_(ctx,rng,new jd(ox,0,oz))
         .flatMap(p->count.a_(ctx,rng,p))
         .flatMap(p->square.a_(ctx,rng,p))
         .flatMap(p->height.a_(ctx,rng,p))
         .forEachOrdered(p->{
           Object biome=manager.a(p).a();boolean ok=biome.equals("small");
           probes.add(key(p)+","+(ok?"Y":"N"));
           if(ok&&!island.a(new ecg<>(Optional.empty(),world,null,rng,p,eep.b)))throw new IllegalStateException("feature refused");
         });
       out.println(Long.toUnsignedString(seed)+" "+ox+" "+oz+" "+String.join(";",probes)+" | "+String.join(";",writes));
     }
    }
   }
 }
}
