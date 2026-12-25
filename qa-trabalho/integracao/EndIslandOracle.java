// Evidence-only numeric oracle; authorized Java 1.21.1 reference classpath, no server startup or game assets distributed.
import java.lang.reflect.*;
import java.io.PrintWriter;
public class EndIslandOracle{
  static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
  public static void main(String[] args)throws Exception{init(ab.class);init(akt.class);
    Class<?> cls=Class.forName("dys$i");
    Constructor<?> ctor=cls.getDeclaredConstructor(long.class);ctor.setAccessible(true);
    Method compute=cls.getDeclaredMethod("a",Class.forName("dyr$b"));compute.setAccessible(true);
    Constructor<?> ctx=Class.forName("dyr$e").getDeclaredConstructor(int.class,int.class,int.class);ctx.setAccessible(true);
    long[] seeds={0,1,42,123456,-1L,0x123456789abcdefL,Long.MIN_VALUE,Long.MAX_VALUE};
    int[] xyz={-999999,-100001,-16009,-16000,-1025,-1024,-1008,-1000,-17,-16,-9,-8,-1,0,1,7,8,9,16,17,999,1000,1008,1024,1025,16000,16009,100001,999999};
    try(PrintWriter out=new PrintWriter(args[0])){
      for(long seed:seeds){Object fn=ctor.newInstance(seed);
        for(int x:xyz)for(int z:xyz){
          double a=(double)compute.invoke(fn,ctx.newInstance(x,0,z));
          double b=(double)compute.invoke(fn,ctx.newInstance(x,255,z));
          if(Double.doubleToLongBits(a)!=Double.doubleToLongBits(b))throw new IllegalStateException("unexpected y effect");
          out.printf("%s %d %d %016x%n",Long.toUnsignedString(seed),x,z,Double.doubleToLongBits(a));
        }
      }
    }
  }
}
