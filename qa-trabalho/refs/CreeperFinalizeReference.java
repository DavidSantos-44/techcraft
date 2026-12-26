import java.nio.*;
import java.security.*;
import java.util.*;

// Independent standard Java RNG witness for audited numeric inputs.
class CreeperFinalizeReference {
    public static void main(String[] args) throws Exception {
        MessageDigest digest=MessageDigest.getInstance("SHA-256");
        ByteBuffer row=ByteBuffer.allocate(25).order(ByteOrder.LITTLE_ENDIAN);
        int count=0,left=0;
        for(long i=0;i<8192;i++) for(boolean existing:new boolean[]{false,true}) {
            long seed=i*0x9e3779b97f4a7c15L ^ Long.MIN_VALUE;
            Random r=new Random(seed);
            float yaw=r.nextFloat()*360f;
            double delta=existing?0.03125:0.11485000000000001*(r.nextDouble()-r.nextDouble());
            double range=16.0+16.0*delta;
            boolean handed=r.nextFloat()<0.05f;
            if(handed)left++;
            row.clear();row.putFloat(yaw).putDouble(delta).putDouble(range).put((byte)(handed?1:0)).putInt(r.nextInt(997));
            digest.update(row.array());count++;
        }
        System.out.printf("JAVA_CREEPER_FINALIZE rows=%d left=%d sha=%s%n",count,left,HexFormat.of().formatHex(digest.digest()));
    }
}
