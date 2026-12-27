import java.security.MessageDigest;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.HexFormat;
// Independent numerical witness of documented behavior; no Minecraft
// class, asset, bytecode or installed game required.
class HorseAttributeReference {
  static double inherit(double pa,double pb,double low,double high,double x,double y,double z) {
    double a = Math.max(low, Math.min(high,pa));
    double b = Math.max(low, Math.min(high,pb));
    double span = Math.abs(a-b) + (high-low)*0.15*2.0;
    double center = (a+b)/2.0;
    double noise = (x+y+z)/3.0-0.5;
    double value = center+span*noise;
    if (value>high) return high-(value-high);
    if (value<low) return low+(low-value);
    return value;
  }
  public static void main(String[] args) throws Exception {
    double speedBase=(double)0.45f;
    double[][] limits={{15,30},{(double)0.4f,(double)1.0f},
      {(double)(float)(speedBase*0.25),(double)(float)((speedBase+0.3+0.3+0.3)*0.25)}};
    MessageDigest sha=MessageDigest.getInstance("SHA-256");
    ByteBuffer row=ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN);
    int count=0;
    for(double[] limits1:limits) for(int i=0;i<5;i++) for(int j=0;j<5;j++){
      double a=limits1[0]+(limits1[1]-limits1[0])*(i/4.0);
      double b=limits1[0]+(limits1[1]-limits1[0])*(j/4.0);
      for(int x=0;x<8;x++) for(int y=0;y<8;y++) for(int z=0;z<8;z++){
        row.clear();row.putDouble(inherit(a,b,limits1[0],limits1[1],x/8.0,y/8.0,z/8.0));
        sha.update(row.array());count++;
      }
    }
    System.out.println("JAVA_HORSE_ATTRIBUTE rows="+count+" sha="+HexFormat.of().formatHex(sha.digest()));
  }
}
