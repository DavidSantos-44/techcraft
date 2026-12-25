// Evidence-only: official dedicated 1.21.1 reference, synthetic terrain; no assets or source code distributed.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
public class EndChorusOracle {
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 static String p(jd p){return p.u()+","+p.v()+","+p.w();}
 static dtc base(int mode,jd p){
   int x=p.u(),y=p.v(),z=p.w(); 
   if(y==0)return dga.fz.o();
   if(mode==1&&y==3&&x==1&&z==0)return dga.b.o();
   if(mode==2&&y==8&&Math.floorMod(x+z,3)==0)return dga.b.o();
   if(mode==3&&y==2&&Math.abs(x)+Math.abs(z)==2)return dga.b.o();
   return dga.a.o();
 }
 static int value(dtc s,int k){
   if(k==2)return (Integer)s.c(dhd.c);
   int b=0;
   var props=List.of(dlm.g,dlm.f,dlm.b,dlm.d,dlm.e,dlm.c);
   for(int i=0;i<props.size();i++)if((Boolean)s.c(props.get(i)))b|=1<<i;
   return b;
 }
 static int kind(dtc s){return s.a(dga.ku)?1:s.a(dga.kv)?2:s.a(dga.a)?0:s.a(dga.fz)?3:s.a(dga.b)?4:-1;}
 public static void main(String[] args)throws Exception{
  init(ab.class);init(akt.class);
  try(var out=new PrintWriter(args[0])){
   for(int mode=0;mode<4;mode++)for(int radius:new int[]{2,4,8})for(long seed=0;seed<64;seed++){
    Map<String,dtc> map=new HashMap<>(); List<String> writes=new ArrayList<>();
    int scenario=mode;
    dcx level=(dcx)Proxy.newProxyInstance(dcx.class.getClassLoader(),new Class<?>[]{dcx.class},(o,m,a)->{
      if(a!=null&&a.length>=3&&a[0] instanceof jd pos&&a[1] instanceof dtc st){
       int k=kind(st);if(k!=1&&k!=2)throw new IllegalStateException("unexpected write "+k);
       map.put(p(pos),st);writes.add(p(pos)+","+k+","+value(st,k));return true;
      }
      if(a!=null&&a.length==1&&a[0] instanceof jd pos){
       dtc s=map.getOrDefault(p(pos),base(scenario,pos));
       if(m.getName().equals("a_"))return s;
       if(m.getName().equals("u"))return kind(s)==0;
      }
      if(m.isDefault())return InvocationHandler.invokeDefault(o,m,a);
      throw new UnsupportedOperationException(m.toString());});
    dhd.a(level,new jd(0,1,0),ayw.a(seed),radius);
    out.println(mode+" "+radius+" "+seed+" "+String.join(";",writes));
   }
  }
 }
}
