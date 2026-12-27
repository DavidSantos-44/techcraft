// Independent standard Java library witness. No game binary/source.
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.security.MessageDigest;
import java.util.HexFormat;
import java.util.Random;
import java.util.Arrays;
class SlimeSizeReference {
    public static void main(String[] args) throws Exception {
        float[] diffs={0f,1.5f,2f,2.5f,3f,4f,6.75f};
        ByteBuffer b=ByteBuffer.allocate(64*diffs.length*128*5).order(ByteOrder.LITTLE_ENDIAN);
        int[] counts=new int[3];
        for(long j=0;j<64;j++)for(float d:diffs){
            Random r=new Random(0x9e3779b97f4a7c15L*j);
            float special=Math.max(0f,Math.min(1f,(d-2f)/2f));
            for(int k=0;k<128;k++){
                int exp=r.nextInt(3);
                if(exp<2 && r.nextFloat()<0.5f*special)exp++;
                counts[exp]++;b.put((byte)(1<<exp));b.putInt(r.nextInt()>>>1);
            }
        }
        System.out.println("JAVA_SLIME_SIZE rows="+(b.position()/5)+" counts="+Arrays.toString(counts)+" sha="+HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(b.array())));
    }
}
