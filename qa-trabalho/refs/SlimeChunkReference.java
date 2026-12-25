import java.util.Random;
import java.security.MessageDigest;
public class SlimeChunkReference {
  public static boolean reference(long seed, int x, int z) {
    long mixed=(seed+(long)(x*x*4987142)+(long)(x*5947611)+(long)(z*z)*4392871L+(long)(z*389711))^987234911L;
    return new Random(mixed).nextInt(10)==0;
  }
  public static void main(String[] args)throws Exception{
    MessageDigest digest=MessageDigest.getInstance("SHA-256");int hits=0,count=0;
    for(int j=0;j<64;j++){long seed=0x9e3779b97f4a7c15L*j;
      for(int z=-32;z<32;z++)for(int x=-32;x<32;x++){boolean b=reference(seed,x,z);digest.update((byte)(b?1:0));if(b)hits++;count++;}}
    int[] edges={Integer.MIN_VALUE,Integer.MAX_VALUE,-1875000,1875000,-46341,46341,-1,0,1};
    for(long seed:new long[]{Long.MIN_VALUE,Long.MAX_VALUE,-1,0,1})for(int z:edges)for(int x:edges){boolean b=reference(seed,x,z);digest.update((byte)(b?1:0));if(b)hits++;count++;}
    System.out.printf("JAVA_RANDOM_SLIME_EXPRESSION count=%d hits=%d sha=%s%n",count,hits,java.util.HexFormat.of().formatHex(digest.digest()));
  }
}
