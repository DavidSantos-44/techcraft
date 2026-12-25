// Evidence-only oracle over the official Java 1.21.1 classes. No server
// startup, real world, template blocks or recording is included.
import java.util.*;
import java.lang.reflect.*;
import java.io.*;
import sun.misc.Unsafe;
public class EndGatewayOracle {
 static Unsafe unsafe;
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 static boolean empty(int mode,int x,int z){return switch(mode){case 0->true;case 1->false;case 2->Math.floorMod(x+z,3)!=0;case 3->Math.floorMod(x*31+z*17,11)<7;case 4->x*x+z*z<64*64;default->x*x+z*z>=64*64;};}
 static dtc state(int mode,jd p){
  int x=p.u(),y=p.v(),z=p.w();
  if(mode==0)return dga.a.o();
  int top=mode==1?60:mode==5?10:mode==6?30:40+Math.floorMod(x*19+z*7+mode*13,47);
  if(y==top&&mode>=3&&Math.floorMod(x*5+z*9,5)==0)return dga.F.o();
  return y==top||y==top-1||mode==4&&y==top+2?dga.fz.o():dga.a.o();
 }
 static class FakeChunk extends dvi{
  FakeChunk(){super(null,null);}
  int x,z,mode;
  @Override public dcd f(){return new dcd(x,z);}
  @Override public int a(){return empty(mode,x,z)?-1:7;}
  @Override public int b(){return mode==0||mode==5?0:mode==6?16:112;}
  @Override public int I_(){return 0;}
  @Override public int J_(){return 256;}
  @Override public dtc a_(jd p){return state(mode,p);}
 }
 static FakeChunk chunk(int mode,int x,int z){try{var c=(FakeChunk)unsafe.allocateInstance(FakeChunk.class);c.mode=mode;c.x=x;c.z=z;return c;}catch(Exception e){throw new RuntimeException(e);}}
 static class FakeLevel extends aqu{
  FakeLevel(){super(null,null,null,null,null,null,null,false,0,null,false,null);}
  int mode;List<String> probes;
  @Override public dvi d(int x,int z){probes.add(x+","+z);return chunk(mode,x,z);}
  @Override public int I_(){return 0;}
  @Override public int J_(){return 256;}
  @Override public dtc a_(jd p){return state(mode,p);}
 }
 static String pos(jd p){return p==null?"none":p.u()+" "+p.v()+" "+p.w();}
 public static void main(String[] args)throws Exception{
  init(ab.class);init(akt.class);
  Field f=Unsafe.class.getDeclaredField("theUnsafe");f.setAccessible(true);unsafe=(Unsafe)f.get(null);
  var shuffle=dxb.class.getDeclaredMethod("a",long.class);shuffle.setAccessible(true);
  var tentative=dry.class.getDeclaredMethod("c",aqu.class,jd.class);tentative.setAccessible(true);
  var tallest=dry.class.getDeclaredMethod("a",dcc.class,jd.class,int.class,boolean.class);tallest.setAccessible(true);
  var spawn=dry.class.getDeclaredMethod("a",dvi.class);spawn.setAccessible(true);
  try(var out=new PrintWriter(args[0])){
   for(long seed:new long[]{0,1,42,-1,Long.MIN_VALUE,Long.MAX_VALUE,0x123456789abcdefL}){
    List<Integer> order=(List<Integer>)shuffle.invoke(null,seed);Collections.reverse(order);
    out.println("R "+Long.toUnsignedString(seed)+" "+String.join(" ",order.stream().map(Object::toString).toList()));
   }
   for(int index=0;index<20;index++){
    double theta=2.0*(-Math.PI+(Math.PI/20.0)*index);
    int x=ayo.a(96.0*Math.cos(theta)),z=ayo.a(96.0*Math.sin(theta));jd origin=new jd(x,75,z);
    out.println("G "+index+" "+pos(origin));
    for(int mode=0;mode<6;mode++){
     var world=(FakeLevel)unsafe.allocateInstance(FakeLevel.class);world.mode=mode;world.probes=new ArrayList<>();
     exc p=(exc)tentative.invoke(null,world,origin);
     out.println("T "+index+" "+mode+" "+Long.toUnsignedString(Double.doubleToRawLongBits(p.c))+" "+Long.toUnsignedString(Double.doubleToRawLongBits(p.e))+" "+String.join(";",world.probes));
    }
   }
   for(int mode=0;mode<7;mode++)for(int x:new int[]{-65,-1,0,37,96})for(int z:new int[]{-67,0,63}){
    var world=(FakeLevel)unsafe.allocateInstance(FakeLevel.class);world.mode=mode;
    var p=new jd(x,75,z);
    for(boolean include:new boolean[]{false,true}){var r=(jd)tallest.invoke(null,world,p,include?16:5,include);out.println("H "+mode+" "+x+" "+z+" "+(include?1:0)+" "+pos(r));}
    var q=(jd)spawn.invoke(null,chunk(mode,x,z));out.println("S "+mode+" "+x+" "+z+" "+pos(q));
   }
   {
    jd center=new jd(12,75,-9);var cells=new ArrayList<String>();
    dds proxy=(dds)Proxy.newProxyInstance(dds.class.getClassLoader(),new Class<?>[]{dds.class},(o,m,a)->{
      if(a!=null&&a.length>=3&&a[0] instanceof jd p&&a[1] instanceof dtc st){
       int id=st.a(dga.kF)?2:st.a(dga.F)?1:st.a(dga.a)?0:-1;if(id<0)throw new IllegalStateException();
       cells.add((p.u()-12)+","+(p.v()-75)+","+(p.w()+9)+","+id);return true;
      }
      if(m.getName().equals("c_"))return null;throw new UnsupportedOperationException(m.toString());});
    if(!new eca(eeh.a).a(new ecg<>(Optional.empty(),proxy,null,ayw.a(0L),center,eeh.a())))throw new IllegalStateException();
    out.println("F "+String.join(";",cells));
   }
   for(int x:new int[]{-1024,-1,0,1024})for(int z:new int[]{-1024,0,1024}){
    jd center=new jd(x,75,z);var cells=new ArrayList<String>();
    dds proxy=(dds)Proxy.newProxyInstance(dds.class.getClassLoader(),new Class<?>[]{dds.class},(o,m,a)->{
      if(a!=null&&a.length>=3&&a[0] instanceof jd p&&a[1] instanceof dtc st){if(st.a(dga.fz))cells.add((p.u()-x)+","+(p.v()-75)+","+(p.w()-z));return true;}
      throw new UnsupportedOperationException(m.toString());});
    boolean result=new ecb(eep.a).a(new ecg<>(Optional.empty(),proxy,null,ayw.a(center.a()),center,eep.b));if(!result)throw new IllegalStateException();
    out.println("I "+x+" "+z+" "+String.join(";",cells));
   }
  }
 }
}
