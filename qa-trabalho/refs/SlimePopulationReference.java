// Standalone arithmetic reference; no Minecraft code or assets.
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.security.MessageDigest;
import java.util.HexFormat;
class SlimePopulationReference {
    public static void main(String[] args) throws Exception {
        int[] limits={0,1,5,10,15,20,70,255,65535};
        ByteBuffer b=ByteBuffer.allocate(limits.length*290*4).order(ByteOrder.LITTLE_ENDIAN);
        for (int limit:limits) for (int chunks=0;chunks<=289;chunks++) b.putInt(limit*chunks/(17*17));
        String digest=HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(b.array()));
        System.out.println("JAVA_POPULATION_INTEGER rows="+(b.position()/4)+" sha="+digest);
    }
}
