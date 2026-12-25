// Evidence-only numeric oracle; authorized Java 1.21.1 reference classpath, no server startup or game assets distributed.
import java.lang.reflect.*;
import java.io.PrintWriter;
import java.util.List;
public class EndBiomeOracle{
  static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
  @SuppressWarnings("unchecked")
  public static void main(String[] args)throws Exception{init(ab.class);init(akt.class);
    Class<?> cls=Class.forName("dys$i");Constructor<?> ctor=cls.getDeclaredConstructor(long.class);ctor.setAccessible(true);
    Constructor<?> bc=den.class.getDeclaredConstructor(jm.class,jm.class,jm.class,jm.class,jm.class);bc.setAccessible(true); den biome=(den)bc.newInstance(jm.a("central"),jm.a("highlands"),jm.a("midlands"),jm.a("small"),jm.a("barrens"));
    Class<?> samplerClass=Class.forName("def$f"); Constructor<?> sc=samplerClass.getDeclaredConstructor(dyr.class,dyr.class,dyr.class,dyr.class,dyr.class,dyr.class,List.class);sc.setAccessible(true);
    Method get=den.class.getMethod("getNoiseBiome",int.class,int.class,int.class,samplerClass);
    long[] seeds={0,1,42,123456,-1L,0x123456789abcdefL,Long.MIN_VALUE,Long.MAX_VALUE};
    int[] quart={-249999,-25001,-4001,-4000,-258,-257,-256,-255,-5,-4,-3,-2,-1,0,1,2,3,4,5,255,256,257,258,4000,4001,25001,249999};
    try(PrintWriter out=new PrintWriter(args[0])){
      for(long seed:seeds){dyr fn=(dyr)ctor.newInstance(seed);Object sampler=sc.newInstance(fn,fn,fn,fn,fn,fn,List.of());
        for(int x:quart)for(int z:quart){
          Object a=((jm)get.invoke(biome,x,0,z,sampler)).a();Object b=((jm)get.invoke(biome,x,63,z,sampler)).a();
          if(!a.equals(b))throw new IllegalStateException("unexpected y effect");
          out.printf("%s %d %d %s%n",Long.toUnsignedString(seed),x,z,a);
        }
      }
    }
  }
}
