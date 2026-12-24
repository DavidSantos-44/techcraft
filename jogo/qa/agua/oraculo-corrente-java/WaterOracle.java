import java.lang.reflect.*;
import java.util.*;
public class WaterOracle {
  record P(int x,int y,int z) {}
  static P p(Object o) throws Exception {
    return new P((int)o.getClass().getMethod("u").invoke(o),(int)o.getClass().getMethod("v").invoke(o),(int)o.getClass().getMethod("w").invoke(o));
  }
  static Object air,stone,empty,source,falling,weak,thin,strong,waterBlock,lava;
  static void run(String key,Object own,Map<P,Object> fluids,Set<P> solid) throws Exception {
    var wg=Class.forName("dcc"); var bp=Class.forName("jd");
    var v=Proxy.newProxyInstance(wg.getClassLoader(),new Class[]{wg},(proxy,m,a)->{
      if(m.getName().equals("b_")) { var q=p(a[0]); return q.equals(new P(0,0,0))?own:fluids.getOrDefault(q,empty); }
      if(m.getName().equals("a_")) { var q=p(a[0]); return solid.contains(q)?stone:fluids.containsKey(q)?waterBlock:air; }
      if(m.getReturnType()==int.class) return 384;
      if(m.getReturnType()==boolean.class) return false;
      return null;
    });
    var zero=bp.getConstructor(int.class,int.class,int.class).newInstance(0,0,0);
    Object f=Class.forName("epe").getMethod("c",wg,bp).invoke(own,v,zero);
    var c=f.getClass();
    System.out.printf(Locale.ROOT,"%s %.9f %.9f %.9f%n",key,c.getField("c").getDouble(f),c.getField("d").getDouble(f),c.getField("e").getDouble(f));
  }
  public static void main(String[] args) throws Exception {
    Class.forName("ab").getMethod("a").invoke(null);
    Class.forName("akt").getMethod("a").invoke(null);
    var blocks=Class.forName("dga"); var def=Class.forName("dfy").getMethod("o");
    air=def.invoke(blocks.getField("a").get(null)); stone=def.invoke(blocks.getField("b").get(null)); waterBlock=def.invoke(blocks.getField("G").get(null));
    var fluids=Class.forName("epf");
    var w=fluids.getField("c").get(null);
    var l=fluids.getField("e").get(null);
    var flow=Class.forName("epc").getMethod("a",int.class,boolean.class);
    var src=Class.forName("epc").getMethod("a",boolean.class);
    source=src.invoke(w,false); falling=flow.invoke(w,8,true);
    strong=flow.invoke(w,7,false); weak=flow.invoke(w,4,false); thin=flow.invoke(w,1,false);
    lava=src.invoke(l,false);
    empty=air.getClass().getMethod("u").invoke(air);
    var E=new P(1,0,0); var W=new P(-1,0,0); var D=new P(1,-1,0); var S=new P(0,0,1);var U=new P(1,1,0);
    run("ar-sem-agua-abaixo",source,Map.of(),Set.of());
    run("gradiente",strong,Map.of(W,source,E,weak),Set.of());
    run("agua-abaixo-na-beira",source,Map.of(D,source),Set.of());
    run("queda-sem-parede",falling,Map.of(E,weak),Set.of());
    run("queda-junto-parede",falling,Map.of(E,weak),Set.of(S));
    run("queda-parede-acima",falling,Map.of(S,weak),Set.of(U));
    run("queda-isolada",falling,Map.of(),Set.of());
    run("ponta-rasa",thin,Map.of(W,weak),Set.of());
    run("agua-nao-flui-para-lava",source,Map.of(E,lava),Set.of());
  }
}
