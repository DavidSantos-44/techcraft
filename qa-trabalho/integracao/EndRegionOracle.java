// Synthetic math oracle only. No Minecraft classes, archive, assets or data.
// Region multiplier facts corroborated by Cubiomes finders.h and Yarn
// ChunkRandom#setRegionSeed contract. The RNG implementation is JDK Random.
import java.util.Random;
public class EndRegionOracle {
    public static void main(String[] args) {
        long[] seeds={0L,1L,-1L,Long.MIN_VALUE,Long.MAX_VALUE,42L,0xdeadbeefbabeL,0x123456789abcdefL};
        int[] region={-350,-31,-1,0,1,31,350};
        int[] bound={1,2,7,9,16,4085};
        int[] salt={0,17,Integer.MAX_VALUE};
        for(long seed:seeds)for(int rx:region)for(int rz:region)for(int b:bound)for(int t:salt)for(boolean tri:new boolean[]{false,true}){
            long mixed=seed+341873128712L*rx+132897987541L*rz+t;
            Random random=new Random(mixed);
            int x=random.nextInt(b); if(tri)x=(x+random.nextInt(b))/2;
            int z=random.nextInt(b); if(tri)z=(z+random.nextInt(b))/2;
            int spacing=b+11;
            System.out.printf("%d %d %d %d %d %s %d %d%n",seed,rx,rz,b,t,tri?"T":"L",rx*spacing+x,rz*spacing+z);
        }
    }
}
