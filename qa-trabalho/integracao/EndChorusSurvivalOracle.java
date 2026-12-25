// Direct numeric survival witness in synthetic neighborhoods; no original assets.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
public class EndChorusSurvivalOracle{
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 static int[][] offsets={{0,-1,0},{0,1,0},{0,0,-1},{1,0,0},{0,0,1},{-1,0,0},{0,-1,-1},{1,-1,0},{0,-1,1},{-1,-1,0}};
 static void probe(PrintWriter out,int[] cells)throws Exception{
   dtc[] kinds={dga.a.o(),dga.ku.o(),dga.fz.o(),dga.kv.o(),dga.b.o()};
   jd root=new jd(0,10,0);
   dcz view=(dcz)Proxy.newProxyInstance(dcz.class.getClassLoader(),new Class<?>[]{dcz.class},(o,m,a)->{
     if(a!=null&&a.length==1&&a[0] instanceof jd at){
       int id=0;for(int i=0;i<offsets.length;i++){var p=offsets[i];if(at.u()==p[0]&&at.v()==10+p[1]&&at.w()==p[2]){id=cells[i];break;}}
       if(m.getName().equals("a_"))return kinds[id];
       if(m.getName().equals("u"))return id==0;
     }
     if(m.isDefault())return InvocationHandler.invokeDefault(o,m,a);
     throw new UnsupportedOperationException(m.toString());});
   boolean stem=dga.ku.o().a(view,root),flower=dga.kv.o().a(view,root);
   out.println(String.join("",Arrays.stream(cells).mapToObj(Integer::toString).toList())+" "+(stem?1:0)+" "+(flower?1:0));
 }
 public static void main(String[] args)throws Exception{
  init(ab.class);init(akt.class);
  try(var out=new PrintWriter(args[0])){
    var rng=new java.util.Random(7531);
    for(int n=0;n<10000;n++){
      int[] cells=new int[10];for(int i=0;i<10;i++)cells[i]=rng.nextInt(5);
      probe(out,cells);
    }
    for(int bottom=0;bottom<5;bottom++)for(int top=0;top<5;top++)for(int side=0;side<5;side++)for(int support=0;support<5;support++){
      int[] cells=new int[10];cells[0]=bottom;cells[1]=top;cells[2]=side;cells[6]=support;probe(out,cells);
    }
  }
 }
}
