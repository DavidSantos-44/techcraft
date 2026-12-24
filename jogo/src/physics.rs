//! Física do jogador: AABB de 0,6×1,8 (igual ao Minecraft), gravidade,
//! pulo e colisão resolvida eixo a eixo (desliza na parede em vez de travar).

use crate::block::{fluid_info, FluidKind};
use crate::math::{Aabb, IVec3, Vec3};
use crate::world::World;

pub const PLAYER_HALF_WIDTH: f32 = 0.3;
pub const PLAYER_HEIGHT: f32 = 1.8;
pub const EYE_HEIGHT: f32 = 1.62;
pub const GRAVITY: f32 = -32.0; // blocos/s², sensação próxima à do Minecraft
pub const JUMP_SPEED: f32 = 8.5;
pub const WALK_SPEED: f32 = 4.3;
pub const SPRINT_SPEED: f32 = 5.6;
/// Agachado no chão (Control): bem devagar, como o sneak do Minecraft.
pub const SNEAK_SPEED: f32 = 1.3;
pub const FLY_SPEED: f32 = 11.0;
pub const LADDER_UP_SPEED: f32 = 4.0;
pub const LADDER_DOWN_SPEED: f32 = 3.0;
const STEP_HEIGHT: f32 = 0.6;

#[derive(Clone, Copy, Debug)]
pub struct Player {
    /// Posição dos pés (centro da base).
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,   // radianos; 0 = olhando para -Z (norte)
    pub pitch: f32, // radianos; positivo = olhando para cima
    pub on_ground: bool,
    pub on_ladder: bool,
    pub on_honey_slide:bool,
    pub(crate) berry_contact:Option<u8>,
    /// Câmera mais baixa quando sentado no barco.
    pub seated: bool,
    pub flying: bool,
    /// Corpo dentro de água/lava neste frame (natação/queima).
    pub in_water: bool,
    pub in_lava: bool,
    pub head_in_water: bool,
    /// Correndo (a casca liga/desliga; fome pode impedir no survival).
    pub sprinting: bool,
    /// Agachado (Control): no chão anda a `SNEAK_SPEED` e ganha do
    /// correr se os dois estiverem apertados. Voando/nadando quem
    /// desce é o `down` do `update` (mesma tecla). Sem mudar a
    /// altura da caixa/câmera nesta etapa.
    pub sneaking: bool,
    /// Empurrão de golpe (decai rápido; somado ao controle direto).
    pub knockback: Vec3,
    /// Multiplicador de velocidade por poção (velocidade/lentidão);
    /// a casca atualiza a cada frame a partir dos efeitos ativos.
    pub speed_multiplier: f32,
    /// Bônus de velocidade vertical do pulo (poção de salto).
    pub jump_bonus: f32,
    pub levitation_speed: f32,
    /// Planando com élitros (a casca abre/fecha as asas).
    pub gliding: bool,
    /// Segundos restantes de empurrão do foguete de papel.
    pub rocket_timer: f32,
}

// Verifica a união da caixa inicial e deslocada: mesmo impulso grande
// não salta uma coluna Pending entre dois chunks Ready. Não depende do
// Y (acima do mundo ainda há coluna), não consulta blocos, não cria
// colisão falsa e não ajusta posição retroativamente.
fn resident_sweep(world:&World,bb:Aabb,dx:f32,dz:f32)->bool{
    if ![bb.min.x,bb.min.z,bb.max.x,bb.max.z,dx,dz].iter().all(|v|v.is_finite()){return false;}
    let lo_x=bb.min.x.min(bb.min.x+dx).floor()as i32;
    let lo_z=bb.min.z.min(bb.min.z+dz).floor()as i32;
    let hi_x=(bb.max.x.max(bb.max.x+dx)-1e-4).floor()as i32;
    let hi_z=(bb.max.z.max(bb.max.z+dz)-1e-4).floor()as i32;
    let lo=crate::chunk::ChunkPos::from_world(lo_x,lo_z);
    let hi=crate::chunk::ChunkPos::from_world(hi_x,hi_z);
    // Entrada artificial/extrema não vira laço de milhões de chunks.
    // No frame real dt<=0.05 e a varredura normal cobre 1–4 colunas.
    if lo.x.abs_diff(hi.x)>64||lo.z.abs_diff(hi.z)>64{return false;}
    for z in lo.z..=hi.z{for x in lo.x..=hi.x{
        if !world.contains_chunk(crate::chunk::ChunkPos::new(x,z)){return false;}
    }}
    true
}

/// A escada ocupa a célula dos pés para efeitos de subir/frear;
/// a lâmina fina serve à mira e não define onde o jogador pode agarrar.
#[inline]
fn ladder_at(world: &World, pos: IVec3) -> Option<u8> {
    let facing = crate::block::ladder_facing(world.get_block(pos))?;
    crate::building::ladder_supported(world, pos).then_some(facing)
}

impl Player {
    pub fn new(pos: Vec3) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            on_ladder: false,
            on_honey_slide:false,
            berry_contact:None,
            seated: false,
            flying: false,
            in_water: false,
            in_lava: false,
            head_in_water: false,
            sprinting: false,
            sneaking: false,
            knockback: Vec3::ZERO,
            speed_multiplier: 1.0,
            jump_bonus: 0.0,
            levitation_speed: 0.0,
            gliding: false,
            rocket_timer: 0.0,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, if self.seated { 1.05 } else { EYE_HEIGHT }, 0.0)
    }

    pub fn look_dir(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }

    pub fn aabb(&self) -> Aabb {
        Aabb {
            min: Vec3::new(
                self.pos.x - PLAYER_HALF_WIDTH,
                self.pos.y,
                self.pos.z - PLAYER_HALF_WIDTH,
            ),
            max: Vec3::new(
                self.pos.x + PLAYER_HALF_WIDTH,
                self.pos.y + PLAYER_HEIGHT,
                self.pos.z + PLAYER_HALF_WIDTH,
            ),
        }
    }

    /// Interseção da região dos olhos com um cubo sólido e opaco.
    /// Água, folhas e blocos parciais não sufocam como parede.
    pub fn eyes_inside_wall(&self, world: &World) -> bool {
        const HEAD_HALF_WIDTH: f32 = PLAYER_HALF_WIDTH * 0.8;
        const EDGE_EPS: f32 = 1e-5;
        let eye = self.eye();
        let a = (eye - Vec3::new(HEAD_HALF_WIDTH - EDGE_EPS, 0.0, HEAD_HALF_WIDTH - EDGE_EPS)).block_pos();
        let b = (eye + Vec3::new(HEAD_HALF_WIDTH - EDGE_EPS, 0.0, HEAD_HALF_WIDTH - EDGE_EPS)).block_pos();
        // Até quatro células nesta altura; sem consultar vizinhos
        // nem construir caixas. Contato exato da face não entra.
        for z in a.z..=b.z {
            for x in a.x..=b.x {
                let id = world.get_block(IVec3::new(x, a.y, z));
                let def = world.registry.get(id);
                if def.solid && def.opaque && crate::block::is_full_cube(id) {
                    return true;
                }
            }
        }
        false
    }

    /// O dano vem da entrada do corpo na célula, não do centro
    /// dos pés/olhos. Um contato só na face externa não basta.
    pub fn touches_cactus(&self, world: &World) -> bool {
        self.plant_contacts(world).0
    }

    /// Mesma varredura de contato existente, com os estados de bagas.
    pub(crate) fn plant_contacts(&self,world:&World)->(bool,Option<u8>){
        let body = self.aabb();
        let lo = body.min.block_pos();
        let hi = body.max.block_pos();
        let mut cactus=false;let mut berry=None;
        for y in lo.y..=hi.y {
            if body.max.y <= y as f32 { continue; }
            for z in lo.z..=hi.z {
                if body.max.z <= z as f32 { continue; }
                for x in lo.x..=hi.x {
                    if body.max.x <= x as f32 {continue}
                    let id=world.get_block(IVec3::new(x,y,z));
                    cactus|=id==crate::block::CACTUS;
                    if let Some(a)=crate::sweet_berry::age(id){berry=Some(berry.map_or(a,|b:u8|b.max(a)));}
                }
            }
        }
        (cactus,berry)
    }

    /// A natação usa uma amostra antes do movimento. Para amortecer a
    /// queda, também confira a caixa já resolvida: os pés podem entrar
    /// na água no mesmo frame em que colidem com o fundo.
    pub fn water_cushions_fall(&self, world: &World, fallen: f32) -> bool {
        // Sem novas consultas enquanto anda ou faz um degrau curto.
        if fallen <= 0.8 {
            return false;
        }
        let body = self.aabb();
        // Exclui contatos tangenciais, inclusive nos limites de chunk.
        let inset = Vec3::new(0.001, 0.001, 0.001);
        let feet = body.min + inset;
        let lo = feet.block_pos();
        let hi = (body.max - inset).block_pos();
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    let cell = IVec3::new(x, y, z);
                    let id = world.get_block(cell);
                    if !crate::block::is_water(id) {
                        continue;
                    }
                    // Um bloco de água coberto por outro não tem
                    // superfície livre no interior dessa coluna.
                    let surface = crate::block::fluid_height(id).unwrap_or(0.0);
                    if feet.y < y as f32 + surface
                        || crate::block::is_water(world.get_block(cell + IVec3::new(0, 1, 0)))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn fluid_at(&self, world: &World, y_offset: f32) -> Option<FluidKind> {
        let cell = IVec3::new(
            self.pos.x.floor() as i32,
            (self.pos.y + y_offset).floor() as i32,
            self.pos.z.floor() as i32,
        );
        fluid_info(world.get_block(cell)).map(|(k, _, _)| k)
    }

    /// Avança a física. `wish` é a direção horizontal desejada já no espaço
    /// do mundo (pode ser zero); `jump`/`down` são as teclas de subir/descer.
    /// Dentro de água/lava vira natação: afunda devagar, pulo nada para
    /// cima, andar é mais lento (lava bem mais).
    pub fn update(&mut self, world: &World, wish: Vec3, jump: bool, down: bool, dt: f32) {
        self.update_with_jump_event(world, wish, jump, down, dt);
    }

    /// Retorna se a física aplicou o impulso de pulo a partir do chão.
    /// Segurar Espaço no ar, em água ou na escada não é esse impulso.
    pub fn update_with_jump_event(
        &mut self, world: &World, wish: Vec3, jump: bool, down: bool, dt: f32,
    ) -> bool {
        self.update_with_fall_profile(world, wish, jump, down, dt, None)
    }

    /// A bancada pode passar um perfil medido; o jogo normal não ativa
    /// queda lenta por este caminho até a alquimia e os saves suportarem.
    pub fn update_with_fall_profile(
        &mut self, world: &World, wish: Vec3, jump: bool, down: bool, dt: f32,
        profile: Option<crate::slow_fall::DescentProfile>,
    ) -> bool {
        self.update_inner(world,wish,jump,down,dt,profile,false)
    }

    /// Bancada de mundo certificado: eixo horizontal não atravessa
    /// coluna ausente; se pose inicial já está em região ausente,
    /// suspende a física até chegar terreno (sem piso/teleporte).
    #[cfg(feature="experimental-natural-springs")]
    pub(crate) fn update_with_resident_guard(
        &mut self,world:&World,wish:Vec3,jump:bool,down:bool,dt:f32,
    )->bool{
        self.update_inner(world,wish,jump,down,dt,None,true)
    }
    fn update_inner(&mut self,world:&World,wish:Vec3,jump:bool,down:bool,dt:f32,
        profile:Option<crate::slow_fall::DescentProfile>,resident_only:bool)->bool{
        if resident_only&&!resident_sweep(world,self.aabb(),0.,0.){return false;}
        let mut ground_jump = false;
        self.on_honey_slide=false;
        let dt = dt.min(0.05); // trava de segurança contra travada longa
        let body = self.fluid_at(world, 0.4);
        let (in_water, flow) = crate::fluid::water_contact(world, self.aabb(), !self.flying);
        self.in_water = in_water;
        self.in_lava = body == Some(FluidKind::Lava);
        self.head_in_water = self.fluid_at(world, EYE_HEIGHT) == Some(FluidKind::Water);
        let swimming = !self.flying && (self.in_water || self.in_lava);
        let mut speed = if self.flying {
            // Voando, Shift (correr) acelera o voo como no clássico.
            if self.sprinting {
                FLY_SPEED * 1.9
            } else {
                FLY_SPEED
            }
        } else if self.sneaking && self.on_ground && !swimming {
            // Agachado no chão: devagar (e sem correr junto). No ar
            // não freia; na água quem manda é a natação + `down`.
            SNEAK_SPEED
        } else if self.sprinting {
            SPRINT_SPEED
        } else {
            WALK_SPEED
        };
        if swimming {
            speed *= if self.in_lava {
                0.30
            } else if self.sprinting {
                0.85
            } else {
                0.55
            };
        }
        if !self.flying {
            speed *= self.speed_multiplier;
        }
        let honey_top=!self.flying&&!swimming&&self.on_ground&&crate::honey::top_contact(world,self.aabb()).is_some();
        if honey_top{speed*=crate::honey::SPEED_QA;}
        let wish = Vec3::new(wish.x, 0.0, wish.z);
        let wish = if wish.length() > 1.0 {
            wish.normalized()
        } else {
            wish
        };

        // Controle horizontal direto (responsivo, estilo Minecraft),
        // mais o knockback de golpe decaindo por cima. Planando, quem
        // manda na velocidade é o olhar (ver `flight.rs`).
        let gliding = self.gliding && self.levitation_speed <= 0.0 && !self.flying && !swimming && !self.on_ground;
        let can_climb = !self.flying && !swimming && !gliding && !self.seated;
        let ladder = can_climb
            .then(|| ladder_at(world, self.pos.block_pos()))
            .flatten();
        if !gliding {
            self.vel.x = wish.x * speed + self.knockback.x + flow.x;
            self.vel.z = wish.z * speed + self.knockback.z + flow.z;
        }
        let decay = (1.0 - dt * 7.0).max(0.0);
        self.knockback.x *= decay;
        self.knockback.z *= decay;
        if self.knockback.y > 0.0 && !self.flying {
            self.vel.y = self.knockback.y;
            self.knockback.y = 0.0;
        }

        self.rocket_timer = (self.rocket_timer - dt).max(0.0);
        if self.flying {
            // Sem gravidade voando: espaço sobe, Control desce, e a
            // velocidade vertical aproxima do alvo com inércia leve
            // (partida/parada e pouso suaves, sem tranco instantâneo).
            let target = (jump as i32 - down as i32) as f32 * FLY_SPEED * 0.8;
            self.vel.y += (target - self.vel.y) * (dt * 10.0).min(1.0);
        } else if let Some(facing) = ladder {
            let (dx, dz) = crate::block::facing_offset(facing);
            let pressing = wish.x * (dx as f32) + wish.z * (dz as f32) < -0.05;
            self.vel.x = self.vel.x.clamp(-3.0, 3.0);
            self.vel.z = self.vel.z.clamp(-3.0, 3.0);
            self.vel.y = if down || self.sneaking {
                0.0
            } else if jump || pressing {
                LADDER_UP_SPEED
            } else {
                (self.vel.y + GRAVITY * dt).clamp(-LADDER_DOWN_SPEED, LADDER_UP_SPEED)
            };
        } else if gliding {
            self.vel = crate::flight::glide_velocity(
                self.vel,
                self.look_dir(),
                self.pitch,
                self.rocket_timer > 0.0,
                dt,
            );
        } else if swimming {
            let sink = if self.in_lava { -1.2 } else { -2.2 };
            let target = if jump {
                if self.in_lava {
                    2.2
                } else {
                    3.6
                }
            } else if down {
                sink * 1.8
            } else {
                sink
            };
            let drag = if self.in_lava { 3.0 } else { 6.0 };
            self.vel.y += (target + flow.y - self.vel.y) * (dt * drag).min(1.0);
        } else if self.levitation_speed > 0.0 {
            self.vel.y += (self.levitation_speed - self.vel.y) * (1.0 - 0.8_f32.powf(dt * 20.0));
        } else {
            if let Some(profile) = profile.filter(|_| !self.on_ground && self.vel.y <= 0.) {
                self.vel.y = profile.step(self.vel.y, dt);
            } else {
                self.vel.y += GRAVITY * dt;
                self.vel.y = self.vel.y.max(-55.0); // velocidade terminal
            }
            if jump && self.on_ground {
                self.vel.y = (JUMP_SPEED + self.jump_bonus)*if honey_top{crate::honey::JUMP_QA}else{1.};
                self.on_ground = false;
                ground_jump = true;
            }
        }

        let mut delta = self.vel * dt;
        // Estado de contato do frame anterior: o Java aplica a
        // multiplicação de movimento na próxima chamada de move.
        if self.berry_contact.is_some()&&!self.flying{
            delta.x*=0.8;delta.y*=0.75;delta.z*=0.8;
        }
        if self.sneaking && self.on_ground && can_climb && ladder.is_none()
            && delta.y <= 0.0 && (delta.x != 0.0 || delta.z != 0.0)
        {
            keep_sneaking_on_support(world, self.aabb(), &mut delta);
        }
        self.on_ground = false;
        if resident_only&&!resident_sweep(world,self.aabb(),delta.x,0.){
            self.vel.x=0.;
        }else{self.move_axis(world,0,delta.x);}
        if resident_only&&!resident_sweep(world,self.aabb(),0.,delta.z){
            self.vel.z=0.;
        }else{self.move_axis(world,2,delta.z);}
        let mut dy = delta.y;
        if can_climb&&ladder.is_none()&&self.vel.y < -crate::honey::SLIDE_QA
            &&crate::honey::side_contact(world,self.aabb()){
            self.on_honey_slide=true;self.vel.y=-crate::honey::SLIDE_QA;dy=self.vel.y*dt;
        }
        let mut caught = false;
        // A física pode cair mais de uma célula em um frame. Varra
        // só a coluna local da queda rápida, usando a posição X/Z resolvida.
        if can_climb && ladder.is_none() && dy < -LADDER_DOWN_SPEED * dt {
            let feet = self.pos.block_pos();
            let bottom = (self.pos.y + dy).floor() as i32;
            for y in (bottom..=feet.y).rev() {
                if ladder_at(world, IVec3::new(feet.x, y, feet.z)).is_some() {
                    dy = (y as f32 + 1.0 - 0.005 - self.pos.y).clamp(dy, 0.0);
                    self.vel.y = -LADDER_DOWN_SPEED;
                    caught = true;
                    break;
                }
            }
        }
        self.move_axis(world, 1, dy);
        self.on_ladder = can_climb
            && (ladder.is_some() || caught)
            && ladder_at(world, self.pos.block_pos()).is_some();
        if self.on_ground || swimming {
            // Pousou ou entrou na água: asas fecham.
            self.gliding = false;
            self.rocket_timer = 0.0;
        }
        ground_jump
    }

    fn move_axis(&mut self, world: &World, axis: usize, amount: f32) {
        if amount == 0.0 {
            return;
        }
        match axis {
            0 => self.pos.x += amount,
            1 => self.pos.y += amount,
            _ => self.pos.z += amount,
        }
        let bb = self.aabb();
        let min = bb.min.block_pos();
        let max = Vec3::new(bb.max.x - 1e-4, bb.max.y - 1e-4, bb.max.z - 1e-4).block_pos();
        for by in min.y..=max.y {
            for bz in min.z..=max.z {
                for bx in min.x..=max.x {
                    let block = IVec3::new(bx, by, bz);
                    for shape in world.collision_boxes(block) {
                        if !bb.intersects(shape) {
                            continue;
                        }
                        // Degrau de até 0,6 (laje, escada, terra arada):
                        // sobe em vez de travar, se houver espaço em cima.
                        // É o auto-step clássico; bloco inteiro continua
                        // pedindo pulo.
                        // Cerca/muro/portão colidem até 1,5: sem o teto
                        // da célula aqui, o auto-step no ápice do pulo
                        // (pés a ~1,0, topo a 0,5) subia na cerca.
                        if axis != 1
                            && shape.max.y - shape.min.y <= 1.0 + 1e-4
                            && shape.max.y - self.pos.y <= STEP_HEIGHT + 1e-4
                        {
                            let lifted = Aabb {
                                min: Vec3::new(bb.min.x, shape.max.y, bb.min.z),
                                max: Vec3::new(bb.max.x, shape.max.y + PLAYER_HEIGHT, bb.max.z),
                            };
                            if !aabb_collides(world, lifted) {
                                self.pos.y = shape.max.y;
                                self.on_ground = true;
                                continue;
                            }
                        }
                        // Empurra de volta até encostar na face da forma.
                        const EPS: f32 = 1e-4;
                        match (axis, amount > 0.0) {
                            (0, true) => self.pos.x = shape.min.x - PLAYER_HALF_WIDTH - EPS,
                            (0, false) => self.pos.x = shape.max.x + PLAYER_HALF_WIDTH + EPS,
                            (1, true) => self.pos.y = shape.min.y - PLAYER_HEIGHT - EPS,
                            (1, false) => {
                                self.pos.y = shape.max.y;
                                self.on_ground = true;
                            }
                            (_, true) => self.pos.z = shape.min.z - PLAYER_HALF_WIDTH - EPS,
                            (_, false) => self.pos.z = shape.max.z + PLAYER_HALF_WIDTH + EPS,
                        }
                        match axis {
                            0 => self.vel.x = 0.0,
                            1 => self.vel.y = 0.0,
                            _ => self.vel.z = 0.0,
                        }
                        return;
                    }
                }
            }
        }
    }
}

/// Reduz só o avanço sem apoio: o eixo paralelo à borda continua
/// deslizando. A diagonal também precisa de apoio, não só os dois eixos.
fn keep_sneaking_on_support(world: &World, player: Aabb, delta: &mut Vec3) {
    fn trim(amount: f32) -> f32 {
        const INCREMENT: f32 = 0.05;
        amount.signum() * (amount.abs() - INCREMENT).max(0.0)
    }

    while delta.x != 0.0 && !has_sneak_support(world, player, delta.x, 0.0) {
        delta.x = trim(delta.x);
    }
    while delta.z != 0.0 && !has_sneak_support(world, player, 0.0, delta.z) {
        delta.z = trim(delta.z);
    }
    while delta.x != 0.0 && delta.z != 0.0
        && !has_sneak_support(world, player, delta.x, delta.z)
    {
        delta.x = trim(delta.x);
        delta.z = trim(delta.z);
    }
}

/// A descida de um degrau baixo continua possível. Só interessa o
/// apoio sob os pés, não um sólido encostando no corpo pela lateral.
fn has_sneak_support(world: &World, player: Aabb, dx: f32, dz: f32) -> bool {
    use crate::block::{is_fence_gate, is_full_cube, COBBLESTONE_WALL, OAK_FENCE};

    const EPS: f32 = 1e-4;
    let feet = player.min.y;
    let footprint = Aabb {
        min: player.min + Vec3::new(dx, -STEP_HEIGHT - EPS, dz),
        max: Vec3::new(player.max.x + dx, feet + EPS, player.max.z + dz),
    };
    let lo = footprint.min.block_pos();
    let hi = (footprint.max - Vec3::new(EPS, EPS, EPS)).block_pos();
    let supports = |shape: Aabb| shape.max.y <= feet + EPS && footprint.intersects(shape);
    for y in lo.y..=hi.y {
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                let cell = IVec3::new(x, y, z);
                let id = world.get_block(cell);
                if world.registry.get(id).solid && is_full_cube(id) {
                    if supports(Aabb::block(cell)) {
                        return true;
                    }
                    continue;
                }
                // A extensão alta de cerca/muro/portão pode entrar
                // na menor camada que amostramos sem ser vista abaixo.
                let extends_from_below = y == lo.y && {
                    let below = world.get_block(cell + IVec3::new(0, -1, 0));
                    below == OAK_FENCE || below == COBBLESTONE_WALL || is_fence_gate(below)
                };
                if (world.registry.get(id).solid || extends_from_below)
                    && world.collision_boxes(cell).into_iter().any(supports)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// A caixa intersecta alguma forma sólida do mundo?
pub(crate) fn aabb_collides(world: &World, bb: Aabb) -> bool {
    let min = bb.min.block_pos();
    let max = Vec3::new(bb.max.x - 1e-4, bb.max.y - 1e-4, bb.max.z - 1e-4).block_pos();
    for by in min.y..=max.y {
        for bz in min.z..=max.z {
            for bx in min.x..=max.x {
                if world
                    .collision_boxes(IVec3::new(bx, by, bz))
                    .iter()
                    .any(|b| bb.intersects(*b))
                {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(all(test,feature="experimental-natural-springs"))]
#[test]
fn provider_pending_movement_core_no_teleport_or_fake_floor(){
    use crate::chunk::{Chunk,ChunkPos};
    let floor=|pos:ChunkPos|{
        let mut c=Chunk::new(pos);for x in 0..16{for z in 0..16{c.set(x,80,z,crate::block::STONE);}}c
    };
    let center=ChunkPos::new(0,0);let east=center.offset(1,0);let far=center.offset(2,0);
    let mut world=World::new(0);world.insert_chunk(floor(center));world.insert_chunk(floor(far));
    let start=Player::new(Vec3::new(15.5,81.,8.5));let mut normal=start;let mut guarded=start;
    let wish=Vec3::new(1.,0.,0.);
    for _ in 0..10{normal.update(&world,wish,false,false,0.05);guarded.update_with_resident_guard(&world,wish,false,false,0.05);}
    assert!(normal.pos.x>16.&&normal.pos.y<81.);
    assert!(guarded.pos.x+PLAYER_HALF_WIDTH<16.001);assert_eq!(guarded.pos.y,81.);assert!(guarded.on_ground);
    assert_eq!(world.chunk_count(),2);assert!(!world.contains_chunk(east));
    // O movimento tangencial e a gravidade no chão residente continuam.
    let z=guarded.pos.z;
    guarded.update_with_resident_guard(&world,Vec3::new(1.,0.,1.),false,false,0.05);
    assert!(guarded.pos.z>z);assert_eq!(guarded.pos.y,81.);
    // Voo acima do piso: travar X não cria chão nem bloqueia subir.
    let mut fly=Player::new(Vec3::new(15.5,100.,8.5));fly.flying=true;
    fly.update_with_resident_guard(&world,wish,true,false,0.05);
    assert!(fly.pos.x+PLAYER_HALF_WIDTH<16.001);assert!(fly.pos.y>100.);assert!(!fly.on_ground);
    // Impulso atravessaria a coluna faltante e pousaria numa Ready:
    // varredura rejeita o caminho, não só o destino final.
    let mut impulse=start;impulse.knockback.x=500.;
    impulse.update_with_resident_guard(&world,wish,false,false,0.05);
    assert!(impulse.pos.x+PLAYER_HALF_WIDTH<16.001);
    // Pose inicialmente ausente: suspende sem inventar suporte ou mover.
    let mut missing=Player::new(Vec3::new(18.5,90.,8.5));missing.vel.y=-5.;
    let before=missing;
    missing.update_with_resident_guard(&world,wish,false,false,0.05);
    assert_eq!(missing.pos,before.pos);assert_eq!(missing.vel,before.vel);assert_eq!(missing.on_ground,before.on_ground);
    // Ready real: retoma física comum, mesmos bits na mesma pose.
    assert!(world.insert_generated_chunk(floor(east)));
    let mut reference=guarded;
    for _ in 0..10{
        reference.update(&world,wish,false,false,0.05);
        guarded.update_with_resident_guard(&world,wish,false,false,0.05);
        assert_eq!(guarded.pos,reference.pos);assert_eq!(guarded.vel,reference.vel);assert_eq!(guarded.on_ground,reference.on_ground);
    }
    assert!(guarded.pos.x>16.);assert_eq!(guarded.pos.y,81.);
    missing.update_with_resident_guard(&world,wish,false,false,0.05);assert!(missing.pos.y<before.pos.y);
    println!("SPRING_PENDING_MOVEMENT_CORE_OK legacy=1 walk=1 diagonal=1 fly=1 swept_gap=1 missing_pause=1 ready_resume=1 normal_exact=10 no_chunk=1");
}
