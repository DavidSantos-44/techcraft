// Numeric dry-state MOTION_BLOCKING witness; no game assets.
import java.util.*;
import java.lang.reflect.*;
public class EndCityMotionOracle{
 static void init(Class<?> c)throws Exception{for(Method m:c.getDeclaredMethods())if(m.getName().equals("a")&&m.getParameterCount()==0&&m.getReturnType()==void.class){m.setAccessible(true);m.invoke(null);return;}throw new IllegalStateException();}
 public static void main(String[] args)throws Exception{
   init(ab.class);init(akt.class);
   var hm=(dyy.a)Class.forName("dyy$a").getEnumConstants()[4];
   var names=new String[]{"air","end_stone","obsidian","end_stone_bricks","purpur_block","purpur_pillar","purpur_slab","purpur_stairs","end_rod","magenta_stained_glass","ladder","chest","brewing_stand","ender_chest","dragon_wall_head","black_banner","black_wall_banner","bedrock","end_gateway","end_portal","dragon_egg"};
   var blocks=List.of(dga.a,dga.fz,dga.co,dga.kz,dga.kw,dga.kx,dga.jQ,dga.ky,dga.kt,dga.ek,dga.cO,dga.cv,dga.fs,dga.fG,dga.gP,dga.iY,dga.jo,dga.F,dga.kF,dga.fx,dga.fA);
   for(int i=0;i<names.length;i++){
     int n=0,yes=0;
     for(var s:blocks.get(i).l().a()){
       if(s.toString().contains("waterlogged=true"))continue;
       n++;if(hm.e().test(s))yes++;
     }
     System.out.println(names[i]+" "+n+" "+yes);
   }
 }
}
