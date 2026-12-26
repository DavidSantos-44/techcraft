import java.util.*;
import java.nio.*;
import java.security.*;
class CreeperVoxelGameReference {
  record V(int x,int y,int z) {}
  public static void main(String[] args) throws Exception {
    for (int p: new int[]{3,6}) {
      Random rng=new Random(4242); var points=new TreeSet<V>(Comparator.comparingInt(V::x).thenComparingInt(V::y).thenComparingInt(V::z));
      var directions=new ArrayList<double[]>();
      for(int k=0;k<4096;k++){
        int x=k/256,y=(k/16)%16,z=k%16;
        if(x!=0&&x!=15&&y!=0&&y!=15&&z!=0&&z!=15)continue;
        double dx=2f*(x/15f)-1f,dy=2f*(y/15f)-1f,dz=2f*(z/15f)-1f;
        double length=Math.sqrt(dx*dx+dy*dy+dz*dz);
        directions.add(new double[]{dx/length*(double)0.3f,dy/length*(double)0.3f,dz/length*(double)0.3f});
      }
      for(var d:directions){
        float amount=p*(.7f+.6f*rng.nextFloat());
        double x=8.25,y=128.75,z=8.125;
        do {
          points.add(new V((int)Math.floor(x),(int)Math.floor(y),(int)Math.floor(z)));
          x+=d[0];y+=d[1];z+=d[2];amount-=.22500001f;
        } while(amount>0f);
      }
      var bytes=ByteBuffer.allocate(points.size()*12).order(ByteOrder.LITTLE_ENDIAN);
      for(var v:points)bytes.putInt(v.x()).putInt(v.y()).putInt(v.z());
      System.out.println("JAVA_VOXEL_GAME_REFERENCE power="+p+" draws="+directions.size()+" cells="+points.size()+" sha="+HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes.array())));
    }
  }
}
