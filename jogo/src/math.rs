//! Vetores mínimos, sem dependência externa. Convenção igual à do Minecraft:
//! X para leste, Y para cima, Z para sul. Um bloco ocupa [x, x+1) em cada eixo.

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
    pub fn normalized(self) -> Self {
        let l = self.length();
        if l > 0.0 {
            self * (1.0 / l)
        } else {
            Self::ZERO
        }
    }
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    /// Coordenada do bloco que contém este ponto.
    pub fn block_pos(self) -> IVec3 {
        IVec3::new(
            self.x.floor() as i32,
            self.y.floor() as i32,
            self.z.floor() as i32,
        )
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IVec3 {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl IVec3 {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

impl Add for IVec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

/// Caixa alinhada aos eixos, usada na colisão do jogador.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn intersects(self, o: Aabb) -> bool {
        self.min.x < o.max.x
            && self.max.x > o.min.x
            && self.min.y < o.max.y
            && self.max.y > o.min.y
            && self.min.z < o.max.z
            && self.max.z > o.min.z
    }
    /// AABB de um bloco unitário na posição dada.
    pub fn block(p: IVec3) -> Self {
        Self {
            min: Vec3::new(p.x as f32, p.y as f32, p.z as f32),
            max: Vec3::new(p.x as f32 + 1.0, p.y as f32 + 1.0, p.z as f32 + 1.0),
        }
    }
}

/// Matriz 4×4 column-major (convenção do wgpu/WebGPU, clip Z em 0..1).
pub type Mat4 = [[f32; 4]; 4];

pub fn mat_mul(a: Mat4, b: Mat4) -> Mat4 {
    let mut out = [[0.0; 4]; 4];
    for col in 0..4 {
        for row in 0..4 {
            out[col][row] = (0..4).map(|k| a[k][row] * b[col][k]).sum();
        }
    }
    out
}

pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y / 2.0).tan();
    [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far / (near - far), -1.0],
        [0.0, 0.0, near * far / (near - far), 0.0],
    ]
}

/// View a partir do olho e da direção de olhar (yaw/pitch já resolvidos
/// por quem chama em `forward`).
pub fn view_matrix(eye: Vec3, forward: Vec3) -> Mat4 {
    let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalized();
    let up = right.cross(forward);
    [
        [right.x, up.x, -forward.x, 0.0],
        [right.y, up.y, -forward.y, 0.0],
        [right.z, up.z, -forward.z, 0.0],
        [-right.dot(eye), -up.dot(eye), forward.dot(eye), 1.0],
    ]
}

/// Frustum da câmera: 6 planos extraídos da matriz view-projection.
/// Serve para **não desenhar chunk fora do campo de visão** — com raio 6
/// são 169 chunks ativos e tipicamente menos da metade na tela; cada um
/// pulado é draw call e vértice que a GTX 1650 não processa.
#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    // Plano: normal (a,b,c) + d; ponto dentro se a·x + b·y + c·z + d >= 0.
    planes: [[f32; 4]; 6],
}

impl Frustum {
    pub fn from_view_proj(m: Mat4) -> Self {
        // Linhas da matriz (column-major: linha r = [m[0][r], m[1][r], ...]).
        let row = |r: usize| [m[0][r], m[1][r], m[2][r], m[3][r]];
        let (r0, r1, r2, r3) = (row(0), row(1), row(2), row(3));
        let add = |a: [f32; 4], b: [f32; 4]| [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]];
        let sub = |a: [f32; 4], b: [f32; 4]| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
        // Clip wgpu: -w <= x,y <= w e 0 <= z <= w.
        let mut planes = [
            add(r3, r0), // esquerda
            sub(r3, r0), // direita
            add(r3, r1), // baixo
            sub(r3, r1), // cima
            r2,          // perto (z >= 0)
            sub(r3, r2), // longe
        ];
        for p in &mut planes {
            let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            if len > 0.0 {
                for v in p.iter_mut() {
                    *v /= len;
                }
            }
        }
        Self { planes }
    }

    /// A caixa intersecta o frustum? Teste conservador pelo vértice mais
    /// favorável de cada plano: nunca descarta o que está visível, só
    /// pode deixar passar algo fora (barato e seguro).
    pub fn intersects_aabb(&self, aabb: Aabb) -> bool {
        Self::inside_planes(aabb, &self.planes)
    }

    /// Somente os quatro planos laterais. A distância e o recorte de
    /// profundidade continuam sempre com a GPU neste caminho.
    pub fn intersects_sides(&self, aabb: Aabb) -> bool {
        Self::inside_planes(aabb, &self.planes[..4])
    }

    fn inside_planes(aabb: Aabb, planes: &[[f32; 4]]) -> bool {
        for p in planes {
            let px = if p[0] >= 0.0 { aabb.max.x } else { aabb.min.x };
            let py = if p[1] >= 0.0 { aabb.max.y } else { aabb.min.y };
            let pz = if p[2] >= 0.0 { aabb.max.z } else { aabb.min.z };
            if p[0] * px + p[1] * py + p[2] * pz + p[3] < 0.0 {
                return false;
            }
        }
        true
    }
}

/// Projeção ortográfica (clip wgpu: Z em 0..1), para o shadow map do sol.
pub fn orthographic(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Mat4 {
    [
        [2.0 / (right - left), 0.0, 0.0, 0.0],
        [0.0, 2.0 / (top - bottom), 0.0, 0.0],
        [0.0, 0.0, 1.0 / (near - far), 0.0],
        [
            -(right + left) / (right - left),
            -(top + bottom) / (top - bottom),
            near / (near - far),
            1.0,
        ],
    ]
}

/// Aplica a matriz a um ponto (w=1), devolvendo clip xyzw.
pub fn transform_point(m: Mat4, p: Vec3) -> [f32; 4] {
    let mut out = [0.0; 4];
    for row in 0..4 {
        out[row] = m[0][row] * p.x + m[1][row] * p.y + m[2][row] * p.z + m[3][row];
    }
    out
}

/// Matriz view-projection da luz do sol para o shadow map: ortográfica,
/// centrada no jogador, cobrindo `radius` blocos para cada lado.
/// `texel_world` é o tamanho de um texel do shadow map em blocos; o
/// centro é encaixado nessa grade para a sombra não tremer (shimmer)
/// quando o jogador anda devagar.
pub fn light_space_matrix(center: Vec3, sun_dir: Vec3, radius: f32, texel_world: f32) -> Mat4 {
    let sun_dir = sun_dir.normalized();
    let distance = radius * 2.0 + 64.0;
    // Olho ancorado na origem (não no centro): é isso que permite
    // encaixar o centro na grade de texels do espaço da luz — com o
    // olho no centro, o centro sempre cai no zero e nada encaixa.
    let eye = sun_dir * distance;
    let mut view = view_matrix(eye, sun_dir * -1.0);
    let c = transform_point(view, center);
    if texel_world > 0.0 {
        let snapped_x = (c[0] / texel_world).floor() * texel_world;
        let snapped_y = (c[1] / texel_world).floor() * texel_world;
        // Centro cai no resíduo [0, texel): a câmera da luz anda em
        // passos de texel inteiros conforme o jogador se move.
        view[3][0] -= snapped_x;
        view[3][1] -= snapped_y;
    }
    // Profundidade centrada: o centro fica a `distance` do olho no
    // espaço da luz, independente de quão longe da origem ele está.
    view[3][2] += -distance - c[2];
    let proj = orthographic(-radius, radius, -radius, radius, 1.0, distance * 2.0);
    mat_mul(proj, view)
}
