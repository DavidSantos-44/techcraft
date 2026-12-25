// Evidence-only numeric position oracle; authorized Java 1.21.1 reference classpath, no server startup, no game material included.
import java.util.*;
import java.io.PrintWriter;
import java.lang.reflect.*;
import java.util.function.Predicate;
import sun.misc.Unsafe;
public class EndCityPositionOracle{
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 public static void main(String[] args)throws Exception{
   init(ab.class);init(akt.class);
   var lookup=pd.a();var settings=lookup.b(lu.aO).b(dzd.g);var biome=den.a(lookup.b(lu.aF));var generator=new dzb(biome,settings);
   var accessor=dcy.e(0,128);
   Field f=Unsafe.class.getDeclaredField("theUnsafe");f.setAccessible(true);elp structure=(elp)((Unsafe)f.get(null)).allocateInstance(elp.class);
   Class<?> ctx=Class.forName("ejr$a");Constructor<?> c=ctx.getDeclaredConstructor(ka.class,duz.class,dea.class,dzm.class,enu.class,long.class,dcd.class,dcy.class,Predicate.class);c.setAccessible(true);
   Method raw=elp.class.getMethod("a",ctx),valid=elp.class.getMethod("b",ctx);
   Method pos=Class.forName("ejr$b").getMethod("b");
   Predicate<jm<ddw>> filter=h->h.g().equals("minecraft:end_highlands")||h.g().equals("minecraft:end_midlands");
   long[] seeds={0,42,-1L,0x123456789abcdefL};
   int[] chunks={-2001,-1001,-65,-64,-63,-10,-1,0,10,63,64,65,1001,2001};
   try(PrintWriter out=new PrintWriter(args[0])){
    for(long seed:seeds){dzm state=dzm.a(settings.a(),lookup.b(lu.aP),seed);
     for(int x:chunks)for(int z:chunks){
       dcd cp=new dcd(x,z);dzx rng=new dzx(new dyz(seed));rng.c(seed,x,z);int rot=dmm.a(rng).ordinal();
       Object a=c.newInstance(null,generator,biome,state,null,seed,cp,accessor,filter);
       Object b=c.newInstance(null,generator,biome,state,null,seed,cp,accessor,filter);
       Optional<?> unfiltered=(Optional<?>)raw.invoke(structure,a),accepted=(Optional<?>)valid.invoke(structure,b);
       jd p=unfiltered.isPresent()?(jd)pos.invoke(unfiltered.get()):null;
       if(accepted.isPresent()&&p==null)throw new IllegalStateException();
       out.printf("%s %d %d %d %d %d %d %d%n",Long.toUnsignedString(seed),x,z,rot,p==null?0:p.u(),p==null?-1:p.v(),p==null?0:p.w(),accepted.isPresent()?1:0);
     }
    }
   }
 }
}
