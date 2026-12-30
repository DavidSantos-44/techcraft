// Original synthetic-only classfile specimens. Arbitrary numbers are not game facts.
package tc.synthetic.spider;
public final class SyntheticSpiderEvidence {
    public interface Rnd { int nextInt(int n); float nextFloat(); }
    public interface Access { Rnd getRandom(); }
    public static class Difficulty {}
    public static class Reason {}
    public static class Pos {}
    public interface Data {}
    public static class Effect {}
    public static class Entity { public boolean startRiding(Entity target){return true;} }
    public static class Living extends Entity { public boolean addEffect(Effect e){return true;} }
    public static class Mob extends Living { public Data finalizeSpawn(Access l,Difficulty d,Reason r,Data group){return group;} }
    public static class Pathfinder extends Mob {}
    public static class Monster extends Pathfinder {
        public static boolean check(Types t,Access l,Reason r,Pos p,Rnd random){return true;}
        public static boolean wrong(Types t,Access l,Reason r,Pos p,Rnd random,int extra){return false;}
    }
    public static class Skeleton extends Monster {}
    public static class Group implements Data {
        public Group(){}
        public void setRandomEffect(Rnd random){random.nextInt(11);}
    }
    public static class Spider extends Monster {
        @Override public Data finalizeSpawn(Access l,Difficulty d,Reason r,Data group){
            super.finalizeSpawn(l,d,r,group);
            Rnd random=l.getRandom();
            if(random.nextInt(7)==0){Entity e=Types.SKELETON.create();e.startRiding(this);}
            if(group==null){Group g=new Group();if(random.nextFloat()<0.25f){g.setRandomEffect(random);}addEffect(new Effect());return g;}
            return group;
        }
    }
    public static class SpiderTransformed extends Monster {
        @Override public Data finalizeSpawn(Access l,Difficulty d,Reason r,Data group){
            super.finalizeSpawn(l,d,r,group);Rnd random=l.getRandom();
            if(random.nextInt(7)+1==1){Entity e=Types.SKELETON.create();e.startRiding(this);}
            if(group==null){Group g=new Group();if(random.nextFloat()*2f<0.25f)g.setRandomEffect(random);return g;}
            return group;
        }
    }
    public static class SpiderDuplicate extends Monster {
        @Override public Data finalizeSpawn(Access l,Difficulty d,Reason r,Data group){
            super.finalizeSpawn(l,d,r,group);Rnd random=l.getRandom();
            if(random.nextInt(7)==0&&random.nextInt(7)==0){Entity e=Types.SKELETON.create();e.startRiding(this);}
            return group;
        }
    }
    public enum Category { MONSTER, OTHER }
    public interface Factory { Entity make(); }
    public static class Types {
        public static class Builder {
            public static Builder of(Factory f,Category c){return new Builder();}
            public Builder sized(float w,float h){return this;}
            public Builder flag(){return this;}
        }
        private static Types register(String name,Builder b){return new Types();}
        public static final Types SPIDER=register("spider_fixture",Builder.of(Spider::new,Category.MONSTER).sized(1.25f,0.75f).flag());
        public static final Types SKELETON=register("skeleton_fixture",Builder.of(Skeleton::new,Category.MONSTER).sized(0.5f,1.5f));
        public static final Types OTHER=register("other_fixture",Builder.of(Entity::new,Category.OTHER).sized(0.5f,0.5f));
        public Entity create(){return new Entity();}
    }
    public static class TypesDuplicateSize {
        public static class Builder {
            public static Builder of(Factory f,Category c){return new Builder();}
            public Builder sized(float w,float h){return this;}
        }
        private static TypesDuplicateSize register(String name,Builder b){return new TypesDuplicateSize();}
        public static final TypesDuplicateSize SPIDER=register("spider_fixture",Builder.of(Spider::new,Category.MONSTER).sized(1.25f,0.75f).sized(2f,1f));
        public static final TypesDuplicateSize SKELETON=register("other_fixture",Builder.of(Entity::new,Category.OTHER).sized(1f,1f));
    }
    public static class TypesWrongWrite {
        public static class Builder {
            public static Builder of(Factory f,Category c){return new Builder();}
            public Builder sized(float w,float h){return this;}
        }
        private static TypesWrongWrite register(String name,Builder b){return new TypesWrongWrite();}
        public static final TypesWrongWrite SKELETON=register("other_fixture",Builder.of(Entity::new,Category.OTHER).sized(1f,1f));
        public static final TypesWrongWrite SPIDER=SKELETON;
    }
    public static class TypesConditionalSize {
        public static class Builder {
            public static Builder of(Factory f,Category c){return new Builder();}
            public Builder sized(float w,float h){return this;}
        }
        private static TypesConditionalSize register(String name,Builder b){return new TypesConditionalSize();}
        public static final TypesConditionalSize SPIDER;
        static {Builder b=Builder.of(Spider::new,Category.MONSTER);if(System.nanoTime()>0)b=b.sized(1.25f,0.75f);SPIDER=register("spider_fixture",b);}
    }
    public static class Placement {}
    public static class PlacementTypes { public static final Placement ON_GROUND=new Placement(); }
    public enum Height { MOTION_BLOCKING_NO_LEAVES, OTHER }
    public interface Pred { boolean test(Types t,Access l,Reason r,Pos p,Rnd random); }
    public static class Placements {
        private static void register(Types t,Placement p,Height h,Pred pred){}
        private static boolean descriptorProbe(Types t,Access a,Reason r,Pos p,Rnd n){return Monster.wrong(t,a,r,p,n,0);}
        static {register(Types.SPIDER,PlacementTypes.ON_GROUND,Height.MOTION_BLOCKING_NO_LEAVES,Monster::check);
            register(Types.OTHER,PlacementTypes.ON_GROUND,Height.OTHER,Monster::check);}
    }
    public static class PlacementDuplicate {
        private static void register(Types t,Placement p,Height h,Pred pred){}
        static {register(Types.SPIDER,PlacementTypes.ON_GROUND,Height.MOTION_BLOCKING_NO_LEAVES,Monster::check);
            register(Types.SPIDER,PlacementTypes.ON_GROUND,Height.OTHER,Monster::check);}
    }
    public static class PlacementConditional {
        private static void register(Types t,Placement p,Height h,Pred pred){}
        static {if(System.nanoTime()>0)register(Types.SPIDER,PlacementTypes.ON_GROUND,Height.MOTION_BLOCKING_NO_LEAVES,Monster::check);}
    }
    public static class PlacementUnknown {
        private static void register(Types t,Placement p,Height h,Pred pred){}
        private static Types select(){return Types.SPIDER;}
        static {register(select(),PlacementTypes.ON_GROUND,Height.MOTION_BLOCKING_NO_LEAVES,Monster::check);}
    }
    public static class PlacementCaptured {
        private static void register(Types t,Placement p,Height h,Pred pred){}
        static {final long n=System.nanoTime();register(Types.SPIDER,PlacementTypes.ON_GROUND,Height.MOTION_BLOCKING_NO_LEAVES,(a,b,c,d,e)->n>0&&Monster.check(a,b,c,d,e));}
    }
    public static class PlacementAlternate {
        private static void register(Types t,Placement p,Height h,Pred pred){}
        static {register(Types.SPIDER,PlacementTypes.ON_GROUND,Height.MOTION_BLOCKING_NO_LEAVES,(Pred & java.io.Serializable)Monster::check);}
    }
    public static class PlacementWrapper {
        private static void register(Types t,Placement p,Height h,Pred pred){}
        static {register(Types.SPIDER,PlacementTypes.ON_GROUND,Height.MOTION_BLOCKING_NO_LEAVES,(a,b,c,d,e)->Monster.check(a,b,c,d,e));}
    }
}
