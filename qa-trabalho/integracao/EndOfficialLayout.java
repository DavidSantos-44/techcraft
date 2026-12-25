// Evidence-only: run with an authorized 1.21.1 dedicated reference classpath. Synthetic dimensions; no server is started and no game assets or reference code are embedded.
import java.util.*;
import java.io.*;
import java.lang.reflect.*;
import sun.misc.Unsafe;
public class EndOfficialLayout {
  static void noargVoid(Class<?> c,String n)throws Exception {
    for(Method m:c.getDeclaredMethods())if(m.getName().equals(n)&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}
    throw new IllegalStateException(c.getName()+n);
  }
  public static void main(String[] args)throws Exception{
    noargVoid(ab.class,"a"); noargVoid(akt.class,"a");
    Field unsafeField=Unsafe.class.getDeclaredField("theUnsafe");unsafeField.setAccessible(true);
    Unsafe unsafe=(Unsafe)unsafeField.get(null);
    enu manager=(enu)unsafe.allocateInstance(enu.class);
    Field cache=enu.class.getDeclaredField("f");cache.setAccessible(true);
    Map<akr,Optional<ent>> templates=new HashMap<>();cache.set(manager,templates);
    String[] names={"base_floor","base_roof","bridge_end","bridge_gentle_stairs","bridge_piece","bridge_steep_stairs","fat_tower_base","fat_tower_middle","fat_tower_top","second_floor_1","second_floor_2","second_roof","ship","third_floor_1","third_floor_2","third_roof","tower_base","tower_floor","tower_piece","tower_top"};
    int[][] size={{10,4,10},{12,2,12},{5,6,2},{5,7,8},{5,6,4},{5,7,4},{13,4,13},{13,8,13},{17,6,17},{12,8,12},{12,8,12},{14,2,14},{13,24,29},{14,8,14},{14,8,14},{16,2,16},{7,7,7},{7,4,7},{7,4,7},{9,5,9}};
    Field sz=ent.class.getDeclaredField("n");sz.setAccessible(true);
    for(int i=0;i<names.length;i++){
      ent t=new ent();sz.set(t,new kh(size[i][0],size[i][1],size[i][2]));
      templates.put(akr.a("minecraft","end_city/"+names[i]),Optional.of(t));
    }
    Field name=ekb.class.getDeclaredField("a");name.setAccessible(true);
    long[] seeds={0,1,42,123456,-1L,0x123456789abcdefL,Long.MIN_VALUE,Long.MAX_VALUE,7,81,20261225L,-1000L,123456789L,-123456789L,0x100000000000L,0xabcd1234L};
    int[][] coords={{0,0},{-1,-1},{-97,121},{470,-25},{-1280,-92},{610,210},{-887,828},{100,100},{-62000,62000},{17500,-30000},{-1200,4100},{31,-31},{333,333},{-10,60},{4242,-4242},{9,-7}};
    try(PrintWriter out=new PrintWriter(args[0])) {
      for(long seed:seeds)for(int[] c:coords){
        dzx rng=new dzx(new dyz(seed));rng.c(seed,c[0],c[1]);
        dmm rotation=dmm.a(rng);List<ejv> pieces=new ArrayList<>();
        elo.a(manager,new jd(c[0]*16+8,0,c[1]*16+8),rotation,pieces,rng);
        out.printf("S %s %d %d %d%n",Long.toUnsignedString(seed),c[0],c[1],pieces.size());
        for(ejv piece:pieces){
          ekb t=(ekb)piece; jd pos=t.d();ejj box=t.f();
          boolean air=t.e().i().contains(emu.b);
          String id=(String)name.get(t);id=id.substring(id.lastIndexOf('/')+1);
          out.printf("P %s %d %d %d %d %d %d %d %d %d %d %d%n",id,t.a().ordinal(),pos.u(),pos.v(),pos.w(),box.h(),box.i(),box.j(),box.k(),box.l(),box.m(),air?1:0);
        }
      }
    }
  }
}
