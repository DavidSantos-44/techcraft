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
    /// Dentro/em cima de andaime (sobe com pulo, desce com
    /// Control, plataforma segura em cima).
    pub on_scaffold: bool,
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
    #[cfg(feature="qa-swift-sneak-native")]
    pub sneak_enchantment_level:u8,
    /// Empurrão de golpe (decai rápido; somado ao controle direto).
    pub knockback: Vec3,
    /// Multiplicador de velocidade por poção (velocidade/lentidão);
    /// a casca atualiza a cada frame a partir dos efeitos ativos.
    pub speed_multiplier: f32,
    /// Multiplicador só do nado (Graça do Golfinho); a casca
    /// atualiza a cada frame a partir dos efeitos ativos.
    pub swim_multiplier: f32,
    /// Bônus de velocidade vertical do pulo (poção de salto).
    pub jump_bonus: f32,
    pub levitation_speed: f32,
    /// Planando com élitros (a casca abre/fecha as asas).
    pub gliding: bool,
    /// Segundos restantes de empurrão do foguete de papel.
    pub rocket_timer: f32,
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
            on_scaffold: false,
            on_honey_slide:false,
            berry_contact:None,
            seated: false,
            flying: false,
            in_water: false,
            in_lava: false,
            head_in_water: false,
            sprinting: false,
            sneaking: false,
            #[cfg(feature="qa-swift-sneak-native")]
            sneak_enchantment_level:0,
            knockback: Vec3::ZERO,
            speed_multiplier: 1.0,
            swim_multiplier: 1.0,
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
            #[cfg(feature="qa-swift-sneak-native")]
            {WALK_SPEED*crate::enchant::swift_sneak_fraction(self.sneak_enchantment_level)}
            #[cfg(not(feature="qa-swift-sneak-native"))]
            {SNEAK_SPEED}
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
            // Graça do Golfinho: só na água, nunca em lava/terra.
            if self.in_water && !self.in_lava {
                speed *= self.swim_multiplier;
            }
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
        // Andaime: pés dentro da célula ou plataforma logo
        // abaixo dos pés (em cima dela, Control desce).
        let scaffold = can_climb && ladder.is_none() && {
            let feet = self.pos.block_pos();
            crate::panda::eh_andaime(world.get_block(feet))
                || crate::panda::eh_andaime(
                    world.get_block(IVec3::new(feet.x, feet.y - 1, feet.z)))
                    && (self.pos.y - feet.y as f32).abs() < 0.02
        };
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
        } else if scaffold && (jump || down || self.sneaking) {
            // Pulo sobe por dentro; Control (agachar) desce.
            self.vel.y = if jump && !down && !self.sneaking {
                LADDER_UP_SPEED + 0.5
            } else {
                -LADDER_DOWN_SPEED
            };
            self.vel.x = self.vel.x.clamp(-3.0, 3.0);
            self.vel.z = self.vel.z.clamp(-3.0, 3.0);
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
        // Teia de aranha (mina abandonada): multiplicador de preso
        // do clássico (0,25 / 0,05 / 0,25) e queda quase parada.
        if !self.flying && self.in_cobweb(world) {
            delta.x *= 0.25;
            delta.z *= 0.25;
            delta.y = delta.y.clamp(-0.6 * dt, 0.6 * dt);
            self.vel.y = self.vel.y.clamp(-0.6, 0.6);
        }
        if self.sneaking && self.on_ground && can_climb && ladder.is_none()
            && delta.y <= 0.0 && (delta.x != 0.0 || delta.z != 0.0)
        {
            keep_sneaking_on_support(world, self.aabb(), &mut delta);
        }
        self.on_ground = false;
        self.move_axis(world, 0, delta.x);
        self.move_axis(world, 2, delta.z);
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
        // Queda rápida sobre plataforma de andaime: pousa nela
        // em vez de atravessar (salvo descendo com Control).
        let mut scaffold_land = false;
        if can_climb && !down && !self.sneaking && dy < 0.0 {
            let feet = self.pos.block_pos();
            let bottom = (self.pos.y + dy).floor() as i32 - 1;
            for y in (bottom..=feet.y).rev() {
                if crate::panda::eh_andaime(
                    world.get_block(IVec3::new(feet.x, y, feet.z)))
                {
                    let top = y as f32 + 1.0;
                    if self.pos.y >= top - 0.02 && self.pos.y + dy < top {
                        dy = top - self.pos.y;
                        self.vel.y = self.vel.y.max(-LADDER_DOWN_SPEED);
                        scaffold_land = true;
                        break;
                    }
                }
            }
        }
        self.move_axis(world, 1, dy);
        if scaffold_land && self.vel.y <= 0.0 {
            // Pousado na plataforma: chão de verdade (pulo sai).
            self.on_ground = true;
            self.vel.y = 0.0;
        }
        self.on_scaffold = scaffold;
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

    /// Corpo intersectando alguma teia de aranha?
    pub fn in_cobweb(&self, world: &World) -> bool {
        let bb = self.aabb();
        let min = bb.min.block_pos();
        let max = Vec3::new(bb.max.x - 1e-4, bb.max.y - 1e-4, bb.max.z - 1e-4).block_pos();
        for y in min.y..=max.y {
            for z in min.z..=max.z {
                for x in min.x..=max.x {
                    if world.get_block(IVec3::new(x, y, z)) == crate::block::COBWEB {
                        return true;
                    }
                }
            }
        }
        false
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
                        // Andaime: a plataforma só colide com quem
                        // está em cima dela; por dentro (pés abaixo
                        // do topo) atravessa p/ subir/descer/entrar.
                        if crate::panda::eh_andaime(world.get_block(block))
                            && self.pos.y < shape.max.y - 0.02
                        {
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


#[cfg(all(test,feature="qa-swift-sneak-native"))]
#[test]
fn swift_sneak_native_ground_walk_ratio_and_flight_isolation(){
    let mut w=World::new(73);
    for x in 2..12{for z in 2..12{w.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for level in 0..=3{
        let mut p=Player::new(Vec3::new(7.5,150.,7.5));p.on_ground=true;p.sneaking=true;p.sneak_enchantment_level=level;
        p.update(&w,Vec3::new(1.,0.,0.),false,true,0.05);
        let expected=[0.30,0.45,0.60,0.75][level as usize]*WALK_SPEED;
        assert!((p.vel.x-expected).abs()<1e-5);assert!((p.pos.x-(7.5+expected*0.05)).abs()<1e-5);
        let mut standing=Player::new(Vec3::new(7.5,150.,7.5));standing.on_ground=true;standing.sneak_enchantment_level=level;
        standing.update(&w,Vec3::new(1.,0.,0.),false,false,0.05);assert_eq!(standing.vel.x,WALK_SPEED);
        let mut flying=Player::new(Vec3::new(7.5,155.,7.5));flying.flying=true;flying.sneaking=true;flying.sneak_enchantment_level=level;
        flying.update(&w,Vec3::new(1.,0.,0.),false,true,0.05);assert_eq!(flying.vel.x,FLY_SPEED);
    }
    println!("SWIFT_SNEAK_NATIVE_MOVEMENT_OK ratios=.30,.45,.60,.75 ground=1 standing_unchanged=1 flight_unchanged=1");
}
