// Direct numeric RNG witness only; synthetic chunk coordinates and no original assets.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
public class EndChorusDecorationOracle {
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 public static void main(String[] args)throws Exception{
  init(ab.class);init(akt.class);
  try(var out=new PrintWriter(args[0])){
   for(long seed:new long[]{0,1,42,20261225,-1,Long.MIN_VALUE,Long.MAX_VALUE,0x123456789abcdefL})
   for(int x:new int[]{0,1024,-1024,2000000})for(int z:new int[]{-1024,0,4096,-70000}){
    dzx r=new dzx(new dzz(0L));
    long dec=r.a(seed,x,z);r.b(dec,0,9);
    int count=r.a(5);var s=new StringJoiner(" ");
    for(int i=0;i<count;i++){s.add(Integer.toString(r.a(16)));s.add(Integer.toString(r.a(16)));
      // Consume a different amount per candidate to test interleaving, not a fixed stream of positions.
      for(int j=0;j<(i+1)*3;j++)s.add(Integer.toString(r.a(4)));
    }
    out.printf("%s %d %d %s %d %s%n",Long.toUnsignedString(seed),x,z,Long.toUnsignedString(dec),count,s);
   }
  }
 }
}
