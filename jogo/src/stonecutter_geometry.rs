//! Geometry/placement contract for the private stonecutter QA station.
//! No global IDs, saved state, model bytes or world registration.
use crate::math::{Aabb, Vec3};

/// Cardinals in the existing TechCraft axis convention (not disk IDs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing { North, South, East, West }

impl Facing {
    /// Java Direction.fromYRot, using the original degree convention.
    /// Reject nonfinite/out-of-i32-domain inputs, not silently clamp.
    pub fn from_java_yaw(yaw: f32) -> Option<Self> {
        if !yaw.is_finite() { return None; }
        let i = (f64::from(yaw) / 90.0 + 0.5).floor();
        if i < i32::MIN as f64 || i > i32::MAX as f64 { return None; }
        Some(match (i as i32) & 3 {
            0 => Self::South, 1 => Self::West, 2 => Self::North, _ => Self::East,
        })
    }
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South, Self::South => Self::North,
            Self::East => Self::West, Self::West => Self::East,
        }
    }
    /// Y rotation in Java's blockstate model dispatch. The model itself
    /// must be loaded locally; the solid shape is not its blade mesh.
    pub const fn model_y_degrees(self) -> u16 {
        match self { Self::North => 0, Self::East => 90, Self::South => 180, Self::West => 270 }
    }
    pub const fn rotate_cw(self) -> Self {
        match self { Self::North => Self::East, Self::East => Self::South,
            Self::South => Self::West, Self::West => Self::North }
    }
    pub const fn mirror_left_right(self) -> Self {
        match self { Self::North => Self::South, Self::South => Self::North, other => other }
    }
    pub const fn mirror_front_back(self) -> Self {
        match self { Self::East => Self::West, Self::West => Self::East, other => other }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State { pub facing: Facing }
impl Default for State {
    fn default() -> Self { Self { facing: Facing::North } }
}
impl State {
    /// Context's horizontal direction, irrespective of clicked face/pitch.
    /// A playerless UseOnContext specifically defaults to north.
    pub const fn placed_by(context_horizontal: Option<Facing>) -> Self {
        let direction = match context_horizontal { Some(d) => d, None => Facing::North };
        Self { facing: direction.opposite() }
    }
    /// Vanilla outline and collision are independent of model orientation.
    pub const fn shape_boxes(self) -> [([f32; 3], [f32; 3]); 1] {
        [([0., 0., 0.], [1., 9. / 16., 1.])]
    }
    pub fn collision_at(self, origin: Vec3) -> Aabb {
        let [(min, max)] = self.shape_boxes();
        Aabb { min: origin + Vec3::new(min[0], min[1], min[2]),
            max: origin + Vec3::new(max[0], max[1], max[2]) }
    }
    pub const fn use_shape_for_light_occlusion(self) -> bool { true }
    pub const fn is_pathfindable(self) -> bool { false }
}

#[test]
fn stonecutter_geometry_java_horizontal_and_shape() {
    use Facing::*;
    assert_eq!(State::default().facing, North);
    assert_eq!(State::placed_by(None).facing, South);
    let mut count = 0;
    for (context, placed, model, cw) in [
        (North, South, 180, West), (South, North, 0, East),
        (East, West, 270, North), (West, East, 90, South),
    ] {
        let state = State::placed_by(Some(context));
        assert_eq!(state.facing, placed);
        assert_eq!(placed.model_y_degrees(), model);
        assert_eq!(placed.rotate_cw(), cw);
        assert_eq!(placed.rotate_cw().rotate_cw().rotate_cw().rotate_cw(), placed);
        assert_eq!(placed.mirror_left_right().mirror_left_right(), placed);
        assert_eq!(placed.mirror_front_back().mirror_front_back(), placed);
        assert_eq!(placed.mirror_left_right(), match placed { North => South, South => North, d => d });
        assert_eq!(placed.mirror_front_back(), match placed { East => West, West => East, d => d });
        assert_eq!(state.shape_boxes(), [([0.;3], [1., 0.5625, 1.])]);
        assert!(state.use_shape_for_light_occlusion());
        assert!(!state.is_pathfindable());
        let o = Vec3::new(-7., 42., 13.);
        let b = state.collision_at(o);
        assert_eq!(b.min, o);
        assert_eq!(b.max, Vec3::new(-6., 42.5625, 14.));
        let probe = |y0, y1| Aabb { min: Vec3::new(-6.75, y0, 13.25), max: Vec3::new(-6.25, y1, 13.75) };
        assert!(b.intersects(probe(42.5, 42.625)));
        assert!(!b.intersects(probe(42.5625, 42.75))); // blade is not collision
        assert!(!b.intersects(probe(42.75, 42.875)));
        count += 1;
    }
    let yaws = [
        (0.,South),(44.999,South),(45.,West),(89.999,West),(134.999,West),
        (135.,North),(180.,North),(224.999,North),(225.,East),(314.999,East),
        (315.,South),(360.,South),(-45.,South),(-45.001,East),(-135.,East),
        (-135.001,North),(-225.,North),(-225.001,West),(-315.,West),(-360.,South)
    ];
    for (yaw, expected) in yaws {
        assert_eq!(Facing::from_java_yaw(yaw), Some(expected), "yaw={yaw}");
        assert_eq!(State::placed_by(Facing::from_java_yaw(yaw)).facing, expected.opposite());
    }
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, -f32::MAX] {
        assert_eq!(Facing::from_java_yaw(bad), None);
    }
    println!("STONECUTTER_GEOMETRY_OK cardinals={count} yaws={} rejected=5 height16=9 rotate_mirror=4 blade_collision=0 north_default=1 no_registry=1 no_save=1", yaws.len());
}
