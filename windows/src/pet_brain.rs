use crate::maths::{clamp, wrap_angle, Rng, PI};
use crate::pose::{Act, Animator};
use crate::sounds::SoundKind;
use crate::taskbar::TaskbarRail;
use crate::toys::Plaything;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetState {
    Patrol,
    Idle,
    Sit,
    Sleep,
    Wake,
    Play,
    Purr,
    Meow,
    ChaseYarn,
}

/// Interactive yarn ball bouncing along the top of the taskbar.
#[derive(Clone, Copy, Debug)]
pub struct TaskbarYarn {
    pub active: bool,
    pub x: f32,
    pub y_above: f32, // height above taskbar ground_y (>= 0)
    pub vx: f32,
    pub vy: f32,      // positive = upward
    pub spin: f32,
    pub life: f32,
}

impl Default for TaskbarYarn {
    fn default() -> Self {
        Self {
            active: false,
            x: 0.0,
            y_above: 0.0,
            vx: 0.0,
            vy: 0.0,
            spin: 0.0,
            life: 0.0,
        }
    }
}

impl TaskbarYarn {
    pub fn toss(&mut self, start_x: f32, dir: f32, scale: f32) {
        self.active = true;
        self.x = start_x;
        self.y_above = 140.0 * scale;
        self.vx = dir * 240.0 * scale;
        self.vy = 180.0 * scale;
        self.spin = 0.0;
        self.life = 0.0;
    }

    pub fn dismiss(&mut self) {
        self.active = false;
    }

    pub fn step(&mut self, dt: f32, rail: &TaskbarRail) {
        if !self.active {
            return;
        }
        self.life += dt;
        let s = rail.dpi_scale;
        let r = 16.0 * s;
        let gravity = 980.0 * s;

        self.vy -= gravity * dt;
        self.x += self.vx * dt;
        self.y_above += self.vy * dt;

        if self.y_above <= 0.0 {
            self.y_above = 0.0;
            if self.vy.abs() > 55.0 * s {
                self.vy = -self.vy * 0.56;
            } else {
                self.vy = 0.0;
            }
            // Rolling friction on the taskbar edge
            self.vx *= (-1.8 * dt).exp();
        } else {
            self.vx *= (-0.25 * dt).exp();
        }

        if self.x < rail.left + r {
            self.x = rail.left + r;
            self.vx = self.vx.abs() * 0.72;
        } else if self.x > rail.right - r {
            self.x = rail.right - r;
            self.vx = -self.vx.abs() * 0.72;
        }

        self.spin += (self.vx * dt) / r.max(1.0);
        if self.vx.abs() < 2.0 * s && self.y_above <= 0.1 {
            self.vx = 0.0;
        }
    }

    pub fn bat(&mut self, dir: f32, scale: f32) {
        self.vx = dir * 340.0 * scale;
        self.vy = 240.0 * scale;
    }
}

/// Autonomous taskbar desktop pet controller.
/// Drives patrol walking, sitting, curling up to sleep, waking/stretching,
/// playing with toys, chasing the tossed yarn ball, and reacting to clicks/hover.
pub struct PetBrain {
    pub state: PetState,
    pub x: f32,
    pub vx: f32,
    pub target_x: f32,
    pub state_timer: f32,
    pub state_duration: f32,
    pub anim: Animator,
    pub yarn: TaskbarYarn,
    pub size_scale: f32, // user size multiplier (default 0.62 -> ~148px wide cat)
    sound_cue: Option<SoundKind>,
    bat_cooldown: f32,
    rng: Rng,
}

impl PetBrain {
    pub fn new(rail: &TaskbarRail, seed: u64) -> Self {
        let mut rng = Rng::from_seed(seed);
        let start_x = rail.left + rail.width() * 0.35;
        let target_x = rail.clamp_x(start_x + 260.0 * rail.dpi_scale);
        let mut anim = Animator::new(seed ^ 0xA5A5_5A5A);
        anim.heading = 0.0; // facing right
        anim.play(Act::Walk, true);
        let dur = rng.range(5.0, 9.0);
        Self {
            state: PetState::Patrol,
            x: start_x,
            vx: 0.0,
            target_x,
            state_timer: 0.0,
            state_duration: dur,
            anim,
            yarn: TaskbarYarn::default(),
            size_scale: 0.62,
            sound_cue: None,
            bat_cooldown: 0.0,
            rng,
        }
    }

    pub fn take_sound_cue(&mut self) -> Option<SoundKind> {
        self.sound_cue.take()
    }

    pub fn effective_scale(&self, rail: &TaskbarRail) -> f32 {
        rail.dpi_scale * self.size_scale
    }

    /// Triggered when the user left-clicks the cat.
    pub fn on_click(&mut self) {
        match self.state {
            PetState::Sleep => {
                self.enter_state(PetState::Wake, None);
            }
            PetState::Purr => {
                self.enter_state(PetState::Meow, None);
            }
            _ => {
                if self.rng.next_f32() < 0.65 {
                    self.enter_state(PetState::Purr, None);
                } else {
                    self.enter_state(PetState::Meow, None);
                }
            }
        }
    }

    /// Force the pet into a specific activity from the tray / right-click menu.
    pub fn command_patrol(&mut self, rail: &TaskbarRail) {
        self.yarn.dismiss();
        self.pick_patrol_target(rail);
        let dur = self.rng.range(6.0, 12.0);
        self.enter_state(PetState::Patrol, Some(dur));
    }

    pub fn command_sleep(&mut self) {
        self.yarn.dismiss();
        let dur = self.rng.range(24.0, 48.0);
        self.enter_state(PetState::Sleep, Some(dur));
    }

    pub fn command_play(&mut self, toy: Option<Plaything>) {
        self.yarn.dismiss();
        self.anim.toy = toy.unwrap_or_else(|| {
            let idx = self.rng.usize(Plaything::ALL.len());
            Plaything::ALL[idx]
        });
        let dur = self.rng.range(10.0, 18.0);
        self.enter_state(PetState::Play, Some(dur));
    }

    pub fn command_toss_yarn(&mut self, rail: &TaskbarRail) {
        if self.yarn.active {
            self.yarn.dismiss();
            if self.state == PetState::ChaseYarn {
                self.enter_state(PetState::Idle, Some(2.0));
            }
            return;
        }
        let dir = if self.x > rail.left + rail.width() * 0.5 {
            -1.0
        } else {
            1.0
        };
        let drop_x = rail.clamp_x(self.x + dir * 180.0 * rail.dpi_scale);
        self.yarn.toss(drop_x, dir, rail.dpi_scale);
        self.enter_state(PetState::ChaseYarn, Some(22.0));
    }

    fn enter_state(&mut self, next: PetState, duration: Option<f32>) {
        self.state = next;
        self.state_timer = 0.0;
        self.state_duration = duration.unwrap_or(match next {
            PetState::Patrol => self.rng.range(5.0, 11.0),
            PetState::Idle => self.rng.range(2.2, 4.5),
            PetState::Sit => self.rng.range(4.5, 9.5),
            PetState::Sleep => self.rng.range(16.0, 32.0),
            PetState::Wake => 0.95,
            PetState::Play => self.rng.range(8.0, 14.0),
            PetState::Purr => 2.2,
            PetState::Meow => 1.15,
            PetState::ChaseYarn => 20.0,
        });

        let act = match next {
            PetState::Patrol => Act::Walk,
            PetState::Idle => Act::Idle,
            PetState::Sit => Act::Sit,
            PetState::Sleep => Act::Sleep,
            PetState::Wake => Act::Wake,
            PetState::Play => Act::Play,
            PetState::Purr => Act::Purr,
            PetState::Meow => Act::Meow,
            PetState::ChaseYarn => Act::Run,
        };
        match next {
            PetState::Purr => self.sound_cue = Some(SoundKind::Purr),
            PetState::Meow => self.sound_cue = Some(SoundKind::Meow),
            _ => {}
        }
        self.anim.play(act, true);
    }

    fn pick_patrol_target(&mut self, rail: &TaskbarRail) {
        let min_step = 140.0 * rail.dpi_scale;
        let max_step = (rail.width() * 0.45).max(min_step + 40.0);
        let dir = if self.x - rail.left < min_step {
            1.0
        } else if rail.right - self.x < min_step {
            -1.0
        } else if self.rng.next_f32() < 0.5 {
            1.0
        } else {
            -1.0
        };
        let dist = self.rng.range(min_step, max_step);
        self.target_x = rail.clamp_x(self.x + dir * dist);
    }

    fn choose_next_autonomous_state(&mut self, rail: &TaskbarRail) {
        let r = self.rng.next_f32();
        match self.state {
            PetState::Patrol => {
                if r < 0.35 {
                    self.enter_state(PetState::Sit, None);
                } else if r < 0.62 {
                    let idx = self.rng.usize(Plaything::ALL.len());
                    self.anim.toy = Plaything::ALL[idx];
                    self.enter_state(PetState::Play, None);
                } else if r < 0.85 {
                    self.enter_state(PetState::Idle, None);
                } else {
                    self.enter_state(PetState::Sleep, None);
                }
            }
            PetState::Idle | PetState::Sit => {
                if r < 0.45 {
                    self.pick_patrol_target(rail);
                    self.enter_state(PetState::Patrol, None);
                } else if r < 0.72 {
                    self.enter_state(PetState::Sleep, None);
                } else {
                    let idx = self.rng.usize(Plaything::ALL.len());
                    self.anim.toy = Plaything::ALL[idx];
                    self.enter_state(PetState::Play, None);
                }
            }
            PetState::Sleep => {
                self.enter_state(PetState::Wake, None);
            }
            PetState::Wake | PetState::Play | PetState::Purr | PetState::Meow | PetState::ChaseYarn => {
                self.pick_patrol_target(rail);
                self.enter_state(PetState::Patrol, None);
            }
        }
    }

    fn steer_heading(&mut self, desired_heading: f32, dt: f32) {
        let diff = wrap_angle(desired_heading - self.anim.heading);
        let max_turn = 7.5 * dt;
        let step = clamp(diff, -max_turn, max_turn);
        self.anim.heading = wrap_angle(self.anim.heading + step);
        self.anim.turn_rate = step / dt.max(0.001);
    }

    /// Advance the pet brain, yarn ball physics, and pose animator by `dt` seconds.
    /// `cursor_x` / `cursor_y` are optional physical screen coordinates for subtle head tracking.
    pub fn step(&mut self, dt: f32, rail: &TaskbarRail, cursor: Option<(f32, f32)>) {
        let dt = dt.clamp(0.001, 0.05);
        self.state_timer += dt;
        if self.bat_cooldown > 0.0 {
            self.bat_cooldown = (self.bat_cooldown - dt).max(0.0);
        }

        self.x = rail.clamp_x(self.x);
        self.yarn.step(dt, rail);

        // Subtle head gaze towards cursor when sitting or idling near the taskbar
        if let Some((cx, cy)) = cursor {
            let dx = cx - self.x;
            let dy = (rail.ground_y - cy).abs();
            if dy < 260.0 * rail.dpi_scale && dx.abs() < 360.0 * rail.dpi_scale {
                let want = clamp(dx / (220.0 * rail.dpi_scale), -0.4, 0.4);
                self.anim.look_yaw_offset += (want - self.anim.look_yaw_offset) * (1.0 - (-6.0 * dt).exp());
            } else {
                self.anim.look_yaw_offset *= (-4.0 * dt).exp();
            }
        }

        let prev_vx = self.vx;

        match self.state {
            PetState::Patrol => {
                let dx = self.target_x - self.x;
                let walk_speed = 76.0 * rail.dpi_scale;
                if dx.abs() < 12.0 * rail.dpi_scale || self.state_timer >= self.state_duration {
                    self.vx = 0.0;
                    self.choose_next_autonomous_state(rail);
                } else {
                    let dir = dx.signum();
                    let desired_heading = if dir >= 0.0 { -0.22 } else { -PI + 0.22 };
                    self.steer_heading(desired_heading, dt);
                    self.vx = dir * walk_speed;
                    self.x = rail.clamp_x(self.x + self.vx * dt);
                    self.anim.gait = 1.45;
                    self.anim.play(Act::Walk, false);
                }
            }
            PetState::ChaseYarn => {
                if !self.yarn.active {
                    self.vx = 0.0;
                    self.choose_next_autonomous_state(rail);
                } else {
                    let dx = self.yarn.x - self.x;
                    let reach = 42.0 * self.effective_scale(rail);
                    let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                    let desired_heading = if dir >= 0.0 { -0.18 } else { -PI + 0.18 };
                    self.steer_heading(desired_heading, dt);

                    if dx.abs() <= reach && self.yarn.y_above < 48.0 * rail.dpi_scale && self.bat_cooldown <= 0.0 {
                        self.vx *= 0.2;
                        self.anim.play(if dir > 0.0 { Act::RightPaw } else { Act::LeftPaw }, true);
                        let bounce_dir = if self.yarn.x > rail.left + rail.width() * 0.8 {
                            -1.0
                        } else if self.yarn.x < rail.left + rail.width() * 0.2 {
                            1.0
                        } else {
                            dir
                        };
                        self.yarn.bat(bounce_dir, rail.dpi_scale);
                        self.sound_cue = Some(SoundKind::Tap);
                        self.bat_cooldown = 0.55;
                    } else if dx.abs() > reach * 0.8 {
                        let run_speed = 210.0 * rail.dpi_scale;
                        self.vx = dir * run_speed;
                        self.x = rail.clamp_x(self.x + self.vx * dt);
                        self.anim.gait = 2.6;
                        if self.anim.act != Act::LeftPaw && self.anim.act != Act::RightPaw || self.anim.finished() {
                            self.anim.play(Act::Run, false);
                        }
                    } else {
                        self.vx *= (-10.0 * dt).exp();
                        if self.anim.finished() {
                            self.anim.play(Act::Idle, false);
                        }
                    }

                    if self.yarn.life > 28.0 {
                        self.yarn.dismiss();
                        self.choose_next_autonomous_state(rail);
                    }
                }
            }
            PetState::Wake | PetState::Purr | PetState::Meow => {
                self.vx *= (-12.0 * dt).exp();
                self.anim.turn_rate = 0.0;
                if self.anim.finished() || self.state_timer >= self.state_duration {
                    self.choose_next_autonomous_state(rail);
                }
            }
            PetState::Idle | PetState::Sit | PetState::Sleep | PetState::Play => {
                self.vx *= (-12.0 * dt).exp();
                // Slightly face viewer at a cute 3/4 angle while sitting/sleeping/playing
                let rest_heading = if self.anim.heading.cos() >= 0.0 {
                    -0.55
                } else {
                    -PI + 0.55
                };
                self.steer_heading(rest_heading, dt);
                if self.state_timer >= self.state_duration {
                    self.choose_next_autonomous_state(rail);
                }
            }
        }

        self.anim.push = clamp((self.vx - prev_vx) / (400.0 * rail.dpi_scale.max(0.5)), -1.0, 1.0);
        self.anim.step(dt);
    }

    pub fn is_quiet(&self) -> bool {
        self.state == PetState::Sleep && self.state_timer > 2.5 && !self.yarn.active
    }
}
