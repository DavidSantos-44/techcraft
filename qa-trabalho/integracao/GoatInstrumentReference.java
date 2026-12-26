import java.util.UUID;
import java.util.Random;
import java.nio.file.Files;
import java.nio.file.Path;
public class GoatInstrumentReference {
    public static void main(String[] args) throws Exception {
        byte[] out = new byte[8192];
        for (long i=0;i<4096;i++) {
            long most=i*0x9e3779b97f4a7c15L ^ 0xfedcba9876543210L;
            long least=Long.rotateLeft(i,13) ^ i*0xbf58476d1ce4e5b9L ^ 0x0123456789abcdefL;
            int hash=new UUID(most,least).hashCode();
            out[(int)i*2]=(byte)new Random((long)hash).nextInt(4);
            out[(int)i*2+1]=(byte)(4+new Random((long)hash).nextInt(4));
        }
        Files.write(Path.of(args[0]),out);
    }
}
