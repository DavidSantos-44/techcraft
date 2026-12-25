// Evidence-only numeric oracle, authorized Java 1.21.1 dedicated reference classpath; no server startup or game material embedded.
import java.lang.reflect.Method;
import java.io.PrintWriter;
public class EndColumnOracle {
  static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
  public static void main(String[] args)throws Exception{
    init(ab.class);init(akt.class);
    var lookup=pd.a();
    var settings=lookup.b(lu.aO).b(dzd.g);
    var biome=den.a(lookup.b(lu.aF));
    var generator=new dzb(biome,settings);
    var noise=settings.a().f();
    int min=noise.c(),height=noise.d();
    var accessor=dcy.e(min,height);
    long[] seeds={0,42,-1L,0x123456789abcdefL};
    int[] coords={-32008,-16008,-1025,-1008,-17,-1,0,15,16,1008,1025,16008,32008};
    try(PrintWriter out=new PrintWriter(args[0])){
      for(long seed:seeds){
        var state=dzm.a(settings.a(),lookup.b(lu.aP),seed);
        for(int x:coords)for(int z:coords){
          var column=generator.a(x,z,accessor,state);
          int count=0,bottom=-999,top=-999;
          StringBuilder bits=new StringBuilder(height);
          for(int y=min;y<min+height;y++){
            boolean solid=!column.a(y).i();bits.append(solid?'1':'0');
            if(solid){count++;if(bottom==-999)bottom=y;top=y;}
          }
          out.printf("%s %d %d %d %d %d %d %d %s%n",Long.toUnsignedString(seed),x,z,min,height,bottom,top,count,bits);
        }
      }
    }
  }
}
