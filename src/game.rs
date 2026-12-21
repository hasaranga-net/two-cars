//! Pure Rust headless game core for Two Cars.
//!
//! Coordinates live in a virtual road space of `ROAD_W × ROAD_H` (560 × 1000),
//! divided into two 2-lane roads:
//! - Left side (Red car): lanes 0 and 1
//! - Right side (Blue car): lanes 2 and 3

pub const ROAD_W: f32 = 560.0;
pub const ROAD_H: f32 = 1000.0;
pub const LANE_W: f32 = ROAD_W / 4.0; // 140.0

pub const CAR_Y: f32 = 790.0;
pub const CAR_W: f32 = 58.0;
pub const CAR_H: f32 = 104.0;

pub const CIRCLE_RADIUS: f32 = 24.0;
pub const SQUARE_HALF: f32 = 25.0;

pub const BASE_SPEED: f32 = 430.0;
pub const MAX_SPEED: f32 = 880.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left = 0,
    Right = 1,
}

impl Side {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn base_lane(self) -> usize {
        match self {
            Side::Left => 0,
            Side::Right => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Circle, // Collect
    Square, // Avoid
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Title,
    Playing,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LossReason {
    HitSquare { side: Side },
    MissedCircle { side: Side },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEvent {
    SwitchedLane(Side),
    Collected { combo: u32 },
    Crashed,
    Missed,
    NewBest,
    SpeedMilestone(u32),
}

#[derive(Clone, Debug)]
pub struct Car {
    pub side: Side,
    /// Local lane inside this side's road: 0 (left) or 1 (right).
    pub local_lane: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    /// Tilt angle in radians derived from horizontal velocity.
    pub angle: f32,
    /// Brief scale boost when picking up a circle.
    pub pulse: f32,
    /// Wheel drift trail points (x, y, age, max_age).
    pub trail: Vec<TrailPoint>,
    trail_timer: f32,
}

#[derive(Clone, Debug)]
pub struct TrailPoint {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub max_age: f32,
}

#[derive(Clone, Debug)]
pub struct RoadItem {
    pub side: Side,
    /// Global lane 0..=3.
    pub lane: usize,
    pub kind: ItemKind,
    pub x: f32,
    pub y: f32,
    pub collected: bool,
    pub collect_anim: f32,
    pub spin_phase: f32,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub age: f32,
    pub max_age: f32,
    pub side: Option<Side>,
    pub gold: bool,
    pub square: bool,
    pub angle: f32,
    pub v_angle: f32,
}

#[derive(Clone, Debug)]
pub struct Ripple {
    pub x: f32,
    pub y: f32,
    pub start_r: f32,
    pub end_r: f32,
    pub age: f32,
    pub max_age: f32,
    pub side: Option<Side>,
    pub alert: bool,
}

#[derive(Clone, Debug)]
pub struct FloatingText {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub age: f32,
    pub max_age: f32,
    pub side: Option<Side>,
    pub gold: bool,
}

#[derive(Clone, Debug)]
struct RoadSpawner {
    dist_until_next: f32,
    last_local_lane: usize,
    last_kind: ItemKind,
    kind_streak: u32,
    spawn_count: u32,
}

impl RoadSpawner {
    fn new(initial_dist: f32, start_lane: usize) -> Self {
        Self {
            dist_until_next: initial_dist,
            last_local_lane: start_lane,
            last_kind: ItemKind::Circle,
            kind_streak: 0,
            spawn_count: 0,
        }
    }
}

/// Fast deterministic Xorshift64 PRNG (no external crate needed).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as u32) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }

    pub fn chance(&mut self, probability: f32) -> bool {
        self.next_f32() < probability
    }
}

pub fn lane_center_x(global_lane: usize) -> f32 {
    (global_lane as f32 + 0.5) * LANE_W
}

pub fn compute_speed(score: u32) -> f32 {
    // Smooth asymptotic ramp:
    //   0  -> 430
    //  20  -> ~531
    //  50  -> ~642
    // 100  -> ~753
    // inf  -> 880
    let t = score as f32 / 68.0;
    let progress = 1.0 - (-t).exp();
    BASE_SPEED + (MAX_SPEED - BASE_SPEED) * progress
}

pub struct Game {
    pub state: GameState,
    pub cars: [Car; 2],
    pub items: Vec<RoadItem>,
    pub particles: Vec<Particle>,
    pub ripples: Vec<Ripple>,
    pub popups: Vec<FloatingText>,
    pub score: u32,
    pub best_score: u32,
    pub new_best_this_run: bool,
    pub combo: u32,
    pub speed: f32,
    pub scroll_offset: f32,
    pub time: f32,
    pub game_over_timer: f32,
    pub loss_reason: Option<LossReason>,
    pub fail_pos: Option<(f32, f32)>,
    pub shake_intensity: f32,
    pub shake_offset: (f32, f32),
    pub hitstop_timer: f32,
    pub side_flash: [f32; 2],
    pub speed_flash: f32,
    spawners: [RoadSpawner; 2],
    rng: Rng,
    announced_best: bool,
    last_milestone: u32,
}

impl Game {
    pub fn new(best_score: u32, seed: u64) -> Self {
        let mut game = Self {
            state: GameState::Title,
            cars: [Self::make_car(Side::Left, 0), Self::make_car(Side::Right, 1)],
            items: Vec::with_capacity(32),
            particles: Vec::with_capacity(128),
            ripples: Vec::with_capacity(24),
            popups: Vec::with_capacity(16),
            score: 0,
            best_score,
            new_best_this_run: false,
            combo: 0,
            speed: BASE_SPEED,
            scroll_offset: 0.0,
            time: 0.0,
            game_over_timer: 0.0,
            loss_reason: None,
            fail_pos: None,
            shake_intensity: 0.0,
            shake_offset: (0.0, 0.0),
            hitstop_timer: 0.0,
            side_flash: [0.0, 0.0],
            speed_flash: 0.0,
            spawners: [RoadSpawner::new(140.0, 0), RoadSpawner::new(280.0, 1)],
            rng: Rng::new(seed),
            announced_best: false,
            last_milestone: 0,
        };
        game.seed_title_backdrop();
        game
    }

    fn make_car(side: Side, local_lane: usize) -> Car {
        let lane = side.base_lane() + local_lane;
        Car {
            side,
            local_lane,
            x: lane_center_x(lane),
            y: CAR_Y,
            vx: 0.0,
            angle: 0.0,
            pulse: 0.0,
            trail: Vec::with_capacity(40),
            trail_timer: 0.0,
        }
    }

    fn seed_title_backdrop(&mut self) {
        self.items.clear();
        // Put a few clean aesthetic shapes scrolling during the title screen.
        let presets = [
            (Side::Left, 1, ItemKind::Circle, 160.0),
            (Side::Right, 0, ItemKind::Square, 240.0),
            (Side::Left, 0, ItemKind::Square, 480.0),
            (Side::Right, 1, ItemKind::Circle, 560.0),
        ];
        for (side, local_lane, kind, y) in presets {
            self.push_item(side, local_lane, kind, y);
        }
    }

    pub fn start_run(&mut self) {
        self.state = GameState::Playing;
        self.cars = [Self::make_car(Side::Left, 0), Self::make_car(Side::Right, 1)];
        self.items.clear();
        self.particles.clear();
        self.ripples.clear();
        self.popups.clear();
        self.score = 0;
        self.new_best_this_run = false;
        self.announced_best = false;
        self.combo = 0;
        self.speed = BASE_SPEED;
        self.game_over_timer = 0.0;
        self.loss_reason = None;
        self.fail_pos = None;
        self.shake_intensity = 0.0;
        self.shake_offset = (0.0, 0.0);
        self.hitstop_timer = 0.0;
        self.side_flash = [0.0, 0.0];
        self.speed_flash = 0.0;
        self.last_milestone = 0;

        // Stagger left and right roads gently for an inviting opening rhythm.
        self.spawners = [
            RoadSpawner::new(40.0, 0),
            RoadSpawner::new(220.0, 1),
        ];
    }

    pub fn toggle_pause(&mut self) {
        self.state = match self.state {
            GameState::Playing => GameState::Paused,
            GameState::Paused => GameState::Playing,
            other => other,
        };
    }

    pub fn switch_side(&mut self, side: Side, events: &mut Vec<GameEvent>) {
        if self.state != GameState::Playing {
            return;
        }
        let idx = side.index();
        self.cars[idx].local_lane = 1 - self.cars[idx].local_lane;
        self.side_flash[idx] = 1.0;
        events.push(GameEvent::SwitchedLane(side));
    }

    pub fn can_quick_restart(&self) -> bool {
        self.state == GameState::GameOver && self.game_over_timer >= 0.35
    }

    pub fn update(&mut self, raw_dt: f32, events: &mut Vec<GameEvent>) {
        let dt = raw_dt.clamp(0.0, 0.05);
        self.time += dt;

        // Decay screen-edge tap flashes regardless of pause/loss.
        for flash in &mut self.side_flash {
            *flash = (*flash - dt * 5.2).max(0.0);
        }
        self.speed_flash = (self.speed_flash - dt * 1.6).max(0.0);

        // Update screen shake.
        if self.shake_intensity > 0.1 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            self.shake_offset = (a.cos() * self.shake_intensity, a.sin() * self.shake_intensity);
            self.shake_intensity *= (-dt * 11.5).exp();
        } else {
            self.shake_intensity = 0.0;
            self.shake_offset = (0.0, 0.0);
        }

        match self.state {
            GameState::Paused => {}
            GameState::Title => {
                let title_speed = 210.0;
                self.scroll_offset = (self.scroll_offset + title_speed * dt) % ROAD_H;
                self.update_cars(dt, title_speed, true);
                for item in &mut self.items {
                    item.y += title_speed * dt;
                    item.spin_phase += dt * 1.8;
                    if item.y > ROAD_H + 80.0 {
                        item.y -= ROAD_H + 160.0;
                        item.lane = item.side.base_lane() + if self.rng.chance(0.5) { 0 } else { 1 };
                        item.x = lane_center_x(item.lane);
                    }
                }
                self.update_effects(dt, title_speed * 0.4);
            }
            GameState::GameOver => {
                self.game_over_timer += dt;
                // Keep drifting particles, ripples, and slow trailing road feel.
                let coast = 38.0 * (-self.game_over_timer * 2.5).exp();
                self.scroll_offset = (self.scroll_offset + coast * dt) % ROAD_H;
                self.update_effects(dt, coast);
            }
            GameState::Playing => {
                if self.hitstop_timer > 0.0 {
                    self.hitstop_timer -= dt;
                    self.update_effects(dt * 0.25, 0.0);
                    return;
                }

                let target_speed = compute_speed(self.score);
                self.speed += (target_speed - self.speed) * (1.0 - (-dt * 4.5).exp());
                self.scroll_offset = (self.scroll_offset + self.speed * dt) % ROAD_H;

                self.update_cars(dt, self.speed, false);
                self.update_spawners(dt);
                self.update_items_and_collisions(dt, events);
                self.update_effects(dt, self.speed * 0.35);
            }
        }
    }

    fn update_cars(&mut self, dt: f32, scroll_speed: f32, idle_bob: bool) {
        for car in &mut self.cars {
            let target_x = lane_center_x(car.side.base_lane() + car.local_lane);
            let prev_x = car.x;

            // Fast, crisp, critically damped horizontal snap.
            let lerp = 1.0 - (-dt * 19.5).exp();
            car.x += (target_x - car.x) * lerp;
            if (target_x - car.x).abs() < 0.15 {
                car.x = target_x;
            }
            car.vx = if dt > 0.0001 {
                (car.x - prev_x) / dt
            } else {
                0.0
            };

            let target_angle = (car.vx / 1800.0).clamp(-0.34, 0.34);
            car.angle += (target_angle - car.angle) * (1.0 - (-dt * 20.0).exp());
            car.pulse = (car.pulse - dt * 5.5).max(0.0);

            if idle_bob {
                let phase = self.time * 2.2 + car.side.index() as f32 * 1.4;
                car.y = CAR_Y + phase.sin() * 6.0;
            } else {
                car.y = CAR_Y;
            }

            // Update existing trail points moving downward with the road.
            for p in &mut car.trail {
                p.y += scroll_speed * dt;
                p.age += dt;
            }
            car.trail.retain(|p| p.age < p.max_age);

            // Emit fresh trail points.
            car.trail_timer -= dt;
            if car.trail_timer <= 0.0 {
                car.trail_timer = if idle_bob { 0.045 } else { 0.018 };
                let drifting = car.vx.abs() > 80.0;
                car.trail.push(TrailPoint {
                    x: car.x,
                    y: car.y + CAR_H * 0.44,
                    age: 0.0,
                    max_age: if drifting { 0.28 } else { 0.18 },
                });
            }
        }
    }

    fn update_spawners(&mut self, dt: f32) {
        let travel = self.speed * dt;
        // Minimum vertical gap scales with speed so every sequence is physically fair.
        let min_gap = (self.speed * 0.48 + 90.0).max(290.0);
        let max_gap = min_gap + (165.0 - (self.score.min(100) as f32 * 0.65)).max(75.0);

        for side in [Side::Left, Side::Right] {
            let idx = side.index();
            self.spawners[idx].dist_until_next -= travel;
            if self.spawners[idx].dist_until_next <= 0.0 {
                let sp = &mut self.spawners[idx];
                sp.spawn_count += 1;

                let (local_lane, kind) = if sp.spawn_count == 1 {
                    // Gentle opener: circle in the car's opposite lane teaches tap immediately.
                    (1 - sp.last_local_lane, ItemKind::Circle)
                } else if sp.spawn_count == 2 {
                    // Second item: square in a random lane so obstacle contrast is shown early.
                    let lane = if self.rng.chance(0.5) { 0 } else { 1 };
                    (lane, ItemKind::Square)
                } else {
                    let lane = if self.rng.chance(0.58) {
                        1 - sp.last_local_lane
                    } else {
                        sp.last_local_lane
                    };

                    // Slightly favor circles early so scoring feels rewarding.
                    let circle_prob = if self.score < 10 { 0.56 } else { 0.50 };
                    let mut kind = if self.rng.chance(circle_prob) {
                        ItemKind::Circle
                    } else {
                        ItemKind::Square
                    };
                    if kind == sp.last_kind {
                        if sp.kind_streak >= 3 {
                            kind = match kind {
                                ItemKind::Circle => ItemKind::Square,
                                ItemKind::Square => ItemKind::Circle,
                            };
                            sp.kind_streak = 1;
                        } else {
                            sp.kind_streak += 1;
                        }
                    } else {
                        sp.kind_streak = 1;
                    }
                    (lane, kind)
                };

                sp.last_local_lane = local_lane;
                sp.last_kind = kind;
                let extra_gap = self.rng.range(min_gap, max_gap);
                sp.dist_until_next = extra_gap;

                let spawn_y = -60.0;
                self.push_item(side, local_lane, kind, spawn_y);
            }
        }
    }

    fn push_item(&mut self, side: Side, local_lane: usize, kind: ItemKind, y: f32) {
        let lane = side.base_lane() + local_lane;
        self.items.push(RoadItem {
            side,
            lane,
            kind,
            x: lane_center_x(lane),
            y,
            collected: false,
            collect_anim: 0.0,
            spin_phase: self.rng.range(0.0, std::f32::consts::TAU),
        });
    }

    fn update_items_and_collisions(&mut self, dt: f32, events: &mut Vec<GameEvent>) {
        let mut loss: Option<(LossReason, (f32, f32))> = None;
        let mut collect_fx: Vec<(f32, f32, Side, u32, bool)> = Vec::new();
        let mut speed_milestone: Option<u32> = None;

        for item in &mut self.items {
            item.spin_phase += dt * 2.6;
            if item.collected {
                item.collect_anim += dt * 5.0;
                item.y += self.speed * 0.15 * dt;
                continue;
            }

            item.y += self.speed * dt;
            let car = &self.cars[item.side.index()];

            match item.kind {
                ItemKind::Circle => {
                    // Generous pickup hitbox for snappy arcade feel.
                    let half_w = CAR_W * 0.56;
                    let half_h = CAR_H * 0.52;
                    let pickup_r = CIRCLE_RADIUS * 1.18;
                    if circle_intersects_rect(item.x, item.y, pickup_r, car.x, car.y, half_w, half_h)
                    {
                        item.collected = true;
                        self.score += 1;
                        self.combo += 1;
                        let mut hit_new_best = false;
                        if self.score > self.best_score {
                            self.best_score = self.score;
                            self.new_best_this_run = true;
                            if !self.announced_best {
                                self.announced_best = true;
                                hit_new_best = true;
                                events.push(GameEvent::NewBest);
                            }
                        }
                        events.push(GameEvent::Collected { combo: self.combo });
                        collect_fx.push((item.x, item.y, item.side, self.combo, hit_new_best));

                        let milestone = self.score / 20;
                        if milestone > self.last_milestone && self.score > 0 {
                            self.last_milestone = milestone;
                            speed_milestone = Some(self.score);
                        }
                    } else if item.y - CIRCLE_RADIUS > car.y + CAR_H * 0.58 {
                        // Missed circle! Give the player until the top edge clears the rear bumper.
                        if loss.is_none() {
                            loss = Some((
                                LossReason::MissedCircle { side: item.side },
                                (item.x, item.y.min(ROAD_H - 42.0)),
                            ));
                        }
                    }
                }
                ItemKind::Square => {
                    // Forgiving inner hitbox (~78% of visual size) so edge grazes feel fair.
                    let car_hw = CAR_W * 0.42;
                    let car_hh = CAR_H * 0.42;
                    let sq_h = SQUARE_HALF * 0.78;
                    let dx = (item.x - car.x).abs();
                    let dy = (item.y - car.y).abs();
                    if dx < car_hw + sq_h && dy < car_hh + sq_h {
                        if loss.is_none() {
                            let fx = (item.x + car.x) * 0.5;
                            let fy = (item.y + car.y) * 0.5;
                            loss = Some((LossReason::HitSquare { side: item.side }, (fx, fy)));
                        }
                    }
                }
            }
        }

        // Apply post-loop FX (keeps borrow checker clean).
        for (x, y, side, combo, hit_new_best) in collect_fx {
            self.cars[side.index()].pulse = 1.0;
            self.spawn_collect_burst(x, y, side, combo, hit_new_best);
        }

        if let Some(milestone_score) = speed_milestone {
            self.speed_flash = 1.0;
            self.popups.push(FloatingText {
                x: ROAD_W * 0.5,
                y: ROAD_H * 0.30,
                text: "FASTER!".to_string(),
                age: 0.0,
                max_age: 1.05,
                side: None,
                gold: true,
            });
            events.push(GameEvent::SpeedMilestone(milestone_score));
        }

        self.items
            .retain(|item| (!item.collected && item.y < ROAD_H + 100.0) || item.collect_anim < 1.0);

        if let Some((reason, pos)) = loss {
            self.trigger_game_over(reason, pos, events);
        }
    }

    fn trigger_game_over(
        &mut self,
        reason: LossReason,
        pos: (f32, f32),
        events: &mut Vec<GameEvent>,
    ) {
        self.state = GameState::GameOver;
        self.loss_reason = Some(reason);
        self.fail_pos = Some(pos);
        self.game_over_timer = 0.0;
        self.combo = 0;

        match reason {
            LossReason::HitSquare { side } => {
                self.shake_intensity = 18.0;
                self.spawn_crash_burst(pos.0, pos.1, side);
                events.push(GameEvent::Crashed);
            }
            LossReason::MissedCircle { side } => {
                self.shake_intensity = 8.0;
                self.ripples.push(Ripple {
                    x: pos.0,
                    y: pos.1,
                    start_r: CIRCLE_RADIUS,
                    end_r: CIRCLE_RADIUS * 3.8,
                    age: 0.0,
                    max_age: 0.85,
                    side: Some(side),
                    alert: true,
                });
                self.popups.push(FloatingText {
                    x: pos.0.clamp(70.0, ROAD_W - 70.0),
                    y: pos.1 - 36.0,
                    text: "MISSED!".to_string(),
                    age: 0.0,
                    max_age: 1.1,
                    side: Some(side),
                    gold: false,
                });
                events.push(GameEvent::Missed);
            }
        }
    }

    fn spawn_collect_burst(&mut self, x: f32, y: f32, side: Side, combo: u32, new_best: bool) {
        self.ripples.push(Ripple {
            x,
            y,
            start_r: CIRCLE_RADIUS * 0.7,
            end_r: CIRCLE_RADIUS * 2.5,
            age: 0.0,
            max_age: 0.34,
            side: Some(side),
            alert: false,
        });

        let count = if new_best { 26 } else { 14 };
        for i in 0..count {
            let angle = (i as f32 / count as f32) * std::f32::consts::TAU + self.rng.range(-0.2, 0.2);
            let spd = self.rng.range(90.0, if new_best { 360.0 } else { 250.0 });
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * spd,
                vy: angle.sin() * spd,
                size: self.rng.range(3.5, if new_best { 7.5 } else { 6.0 }),
                age: 0.0,
                max_age: self.rng.range(0.32, if new_best { 0.85 } else { 0.56 }),
                side: Some(side),
                gold: new_best && i % 2 == 0,
                square: false,
                angle: 0.0,
                v_angle: 0.0,
            });
        }

        let label = if new_best {
            "NEW BEST!".to_string()
        } else if combo > 0 && combo % 10 == 0 {
            format!("+1  {}!", combo)
        } else {
            "+1".to_string()
        };
        self.popups.push(FloatingText {
            x,
            y: y - 16.0,
            text: label,
            age: 0.0,
            max_age: if new_best { 1.15 } else { 0.62 },
            side: Some(side),
            gold: new_best,
        });
    }

    fn spawn_crash_burst(&mut self, x: f32, y: f32, side: Side) {
        self.ripples.push(Ripple {
            x,
            y,
            start_r: 12.0,
            end_r: 135.0,
            age: 0.0,
            max_age: 0.45,
            side: Some(side),
            alert: true,
        });
        for i in 0..32 {
            let angle = self.rng.range(0.0, std::f32::consts::TAU);
            let spd = self.rng.range(80.0, 440.0);
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * spd,
                vy: angle.sin() * spd,
                size: self.rng.range(4.0, 11.0),
                age: 0.0,
                max_age: self.rng.range(0.45, 0.95),
                side: Some(side),
                gold: i % 5 == 0,
                square: i % 3 == 0,
                angle: self.rng.range(0.0, std::f32::consts::TAU),
                v_angle: self.rng.range(-10.0, 10.0),
            });
        }
    }

    fn update_effects(&mut self, dt: f32, drift_y: f32) {
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += (p.vy + drift_y * 0.4) * dt;
            p.vx *= (-dt * 3.6).exp();
            p.vy *= (-dt * 3.6).exp();
            p.angle += p.v_angle * dt;
            p.age += dt;
        }
        self.particles.retain(|p| p.age < p.max_age);

        for r in &mut self.ripples {
            r.age += dt;
        }
        self.ripples.retain(|r| r.age < r.max_age);

        for f in &mut self.popups {
            f.y -= 52.0 * dt;
            f.age += dt;
        }
        self.popups.retain(|f| f.age < f.max_age);
    }
}

fn circle_intersects_rect(
    cx: f32,
    cy: f32,
    cr: f32,
    rx: f32,
    ry: f32,
    half_w: f32,
    half_h: f32,
) -> bool {
    let closest_x = cx.clamp(rx - half_w, rx + half_w);
    let closest_y = cy.clamp(ry - half_h, ry + half_h);
    let dx = cx - closest_x;
    let dy = cy - closest_y;
    dx * dx + dy * dy <= cr * cr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_sides_toggles_only_targeted_car() {
        let mut game = Game::new(0, 42);
        game.start_run();
        let mut events = Vec::new();
        assert_eq!(game.cars[0].local_lane, 0);
        assert_eq!(game.cars[1].local_lane, 1);

        game.switch_side(Side::Left, &mut events);
        assert_eq!(game.cars[0].local_lane, 1);
        assert_eq!(game.cars[1].local_lane, 1);
        assert!(events.contains(&GameEvent::SwitchedLane(Side::Left)));

        game.switch_side(Side::Right, &mut events);
        assert_eq!(game.cars[0].local_lane, 1);
        assert_eq!(game.cars[1].local_lane, 0);
    }

    #[test]
    fn collecting_circle_increments_score_and_best() {
        let mut game = Game::new(0, 7);
        game.start_run();
        // Place a circle directly on top of the left car.
        game.push_item(Side::Left, 0, ItemKind::Circle, CAR_Y);
        let mut events = Vec::new();
        game.update(0.016, &mut events);

        assert_eq!(game.score, 1);
        assert_eq!(game.best_score, 1);
        assert!(game.new_best_this_run);
        assert_eq!(game.state, GameState::Playing);
        assert!(events.iter().any(|e| matches!(e, GameEvent::Collected { .. })));
        assert!(events.contains(&GameEvent::NewBest));
    }

    #[test]
    fn hitting_square_triggers_game_over() {
        let mut game = Game::new(5, 99);
        game.start_run();
        game.push_item(Side::Right, 1, ItemKind::Square, CAR_Y);
        let mut events = Vec::new();
        game.update(0.016, &mut events);

        assert_eq!(game.state, GameState::GameOver);
        assert_eq!(
            game.loss_reason,
            Some(LossReason::HitSquare { side: Side::Right })
        );
        assert!(events.contains(&GameEvent::Crashed));
    }

    #[test]
    fn missing_circle_triggers_game_over() {
        let mut game = Game::new(5, 123);
        game.start_run();
        // Opposite lane circle far past the car's bumper.
        game.push_item(Side::Left, 1, ItemKind::Circle, CAR_Y + CAR_H);
        let mut events = Vec::new();
        game.update(0.016, &mut events);

        assert_eq!(game.state, GameState::GameOver);
        assert_eq!(
            game.loss_reason,
            Some(LossReason::MissedCircle { side: Side::Left })
        );
        assert!(events.contains(&GameEvent::Missed));
    }

    #[test]
    fn speed_scales_smoothly_and_is_bounded() {
        let s0 = compute_speed(0);
        let s25 = compute_speed(25);
        let s100 = compute_speed(100);
        let s500 = compute_speed(500);
        assert!(s0 < s25 && s25 < s100 && s100 < s500);
        assert!(s500 <= MAX_SPEED + 0.01);
    }

    #[test]
    fn pause_freezes_progress() {
        let mut game = Game::new(0, 1);
        game.start_run();
        game.push_item(Side::Left, 0, ItemKind::Square, 200.0);
        game.toggle_pause();
        let before_y = game.items[0].y;
        let mut events = Vec::new();
        game.update(0.05, &mut events);
        assert_eq!(game.state, GameState::Paused);
        assert_eq!(game.items[0].y, before_y);
    }
}
