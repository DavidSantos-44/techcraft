// Direct official numeric block-to-noise-biome coordinate witness; no reference assets.
import java.io.*;
public class EndBiomeZoomOracle {
 public static void main(String[] args)throws Exception{
  try(var out=new PrintWriter(args[0])){
   for(long seed:new long[]{0,1,42,20261225,-1,Long.MIN_VALUE,Long.MAX_VALUE,0x123456789abcdefL}){
    long zoom=ddy.a(seed);int[] got=new int[3];
    var m=new ddy((x,y,z)->{got[0]=x;got[1]=y;got[2]=z;return null;},zoom);
    out.println("S "+Long.toUnsignedString(seed)+" "+Long.toUnsignedString(zoom));
    for(int x:new int[]{-1000000,-1025,-65,-17,-4,-2,-1,0,1,2,3,4,15,16,31,63,1024,999999})
    for(int y:new int[]{0,1,2,3,16,63,64,95,127,250})
    for(int z:new int[]{-1025,-16,-3,0,1,2,3,15,64,1025}){
      m.a(new jd(x,y,z));
      out.println(x+" "+y+" "+z+" "+got[0]+" "+got[1]+" "+got[2]);
    }
   }
  }
 }
}
