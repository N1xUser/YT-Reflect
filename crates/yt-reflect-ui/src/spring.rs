#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub const fn new(value: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    pub const fn bouncy(value: f32) -> Self {
        Self::new(value, 360.0, 19.0)
    }

    pub const fn snappy(value: f32) -> Self {
        Self::new(value, 520.0, 26.0)
    }

    pub const fn smooth(value: f32) -> Self {
        Self::new(value, 260.0, 32.0)
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.002 && self.velocity.abs() < 0.02
    }

    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return !self.is_settled();
        }
        let steps = ((dt / 0.004).ceil() as u32).clamp(1, 16);
        let h = dt / steps as f32;
        for _ in 0..steps {
            let force = -self.stiffness * (self.value - self.target) - self.damping * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
        }
        if (self.value - self.target).abs() < 0.002 && self.velocity.abs() < 0.02 {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

pub const SPLASH_DURATION: f32 = 1.25;

#[derive(Clone, Copy, Debug)]
pub struct UiAnimState {
    pub sidebar_w: Spring,
    pub route_pop: Spring,
    pub context_pop: Spring,
    pub drawer_open: Spring,
    pub drawer_tab_pop: Spring,
    pub now_playing_pop: Spring,
    pub art_pop: Spring,
    pub lyrics_scroll: Spring,
    pub lyrics_active_pop: Spring,
    pub hover_x: Spring,
    pub hover_y: Spring,
    pub hover_w: Spring,
    pub hover_h: Spring,
    pub hover_r: Spring,
    pub hover_alpha: Spring,
    pub hover_seeded: bool,
    pub mode_slide: Spring,
    pub vinyl_angle: f32,
    pub wave_phase: f32,
    pub splash_elapsed: f32,
}

impl Default for UiAnimState {
    fn default() -> Self {
        Self {
            sidebar_w: Spring::bouncy(crate::ui::SIDEBAR_W),
            route_pop: Spring::bouncy(1.0),
            context_pop: Spring::bouncy(1.0),
            drawer_open: Spring::new(0.0, 290.0, 17.5),
            drawer_tab_pop: Spring::new(1.0, 340.0, 17.0),
            now_playing_pop: Spring::new(1.0, 280.0, 17.5),
            art_pop: Spring::new(1.0, 320.0, 16.5),
            lyrics_scroll: Spring::new(0.0, 230.0, 17.0),
            lyrics_active_pop: Spring::new(1.0, 340.0, 16.0),
            hover_x: Spring::new(0.0, 340.0, 22.0),
            hover_y: Spring::new(0.0, 340.0, 22.0),
            hover_w: Spring::new(0.0, 340.0, 22.0),
            hover_h: Spring::new(0.0, 340.0, 22.0),
            hover_r: Spring::new(14.0, 340.0, 24.0),
            hover_alpha: Spring::new(0.0, 380.0, 26.0),
            hover_seeded: false,
            mode_slide: Spring::new(0.0, 260.0, 23.0),
            vinyl_angle: 0.0,
            wave_phase: 0.0,
            splash_elapsed: SPLASH_DURATION,
        }
    }
}

impl UiAnimState {
    pub fn set_sidebar_collapsed(&mut self, collapsed: bool) {
        self.sidebar_w.set_target(if collapsed {
            crate::ui::SIDEBAR_RAIL_W
        } else {
            crate::ui::SIDEBAR_W
        });
    }

    pub fn set_drawer_open(&mut self, open: bool) {
        let was_closed = self.drawer_open.target < 0.5;
        self.drawer_open.set_target(if open { 1.0 } else { 0.0 });
        if open && was_closed {
            self.drawer_open.velocity = self.drawer_open.velocity.max(2.6);
        }
    }

    pub fn set_hover_target(&mut self, target: Option<(f32, f32, f32, f32, f32)>) {
        if let Some((x, y, w, h, r)) = target {
            if !self.hover_seeded || self.hover_alpha.value < 0.06 {
                self.hover_x.snap(x);
                self.hover_y.snap(y);
                self.hover_w.snap(w);
                self.hover_h.snap(h);
                self.hover_r.snap(r);
                self.hover_seeded = true;
            } else {
                self.hover_x.set_target(x);
                self.hover_y.set_target(y);
                self.hover_w.set_target(w);
                self.hover_h.set_target(h);
                self.hover_r.set_target(r);
            }
            self.hover_alpha.set_target(1.0);
        } else {
            self.hover_alpha.set_target(0.0);
        }
    }

    pub fn clear_hover(&mut self) {
        self.hover_alpha.snap(0.0);
        self.hover_seeded = false;
    }

    pub fn trigger_route_bounce(&mut self) {
        self.route_pop.value = 0.0;
        self.route_pop.velocity = 4.2;
        self.route_pop.target = 1.0;
    }

    pub fn trigger_context_pop(&mut self) {
        self.context_pop.value = 0.0;
        self.context_pop.velocity = 5.4;
        self.context_pop.target = 1.0;
    }

    pub fn trigger_drawer_tab_bounce(&mut self) {
        self.drawer_tab_pop.value = 0.0;
        self.drawer_tab_pop.velocity = 4.6;
        self.drawer_tab_pop.target = 1.0;
    }

    pub fn trigger_now_playing_bounce(&mut self) {
        self.now_playing_pop.value = 0.0;
        self.now_playing_pop.velocity = 3.8;
        self.now_playing_pop.target = 1.0;
    }

    pub fn trigger_art_bounce(&mut self) {
        self.art_pop.value = 0.86;
        self.art_pop.velocity = 2.4;
        self.art_pop.target = 1.0;
    }

    pub fn trigger_mode_slide(&mut self, dir: f32) {
        self.mode_slide.value = dir.clamp(-1.0, 1.0);
        self.mode_slide.velocity = -dir * 1.4;
        self.mode_slide.target = 0.0;
    }

    pub fn trigger_lyrics_line_bounce(&mut self) {
        self.lyrics_active_pop.value = 0.0;
        self.lyrics_active_pop.velocity = 5.0;
        self.lyrics_active_pop.target = 1.0;
    }

    pub fn trigger_startup_splash(&mut self) {
        self.splash_elapsed = 0.0;
    }

    pub fn splash_opacity(&self) -> f32 {
        if self.splash_elapsed >= SPLASH_DURATION {
            return 0.0;
        }
        let hold_end = 0.70;
        if self.splash_elapsed <= hold_end {
            return 1.0;
        }
        let t = ((self.splash_elapsed - hold_end) / (SPLASH_DURATION - hold_end)).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    pub fn splash_logo_opacity(&self) -> f32 {
        if self.splash_elapsed >= SPLASH_DURATION {
            return 0.0;
        }
        let intro = 0.24;
        if self.splash_elapsed < intro {
            let t = (self.splash_elapsed / intro).clamp(0.0, 1.0);
            0.82 + 0.18 * (t * t * (3.0 - 2.0 * t))
        } else {
            1.0
        }
    }

    pub fn splash_logo_scale(&self) -> f32 {
        let intro = 0.24;
        let hold_end = 0.70;
        if self.splash_elapsed < intro {
            let t = (self.splash_elapsed / intro).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            0.90 + 0.10 * ease
        } else if self.splash_elapsed <= hold_end {
            1.0
        } else {
            let t =
                ((self.splash_elapsed - hold_end) / (SPLASH_DURATION - hold_end)).clamp(0.0, 1.0);
            let ease = t * t * (3.0 - 2.0 * t);
            1.0 + 0.08 * ease
        }
    }

    pub fn tick(&mut self, dt: f32, playing: bool) -> bool {
        let mut active = false;
        if self.splash_elapsed < SPLASH_DURATION {
            self.splash_elapsed = (self.splash_elapsed + dt.clamp(0.0, 0.05)).min(SPLASH_DURATION);
            active = true;
        }
        active |= self.sidebar_w.step(dt);
        active |= self.route_pop.step(dt);
        active |= self.context_pop.step(dt);
        active |= self.drawer_open.step(dt);
        active |= self.drawer_tab_pop.step(dt);
        active |= self.now_playing_pop.step(dt);
        active |= self.art_pop.step(dt);
        active |= self.lyrics_scroll.step(dt);
        active |= self.lyrics_active_pop.step(dt);
        active |= self.hover_x.step(dt);
        active |= self.hover_y.step(dt);
        active |= self.hover_w.step(dt);
        active |= self.hover_h.step(dt);
        active |= self.hover_r.step(dt);
        active |= self.hover_alpha.step(dt);
        active |= self.mode_slide.step(dt);
        if self.hover_alpha.value < 0.01 && self.hover_alpha.target <= 0.0 {
            self.hover_seeded = false;
        }
        if playing {
            self.wave_phase = (self.wave_phase + dt * 4.5) % std::f32::consts::TAU;
            self.vinyl_angle = (self.vinyl_angle + dt * 0.7) % std::f32::consts::TAU;
            active = true;
        }
        active
    }
}
