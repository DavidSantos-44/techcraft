// Direct official numeric bounding-box witness; no original models, textures, or assets.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
public class EndChorusShapeOracle {
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 static String boxes(List<ewx> list){
    var rows=new ArrayList<String>();
    for(var b:list)rows.add(String.format(java.util.Locale.ROOT,"%d,%d,%d,%d,%d,%d",Math.round(b.a*16),Math.round(b.b*16),Math.round(b.c*16),Math.round(b.d*16),Math.round(b.e*16),Math.round(b.f*16)));
    return String.join(";",rows);
 }
 public static void main(String[] args)throws Exception{
   init(ab.class);init(akt.class);
   dcc getter=(dcc)Proxy.newProxyInstance(dcc.class.getClassLoader(),new Class<?>[]{dcc.class},(o,m,a)->{
      if(m.getName().equals("a_"))return dga.a.o();
      if(m.getName().equals("I_"))return 0;
      if(m.getName().equals("J_"))return 256;
      if(m.getName().equals("c_"))return null;
      if(m.isDefault())return InvocationHandler.invokeDefault(o,m,a);
      throw new UnsupportedOperationException(m.toString());});
   var pos=new jd(0,10,0);
   try(var out=new PrintWriter(args[0])){
      var props=List.of(dlm.g,dlm.f,dlm.b,dlm.d,dlm.e,dlm.c);
      for(int i=0;i<70;i++){
         dtc s=i<64?dga.ku.o():dga.kv.o();
         if(i<64){for(int b=0;b<6;b++)s=s.a(props.get(b),(i&(1<<b))!=0);}
         else s=s.a(dhd.c,i-64);
         out.println(i+" "+boxes(s.j(getter,pos).e())+" | "+boxes(s.k(getter,pos).e())+" | "+boxes(s.l(getter,pos).e())+" | "+s.d());
      }
   }
 }
}
