// Direct numeric neighbor update and scheduled tick witness; no original assets.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
public class EndChorusUpdateOracle{
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 static int[][] offsets={{0,-1,0},{0,1,0},{0,0,-1},{1,0,0},{0,0,1},{-1,0,0},{0,-1,-1},{1,-1,0},{0,-1,1},{-1,-1,0}};
 static ji[] dirs={ji.a,ji.b,ji.c,ji.f,ji.d,ji.e};
 static int[] bits={0,1,2,5,3,4};
 static void probe(PrintWriter out,int[] cells,int mask,int age,int d)throws Exception{
   dtc[] kinds={dga.a.o(),dga.ku.o(),dga.fz.o(),dga.kv.o(),dga.b.o()};
   jd root=new jd(0,10,0);
   int[] ticks={0,0};
   dcx level=(dcx)Proxy.newProxyInstance(dcx.class.getClassLoader(),new Class<?>[]{dcx.class},(o,m,a)->{
     if(a!=null&&a.length==3&&a[0] instanceof jd at&&a[2] instanceof Integer delay){
       if(a[1]==dga.ku||a[1]==dga.kv){if(!at.equals(root)||delay!=1)throw new IllegalStateException("tick");ticks[a[1]==dga.ku?0:1]++;return null;}
     }
     if(a!=null&&a.length==1&&a[0] instanceof jd at){
       int id=0;for(int i=0;i<offsets.length;i++){var p=offsets[i];if(at.u()==p[0]&&at.v()==10+p[1]&&at.w()==p[2]){id=cells[i];break;}}
       if(m.getName().equals("a_"))return kinds[id];
       if(m.getName().equals("u"))return id==0;
     }
     if(m.isDefault())return InvocationHandler.invokeDefault(o,m,a);
     throw new UnsupportedOperationException(m.toString());});
   var props=List.of(dlm.g,dlm.f,dlm.b,dlm.d,dlm.e,dlm.c);
   dtc stem=dga.ku.o();for(int b=0;b<6;b++)stem=stem.a(props.get(b),(mask&(1<<b))!=0);
   var delta=offsets[d];jd neighbor=new jd(delta[0],10+delta[1],delta[2]);
   var st=stem.a(dirs[d],kinds[cells[d]],level,root,neighbor);
   var fl=dga.kv.o().a(dhd.c,age).a(dirs[d],kinds[cells[d]],level,root,neighbor);
   if(!st.a(dga.ku)||!fl.a(dga.kv))throw new IllegalStateException("unexpected result");
   int result=0;for(int b=0;b<6;b++)if((Boolean)st.c(props.get(b)))result|=1<<b;
   out.println(String.join("",Arrays.stream(cells).mapToObj(Integer::toString).toList())+" "+mask+" "+age+" "+d+" "+result+" "+ticks[0]+" "+fl.c(dhd.c)+" "+ticks[1]);
 }
 public static void main(String[] args)throws Exception{
  init(ab.class);init(akt.class);
  try(var out=new PrintWriter(args[0])){
    var rng=new java.util.Random(4531);
    for(int n=0;n<512;n++){
      int[] cells=new int[10];for(int i=0;i<10;i++)cells[i]=rng.nextInt(5);
      int mask=rng.nextInt(64),age=rng.nextInt(6);
      for(int d=0;d<6;d++)probe(out,cells,mask,age,d);
    }
  }
 }
}
