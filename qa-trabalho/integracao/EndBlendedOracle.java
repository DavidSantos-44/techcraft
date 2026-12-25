// Evidence-only numeric oracle, authorized Java 1.21.1 dedicated reference classpath; no server startup or game material embedded.
import java.lang.reflect.Method;
import java.io.PrintWriter;
public class EndBlendedOracle{
  static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
  public static void main(String[] args)throws Exception{
    init(ab.class);init(akt.class);
    long[] seeds={0,42,-1L,0x123456789abcdefL};
    int[] xs={-999999,-32008,-1025,-17,-1,0,15,1008,16008,999999};
    int[] ys={0,1,4,31,32,56,64,127};
    Class<?> context=Class.forName("dyr$e");
    var ctor=context.getDeclaredConstructor(int.class,int.class,int.class);ctor.setAccessible(true);
    var method=eoe.class.getMethod("a",Class.forName("dyr$b"));
    try(PrintWriter out=new PrintWriter(args[0])){
      for(long seed:seeds){
        eoe fn=new eoe(new dyz(seed),0.25,0.25,80.,160.,4.);
        for(int x:xs)for(int z:xs)for(int y:ys){
          double n=(double)method.invoke(fn,ctor.newInstance(x,y,z));
          out.printf("%s %d %d %d %016x%n",Long.toUnsignedString(seed),x,y,z,Double.doubleToLongBits(n));
        }
      }
    }
  }
}
