// Original synthetic bytecode provenance specimens. Not Minecraft classes.
package tc.synthetic;
import java.util.Map;
import java.util.HashMap;
public final class SyntheticEvidence {
    public interface Rnd {
        float nextFloat();
        double nextDouble();
        default double triangle(double base,double spread){return base+spread*(nextDouble()-nextDouble());}
        static Rnd create(){return new Legacy(Seed.unique());}
    }
    public static class Seed { public static long unique(){return 7L;} }
    public static class Legacy implements Rnd {
        final long state; public Legacy(long s){state=s;}
        public float nextFloat(){return 0.125f;} public double nextDouble(){return 0.25;}
    }
    public interface GroupData {}
    public static class AgeGroup implements GroupData {
        final boolean shouldSpawnBaby; int group;
        public AgeGroup(boolean b){shouldSpawnBaby=b;}
        public boolean isShouldSpawnBaby(){return shouldSpawnBaby;}
        public int getGroupSize(){return group;}
        public float getBabySpawnChance(){return 0.1f;}
        public void increaseGroupSizeByOne(){group++;}
    }
    public static class Difficulty {}
    public static class Reason {}
    public static class Pos {}
    public interface Access { Rnd getRandom(); }
    public static class Level implements Access {
        final Rnd random=Rnd.create(); public Rnd getRandom(){return random;}
    }
    public static class Server extends Level {}
    public static class Key {}
    public static class Attributes {
        public static Key FOLLOW_RANGE=new Key(), MAX_HEALTH=new Key();
    }
    public static class Supplier {
        public static class Builder {
            public Builder add(Key k,double d){return this;}
            public Supplier build(){return new Supplier();}
        }
    }
    public static class Modifier {
        public enum Operation { ADD_MULTIPLIED_BASE }
        public Modifier(Object id,double v,Operation op){}
        public Tag save(){return new Tag();}
        public static Modifier load(Tag tag){return new Modifier(null,0,Operation.ADD_MULTIPLIED_BASE);}
    }
    public static class Instance {
        Modifier permanentModifiers=new Modifier(null,0,Modifier.Operation.ADD_MULTIPLIED_BASE);
        public boolean hasModifier(Object key){return false;}
        public void addPermanentModifier(Modifier m){permanentModifiers=m;}
        public Tag save(){Tag t=new Tag();t.put("mods",permanentModifiers.save());return t;}
        public void load(Tag t){addPermanentModifier(Modifier.load(t.getCompound("mods")));}
    }
    public static class ListTag {}
    public static class Tag {
        public Object put(String k,Object v){return v;}
        public void putBoolean(String k,boolean v){}
        public boolean getBoolean(String k){return false;}
        public ListTag getList(String k,int kind){return new ListTag();}
        public Tag getCompound(String k){return new Tag();}
    }
    public static class AttrMap {
        public ListTag save(){return new ListTag();}
        public void load(ListTag t){}
    }
    public static class Entity {
        public final Rnd random;
        public Entity(){random=Rnd.create();}
    }
    public static class MutableEntity { public Rnd random=Rnd.create(); }
    public static class Living extends Entity {
        final AttrMap attributes=new AttrMap();
        public AttrMap getAttributes(){return attributes;}
        public void addAdditionalSaveData(Tag t){t.put("attributes",getAttributes().save());}
        public void readAdditionalSaveData(Tag t){getAttributes().load(t.getList("attributes",10));}
    }
    public static class Mob extends Living {
        static Object RANDOM_SPAWN_BONUS_ID=new Object();
        Instance instance=new Instance(); boolean left;
        public Instance getAttribute(Key k){return instance;}
        public void setLeftHanded(boolean b){left=b;}
        public boolean isLeftHanded(){return left;}
        public GroupData finalizeSpawn(Access a,Difficulty d,Reason reason,GroupData data){
            Instance i=getAttribute(Attributes.FOLLOW_RANGE);
            if(!i.hasModifier(RANDOM_SPAWN_BONUS_ID))
                i.addPermanentModifier(new Modifier(RANDOM_SPAWN_BONUS_ID,random.triangle(0.0,0.11485000000000001),Modifier.Operation.ADD_MULTIPLIED_BASE));
            setLeftHanded(random.nextFloat()<0.05f);
            return data;
        }
        public void playAmbientSound(){}
        public static Supplier.Builder createMobAttributes(){return new Supplier.Builder().add(Attributes.FOLLOW_RANGE,16.0);}
        public void addAdditionalSaveData(Tag t){t.putBoolean("LeftHanded",isLeftHanded());}
        public void readAdditionalSaveData(Tag t){setLeftHanded(t.getBoolean("LeftHanded"));}
    }
    public static class Pathfinder extends Mob {}
    public static class Age extends Pathfinder {
        int age;
        public void setAge(int a){age=a;}
        public GroupData finalizeSpawn(Access a,Difficulty d,Reason reason,GroupData data){
            if(data==null)data=new AgeGroup(true);
            AgeGroup g=(AgeGroup)data;
            if(g.isShouldSpawnBaby()&&g.getGroupSize()>0&&random.nextFloat()<g.getBabySpawnChance())setAge(-24000);
            g.increaseGroupSizeByOne();
            return super.finalizeSpawn(a,d,reason,data);
        }
    }
    public static class Animal extends Age {
        public static Supplier.Builder createLivingAttributes(){return Mob.createMobAttributes();}
    }
    public static class Cow extends Animal {
        public static Supplier.Builder createAttributes(){return Animal.createLivingAttributes().add(Attributes.MAX_HEALTH,10.0);}
    }
    public static class ConditionalCow extends Animal {
        static boolean choice;
        public static Supplier.Builder createAttributes(){Supplier.Builder b=Animal.createLivingAttributes();if(choice)b.add(Attributes.FOLLOW_RANGE,20.0);return b;}
    }
    public static class OverrideCow extends Animal {
        public GroupData finalizeSpawn(Access a,Difficulty d,Reason r,GroupData g){return g;}
    }
    public static class EntityType {
        public static EntityType COW=new EntityType();
        public Entity create(Level l){return new Cow();}
        public Entity create(Server l,java.util.function.Consumer<Object> c,Pos pos,Reason r,boolean f,boolean g){
            Entity e=create((Level)l);
            e.random.nextFloat();
            Mob m=(Mob)e; m.finalizeSpawn(l,new Difficulty(),r,null);m.playAmbientSound();
            return e;
        }
    }
    public static class DefaultAttrs {
        static final Map<EntityType,Supplier> ROWS=new HashMap<EntityType,Supplier>();
        static{ROWS.put(EntityType.COW,Cow.createAttributes().build());}
        public static Supplier getSupplier(EntityType t){return ROWS.get(t);}
    }
    public static class BadDefaultAttrs {
        static final Map<EntityType,Supplier> ROWS=new HashMap<EntityType,Supplier>();
        static{ROWS.put(EntityType.COW,Cow.createAttributes().build());ROWS.put(EntityType.COW,new Supplier.Builder().build());}
        public static Supplier getSupplier(EntityType t){return ROWS.get(t);}
    }
    public static class TemporaryDefaultAttrs {
        static final Map<EntityType,Supplier> ROWS=new HashMap<EntityType,Supplier>();
        static{Map<EntityType,Supplier> tmp=new HashMap<EntityType,Supplier>();tmp.put(EntityType.COW,Cow.createAttributes().build());}
        public static Supplier getSupplier(EntityType t){return ROWS.get(t);}
    }
    public static class TransformedMob extends Living {
        static Object RANDOM_SPAWN_BONUS_ID=new Object();Instance instance=new Instance();boolean left;
        public Instance getAttribute(Key k){return instance;}
        public void setLeftHanded(boolean b){left=b;}public boolean isLeftHanded(){return left;}
        public static double transform(double d){return d+1;}
        public GroupData finalizeSpawn(Access a,Difficulty d,Reason reason,GroupData data){
            Instance i=getAttribute(Attributes.FOLLOW_RANGE);
            if(!i.hasModifier(RANDOM_SPAWN_BONUS_ID))
                i.addPermanentModifier(new Modifier(RANDOM_SPAWN_BONUS_ID,transform(random.triangle(0.0,0.11485000000000001)),Modifier.Operation.ADD_MULTIPLIED_BASE));
            setLeftHanded(random.nextFloat()<0.05f);return data;
        }
    }
    public static class TransformedLiving extends Entity {
        final AttrMap attributes=new AttrMap();
        public AttrMap getAttributes(){return attributes;}
        static Object transform(Object v){return v;}
        public void addAdditionalSaveData(Tag t){t.put("attributes",transform(getAttributes().save()));}
        public void readAdditionalSaveData(Tag t){getAttributes().load(t.getList("attributes",10));}
    }
    public static class TransformedInstance {
        Modifier permanentModifiers=new Modifier(null,0,Modifier.Operation.ADD_MULTIPLIED_BASE);
        public boolean hasModifier(Object k){return false;}
        public void addPermanentModifier(Modifier m){permanentModifiers=m;}
        static Object transform(Object v){return v;}
        public Tag save(){Tag t=new Tag();t.put("mods",transform(permanentModifiers.save()));return t;}
        public void load(Tag t){addPermanentModifier(Modifier.load(t.getCompound("mods")));}
    }
    public static class BadInstance {
        Modifier permanentModifiers=new Modifier(null,0,Modifier.Operation.ADD_MULTIPLIED_BASE);
        public boolean hasModifier(Object k){return false;}
        public void addPermanentModifier(Modifier m){} // no actual native owner store
        public Tag save(){Tag t=new Tag();t.put("mods",permanentModifiers.save());return t;}
        public void load(Tag t){addPermanentModifier(Modifier.load(t.getCompound("mods")));}
    }
    public static class Probe {
        public float same(Rnd a,boolean b){Rnd r;if(b)r=a;else r=a;return r.nextFloat();}
        public float mixed(Rnd a,Rnd b,boolean c){Rnd r;if(c)r=a;else r=b;return r.nextFloat();}
        public double category2(Rnd a){double v=a.nextDouble();long w=3L;return v+(double)w+a.nextDouble();}
        public float sample(Rnd a){return a.nextFloat();}
        public double sample(Rnd a,double b){return a.nextDouble()+b;}
        public void conditionalHand(Mob m,Rnd r,boolean b){boolean left;if(b)left=r.nextFloat()<0.05f;else left=true;m.setLeftHanded(left);}
        private float transformFloat(float v){return v;}
        public void transformedHand(Mob m,Rnd r){m.setLeftHanded(transformFloat(r.nextFloat())<0.05f);}
        public Runnable unsupported(){return () -> {};}
    }
}
