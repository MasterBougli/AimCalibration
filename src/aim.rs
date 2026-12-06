use macroquad::prelude::*;
use macroquad::rand::gen_range;

pub const EYE: Vec3 = Vec3::new(0.0, 1.7, 0.0);
/// Zoom appliqué tant que le clic droit est maintenu.
pub const ADS_ZOOM: f32 = 1.5;
pub const FLICK_TARGETS: u32 = 12;
pub const TRACK_DURATION: f32 = 8.0;
const TARGET_DIST: f32 = 12.0;
// Le parcours alterne traversées horizontales, verticales et diagonales.
fn track_destination(sector: usize, half: f32, vertical: bool, radius: f32) -> Vec2 {
    if !vertical {
        return vec2(if sector % 2 == 0 { half * radius } else { -half * radius }, 5.0);
    }
    let order = [0, 4, 1, 5, 2, 6, 3, 7];
    let angle = order[sector % 8] as f32 * std::f32::consts::FRAC_PI_4;
    let height = (half * 0.55).min(26.0);
    vec2(angle.cos() * half * radius, height - 4.0 + angle.sin() * height * radius)
}

fn follow_credit(grace: f32, gaze: Vec2, travel: Vec2, dt: f32) -> f32 {
    if gaze.dot(travel) > 0.0 { 0.15 } else { (grace - dt).max(0.0) }
}

// Four continuous sections: lateral sweep, fore/aft sweep, arc and zigzag.
fn discovery_track(progress: f32, mirror: f32) -> (usize, Vec2) {
    let t = progress.clamp(0.0, 1.0) * 4.0;
    let section = (t as usize).min(3);
    let u = t - section as f32;
    let wave = |v: f32| (v * std::f32::consts::TAU).sin();
    let p = match section {
        0 => vec2(15.0 * wave(u), 0.0),
        1 => vec2(0.0, 12.0 * wave(u)),
        2 => vec2(12.0 * wave(u), 7.0 * (1.0 - (u * std::f32::consts::TAU).cos())),
        _ => {
            let points = [Vec2::ZERO, vec2(8.0, 6.0), vec2(16.0, -6.0), vec2(24.0, 6.0), vec2(32.0, -6.0)];
            let i = ((u * 4.0) as usize).min(3);
            points[i].lerp(points[i + 1], u * 4.0 - i as f32)
        }
    };
    (section, vec2(p.x * mirror, 5.0 + p.y))
}

fn flick_path(trace: &[(f64, f32, f32)], origin: Vec2, axis: Vec2, span: f32) -> (f32, f32, f32) {
    let mut previous = origin;
    let (mut length, mut backwards, mut lateral, mut max_offset) = (0.0, 0.0, 0.0, 0.0_f32);
    for &(_, x, y) in trace {
        let point = vec2(x, y);
        let delta = point - previous;
        if delta.length_squared() < 0.01 { continue; }
        length += delta.length();
        backwards += (-axis.dot(delta)).max(0.0);
        lateral += axis.perp_dot(delta).abs();
        max_offset = max_offset.max(axis.perp_dot(point - origin).abs());
        previous = point;
    }
    // Discount one outward-and-return lateral arc before counting repeated deviations.
    ((length - previous.distance(origin)).max(0.0) / span, backwards / span,
        (lateral - 2.0 * max_offset).max(0.0) / span)
}

#[derive(PartialEq, Clone, Copy)]
pub enum TestKind {
    /// 12 cibles flick puis 8 s de tracking, pour comparer deux sensibilités.
    Calibration,
    /// Flick puis tracking, la sensibilité change pendant le jeu jusqu'à se stabiliser.
    Live,
    Flick,
    Tracking,
    /// Petites corrections : les cibles apparaissent près du viseur.
    Micro,
    /// Deux cibles, il faut les toucher en alternance.
    Switching,
    /// La cible apparaît après un délai aléatoire : on mesure le temps de réaction.
    Reflex,
    /// La cible sort brièvement de derrière un mur.
    Peek,
    /// Flick qui s'arrête quand le niveau récent est retrouvé.
    Warmup,
    /// Manche à réglage fixe pour comparer à l'aveugle la sensibilité trouvée et une variante.
    Confirm,
    /// Le viseur dérive, puis une cible apparaît : il faut corriger en plein mouvement.
    Duel,
    /// La cible strafe et s'arrête. Le tir ne compte que pendant l'arrêt.
    Counter,
}

/// Rayon de la cible (à 12 m).
pub const SIZES: &[(&str, f32)] = &[
    ("Très grande", 0.30),
    ("Grande", 0.225),
    ("Normale", 0.175),
    ("Petite", 0.0875),
    ("Minuscule", 0.04),
];
/// Multiplicateur de vitesse de la cible de tracking.
pub const SPEEDS: &[(&str, f32)] = &[("Lente", 0.6), ("Normale", 1.0), ("Rapide", 1.5), ("Très rapide", 2.1)];
/// Dérive latérale des cibles de flick, en degrés par seconde.
pub const MOTIONS: &[(&str, f32)] = &[("Immobiles", 0.0), ("Lentes", 8.0), ("Rapides", 20.0)];
/// Temps avant qu'une cible de flick disparaisse, en secondes (0 = illimité).
pub const LIFETIMES: &[(&str, f32)] = &[("Illimitée", 0.0), ("2 s", 2.0), ("1,2 s", 1.2), ("0,8 s", 0.8)];
/// Demi-largeur horizontale de la zone d'apparition, en degrés.
pub const ZONES: &[(&str, f32)] = &[("Étroite", 25.0), ("Normale", 50.0), ("Large", 80.0)];
pub const DURATIONS: &[(&str, f32)] = &[("30 s", 30.0), ("60 s", 60.0), ("90 s", 90.0), ("2 min", 120.0)];
pub const PRESETS: &[&str] = &["Facile", "Normal", "Difficile", "Expert"];
pub const NORMAL: usize = 1;
pub const DEFAULT_DURATION: usize = 1;

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    pub size: usize,
    pub speed: usize,
    pub motion: usize,
    pub lifetime: usize,
    pub zone: usize,
    pub vertical: bool,
    pub duration: usize,
    /// Silhouette avec une tête : un tir à la tête compte comme un headshot.
    pub humanoid: bool,
}

impl Settings {
    pub fn preset(preset: usize, duration: usize) -> Self {
        let p = preset.min(PRESETS.len() - 1);
        Self {
            size: [1, 2, 3, 4][p],
            speed: [0, 1, 2, 3][p],
            motion: [0, 0, 1, 2][p],
            lifetime: [0, 0, 2, 3][p],
            zone: [0, 1, 1, 2][p],
            vertical: true,
            humanoid: p >= 2,
            duration,
        }
    }

    pub fn matching_preset(&self) -> Option<usize> {
        (0..PRESETS.len()).find(|&p| Self::preset(p, self.duration) == *self)
    }

    fn radius(&self) -> f32 {
        SIZES[self.size].1
    }

    fn duration_secs(&self) -> f32 {
        DURATIONS[self.duration].1
    }

    fn yaw_half(&self) -> f32 {
        ZONES[self.zone].1
    }

    fn pitch_range(&self) -> (f32, f32) {
        let yaw = self.yaw_half();
        (-0.12 * yaw, 6.0 + 0.2 * yaw)
    }
}

pub fn direction(yaw_deg: f32, pitch_deg: f32) -> Vec3 {
    let (y, p) = (yaw_deg.to_radians(), pitch_deg.to_radians());
    vec3(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos())
}

fn target_at(yaw: f32, pitch: f32) -> Vec3 {
    EYE + direction(yaw, pitch) * TARGET_DIST
}

/// Nombre minimal de gestes dirigés avant de proposer une comparaison à l'aveugle.
pub const MIN_CALIBRATION_FLICKS: u32 = 5;

fn directed_flick(reach: f32, distance: f32) -> bool {
    reach * distance >= 0.6
}

/// Regroupe les déplacements reçus par image en fenêtres de 50 ms.
#[derive(Default)]
struct FineMotion {
    elapsed: f32,
    counts: Vec2,
}

impl FineMotion {
    fn observe(&mut self, counts: Vec2, dt: f32, step: Vec2, radius: f32, stats: &mut Stats) {
        let mut left = dt;
        while left > 0.000001 {
            let part = left.min(0.05 - self.elapsed);
            self.counts += counts.abs() * (part / dt);
            self.elapsed += part;
            left -= part;
            if self.elapsed >= 0.049999 {
                let active = self.counts.max_element() >= 0.5;
                if active {
                    stats.fine_windows += 1;
                    // Évaluer les axes qui contribuent réellement au geste.
                    if [(self.counts.x, step.x), (self.counts.y, step.y)].iter()
                        .any(|&(n, angle)| n >= self.counts.max_element() * 0.5 && n <= 4.01 && angle > radius * 0.05)
                    {
                        stats.coarse_steps += 1;
                    }
                }
                *self = Self::default();
            }
        }
    }
}

#[derive(Default)]
struct PursuitOnset {
    elapsed: f32,
    progress: f32,
    started: bool,
}

impl PursuitOnset {
    fn advance(&mut self, gaze: Vec2, travel: Vec2, dt: f32) -> Option<f32> {
        if self.started { return None; }
        self.elapsed += dt;
        self.progress = (self.progress + gaze.dot(travel.normalize_or_zero())).max(0.0);
        if self.progress < 0.6 { return None; }
        self.started = true;
        Some(self.elapsed * 1000.0)
    }
}

#[derive(Clone, Default)]
pub struct Stats {
    pub calibration_flicks: u32,
    pub shots: u32,
    pub hits: u32,
    pub headshots: u32,
    /// Tirs déclenchés avant l'apparition de la cible, en mode réflexes.
    pub false_starts: u32,
    /// Cibles de flick disparues avant d'avoir été touchées.
    pub expired: u32,
    pub flick_ms: Vec<f32>,
    pub click_reaction_ms: Vec<f32>,
    pub movement_to_hit_ms: Vec<f32>,
    pub track_on: f32,
    pub track_total: f32,
    pub follow_samples: u32,
    pub slow_samples: u32,
    pub fast_samples: u32,
    pub fine_windows: u32,
    pub reaction_ms: Vec<f32>,
    pub first_stroke_ms: Vec<f32>,
    pub adjustment_ms: Vec<f32>,
    pub coarse_steps: u32,
    /// Sommes des mesures de trajectoire, divisées par `traces`.
    pub overshoot: f32,
    pub tremor: f32,
    pub correction_ms: f32,
    pub traces: u32,
    pub path_excess: f32,
    pub path_backwards: f32,
    pub path_zigzag: f32,
    pub pursuit_error_time: [f32; 4],
    pub pursuit_duration: [f32; 4],
    /// Somme des écarts au moment du clic : positif = trop à droite / trop haut.
    pub bias_yaw: f32,
    pub bias_pitch: f32,
    pub bias_n: u32,
    pub short_hits: u32,
    pub short_shots: u32,
    pub long_hits: u32,
    pub long_shots: u32,
    /// Écart du viseur au moment du clic, en degrés : (yaw, pitch), positif = droite / haut.
    pub impacts: Vec<(f32, f32)>,
}

impl Stats {
    pub fn trial_score(&self) -> Option<f32> {
        Some(self.trial_components()?.iter().sum())
    }

    pub fn trial_components(&self) -> Option<[f32; 6]> {
        if self.hits < 5 || self.traces < 4 || self.follow_samples < 4 {
            return None;
        }
        let spread = Self::time_spread(&self.movement_to_hit_ms)?;
        let movement = self.movement_to_hit_ms.iter().sum::<f32>() / self.movement_to_hit_ms.len() as f32;
        let latency = 600.0 / (600.0 + movement);
        let correction = self.adjustment_ms.iter().sum::<f32>() / self.adjustment_ms.len().max(1) as f32;
        let path_cost = (self.path_excess + self.path_backwards + self.path_zigzag) / self.traces as f32;
        let control = 1.0 / (1.0 + self.avg_overshoot() / 2.0 + self.avg_tremor() + correction / 500.0 + path_cost);
        let consistency = 300.0 / (300.0 + spread);
        let mean_error = self.impacts.iter().map(|(x, y)| x.hypot(*y)).sum::<f32>()
            / self.impacts.len().max(1) as f32;
        let placement = 1.0 / (1.0 + mean_error / 2.0);
        let mut tracking = self.tracking_pct() / 100.0;
        if self.pursuit_duration.iter().all(|&t| t > 0.0) {
            let proximity: f32 = (0..4).map(|i| 1.0 / (1.0 + self.pursuit_error_time[i] / self.pursuit_duration[i])).sum::<f32>() / 4.0;
            tracking = tracking * 0.8 + proximity * 0.2;
        }
        Some([35.0 * self.accuracy(), 30.0 * tracking,
            15.0 * latency, 10.0 * control, 5.0 * placement, 5.0 * consistency])
    }

    pub fn tracking_sensitivity_factor(&self) -> Option<f32> {
        if self.follow_samples < 8 {
            return None;
        }
        let majority = self.follow_samples as f32 * 0.65;
        Some(if self.slow_samples as f32 >= majority {
            1.05
        } else if self.fast_samples as f32 >= majority {
            0.95
        } else {
            1.0
        })
    }

    pub fn try_finer_dpi(&self) -> bool {
        self.fine_windows >= 30 && self.coarse_steps as f32 >= self.fine_windows as f32 * 0.5
    }

    pub fn accuracy(&self) -> f32 {
        if self.shots == 0 {
            0.0
        } else {
            self.hits as f32 / self.shots as f32
        }
    }

    pub fn avg_flick_ms(&self) -> f32 {
        if self.flick_ms.is_empty() {
            0.0
        } else {
            self.flick_ms.iter().sum::<f32>() / self.flick_ms.len() as f32
        }
    }

    /// 100 points pour 100 % de précision à 600 ms par cible.
    pub fn flick_score(&self) -> f32 {
        let avg = self.avg_flick_ms();
        if avg <= 0.0 {
            return 0.0;
        }
        (self.accuracy() * 100.0 * 600.0 / avg).min(150.0)
    }

    pub fn avg_overshoot(&self) -> f32 {
        if self.traces == 0 { 0.0 } else { self.overshoot / self.traces as f32 }
    }

    pub fn avg_tremor(&self) -> f32 {
        if self.traces == 0 { 0.0 } else { self.tremor / self.traces as f32 }
    }

    pub fn avg_correction(&self) -> f32 {
        if self.traces == 0 { 0.0 } else { self.correction_ms / self.traces as f32 }
    }

    /// Écart entre le quart des flicks les plus rapides et le quart des plus lents.
    pub fn spread_ms(&self) -> Option<f32> {
        Self::time_spread(&self.flick_ms)
    }

    fn time_spread(samples: &[f32]) -> Option<f32> {
        if samples.len() < 4 {
            return None;
        }
        let mut times = samples.to_vec();
        times.sort_by(f32::total_cmp);
        let quarter = (times.len() / 4).max(1);
        let fast = times[..quarter].iter().sum::<f32>() / quarter as f32;
        let slow = times[times.len() - quarter..].iter().sum::<f32>() / quarter as f32;
        Some(slow - fast)
    }

    pub fn tracking_pct(&self) -> f32 {
        if self.track_total <= 0.0 {
            0.0
        } else {
            self.track_on / self.track_total * 100.0
        }
    }

    pub fn score(&self) -> f32 {
        0.5 * (self.flick_score() + self.tracking_pct())
    }

    /// Score des exercices de clic : précision, volume, et bonus de headshots.
    pub fn click_score(&self) -> f32 {
        self.hits as f32 * self.accuracy() * 100.0 + self.headshots as f32 * 25.0
    }

    pub fn training_score(&self, kind: TestKind) -> f32 {
        match kind {
            TestKind::Tracking => self.tracking_pct() * 100.0,
            TestKind::Reflex => {
                let avg = self.avg_flick_ms();
                if avg <= 0.0 { 0.0 } else { self.hits as f32 * (400.0 / avg) * self.accuracy() * 100.0 }
            }
            TestKind::Calibration => self.score(),
            _ => self.click_score(),
        }
    }

    /// Un écart répété d'un même côté est une habitude, pas une mauvaise sensibilité.
    pub fn direction_note(&self) -> Option<String> {
        if self.bias_n < 6 {
            return None;
        }
        let yaw = self.bias_yaw / self.bias_n as f32;
        let pitch = self.bias_pitch / self.bias_n as f32;
        let mut parts = Vec::new();
        if yaw.abs() >= 0.7 {
            parts.push(if yaw > 0.0 { "trop à droite" } else { "trop à gauche" });
        }
        if pitch.abs() >= 0.7 {
            parts.push(if pitch > 0.0 { "trop haut" } else { "trop bas" });
        }
        Some(if parts.is_empty() {
            "Visée centrée : l'erreur ne vient pas d'un côté.".to_owned()
        } else {
            format!(
                "Biais : {}. Ça ne se corrige pas en changeant la sensibilité.",
                parts.join(", ")
            )
        })
    }

    /// Précision des flicks de moins de 8° et de plus de 18°.
    pub fn distance_note(&self) -> Option<String> {
        let bucket = |hits: u32, shots: u32| (shots >= 3).then(|| hits as f32 / shots as f32 * 100.0);
        match (bucket(self.short_hits, self.short_shots), bucket(self.long_hits, self.long_shots)) {
            (Some(short), Some(long)) => Some(format!("Flicks courts : {short:.0} %  ·  flicks longs : {long:.0} %")),
            (Some(short), None) => Some(format!("Flicks courts : {short:.0} %")),
            (None, Some(long)) => Some(format!("Flicks longs : {long:.0} %")),
            (None, None) => None,
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
pub enum Phase {
    Flick,
    TrackWait,
    Track,
    /// Attente avant l'apparition de la cible, en mode réflexes.
    Hidden,
    Done,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Head,
    Body,
    Miss,
}

#[derive(Clone)]
pub struct MissReplay {
    pub path: Vec<(f32, f32)>,
    pub target: (f32, f32),
    /// Écart, en degrés, entre le viseur et la cible au moment du tir.
    pub error: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Feedback {
    None,
    Hit,
    Headshot,
    Miss,
}

pub struct AimTest {
    pub yaw: f32,
    pub pitch: f32,
    pub kind: TestKind,
    pub phase: Phase,
    pub on_target: bool,
    pub stats: Stats,
    pub feedback: Feedback,
    pub zoomed: bool,
    pub worst: Option<MissReplay>,
    settings: Settings,
    deg_per_count: f32,
    base_deg: f32,
    pub live_mult: f32,
    pub live_step: f32,
    pub live_locked: bool,
    live_sign: f32,
    flick_overshoot: f32,
    flick_reach: f32,
    flick_side: f32,
    flick_span: f32,
    flick_sample: bool,
    fine_motion: FineMotion,
    onset: PursuitOnset,
    tracking_seed: u64,
    discovery_duration: Option<f32>,
    live_window: f32,
    live_on: f32,
    live_aim0: Vec2,
    live_tgt0: Vec2,
    pub live_path: Vec<f32>,
    flick_time_left: f32,
    target_yaw: f32,
    target_pitch: f32,
    target_spawn: f64,
    spawn_aim: Vec2,
    flick_started: Option<f64>,
    flick_left: u32,
    drift_vel: f32,
    track_goal: Vec2,
    track_sector: usize,
    follow_grace: f32,
    track_left: f32,
    bots: [(f32, f32); 2],
    active: usize,
    hidden_until: f64,
    v_ratio: f32,
    flick_budget: f32,
    trace: Vec<(f64, f32, f32)>,
    aim_origin: (f32, f32),
    cover_yaw: f32,
    peek_sign: f32,
    peek_out: f32,
    peek_going_out: bool,
    peek_hold: f32,
    peek_shown_for: f32,
    peek_rewarded: bool,
    ads_ratio: f32,
    invert_y: bool,
    windup: f32,
    windup_vel: f32,
    target_ready: bool,
    pub stopped: bool,
    stop_in: f32,
    miss_path: Vec<(f32, f32)>,
    miss_target: (f32, f32),
    miss_until: f64,
}

impl AimTest {
    /// Le calibrage ignore `settings` et utilise toujours la difficulté Normale.
    /// `v_ratio` : multiplicateur vertical. `ads_ratio` : multiplicateur en visée (clic droit).
    pub fn new(deg_per_count: f32, kind: TestKind, settings: Settings, v_ratio: f32, ads_ratio: f32, invert_y: bool) -> Self {
        let settings = if matches!(kind, TestKind::Calibration | TestKind::Live | TestKind::Confirm) {
            Settings::preset(NORMAL, DEFAULT_DURATION)
        } else {
            settings
        };
        let mut test = Self {
            yaw: 0.0,
            pitch: 0.0,
            kind,
            phase: Phase::Flick,
            on_target: false,
            stats: Stats::default(),
            feedback: Feedback::None,
            zoomed: false,
            worst: None,
            settings,
            deg_per_count,
            base_deg: deg_per_count,
            live_mult: 1.0,
            live_step: 0.08,
            live_locked: false,
            live_sign: 0.0,
            flick_overshoot: 0.0,
            flick_reach: 1.0,
            flick_side: 0.0,
            flick_span: 0.0,
            flick_sample: false,
            fine_motion: FineMotion::default(),
            onset: PursuitOnset::default(),
            tracking_seed: 0x71AC,
            discovery_duration: None,
            live_window: 0.0,
            live_on: 0.0,
            live_aim0: Vec2::ZERO,
            live_tgt0: Vec2::ZERO,
            live_path: Vec::new(),
            flick_time_left: if kind == TestKind::Live { 40.0 } else { settings.duration_secs() },
            target_yaw: 0.0,
            target_pitch: 0.0,
            target_spawn: get_time(),
            spawn_aim: Vec2::ZERO,
            flick_started: None,
            flick_left: FLICK_TARGETS,
            drift_vel: 0.0,
            track_goal: Vec2::ZERO,
            track_sector: 0,
            follow_grace: 0.0,
            track_left: match kind {
                TestKind::Calibration | TestKind::Confirm => TRACK_DURATION,
                TestKind::Live => 24.0,
                _ => settings.duration_secs(),
            },
            bots: [(0.0, 5.0), (20.0, 5.0)],
            active: 0,
            hidden_until: 0.0,
            v_ratio: v_ratio.clamp(0.1, 2.0),
            flick_budget: match kind {
                TestKind::Warmup => 180.0,
                TestKind::Live => 40.0,
                _ => settings.duration_secs(),
            },
            trace: Vec::new(),
            aim_origin: (0.0, 0.0),
            cover_yaw: -18.0,
            peek_sign: 1.0,
            peek_out: 0.0,
            peek_going_out: true,
            peek_hold: 0.4,
            peek_shown_for: 0.0,
            peek_rewarded: false,
            ads_ratio: ads_ratio.clamp(0.1, 2.0),
            invert_y,
            windup: 0.0,
            windup_vel: 0.0,
            target_ready: true,
            stopped: false,
            stop_in: 0.5,
            miss_path: Vec::new(),
            miss_target: (0.0, 0.0),
            miss_until: 0.0,
        };
        if kind == TestKind::Warmup {
            test.flick_time_left = 180.0;
        }
        if kind == TestKind::Confirm {
            test.flick_left = 8;
            test.flick_time_left = 25.0;
        }
        if kind == TestKind::Live {
            test.live_path.push(1.0);
        }
        match kind {
            TestKind::Tracking => test.start_tracking(),
            TestKind::Reflex => test.begin_reflex_wait(),
            TestKind::Switching => test.spawn_switch(),
            TestKind::Micro => test.spawn_micro(),
            TestKind::Peek => test.phase = Phase::Flick,
            TestKind::Duel => test.begin_duel(),
            TestKind::Counter => test.begin_counter(),
            _ => test.spawn_flick(),
        }
        test
    }

    pub fn configure_trial(&mut self, seed: u64, short: bool, discovery: bool) {
        self.tracking_seed = seed ^ 0x71AC;
        if short {
            self.flick_left = 6;
            self.track_left = 6.0;
            self.flick_time_left = 20.0;
        }
        self.discovery_duration = discovery.then_some(self.track_left);
    }

    pub fn elapsed(&self) -> f32 {
        (self.flick_budget - self.flick_time_left).max(0.0)
    }

    pub fn request_finish(&mut self) {
        self.phase = Phase::Done;
    }

    fn begin_reflex_wait(&mut self) {
        self.phase = Phase::Hidden;
        self.hidden_until = get_time() + gen_range(0.55f32, 2.0) as f64;
    }

    fn timed_drill(&self) -> bool {
        matches!(
            self.kind,
            TestKind::Flick | TestKind::Micro | TestKind::Switching | TestKind::Reflex | TestKind::Peek | TestKind::Warmup | TestKind::Duel | TestKind::Counter
        )
    }

    fn begin_trace(&mut self) {
        self.trace.clear();
        self.aim_origin = (self.yaw, self.pitch);
        let (ty, tp) = self.primary();
        self.flick_span = ((ty - self.yaw).powi(2) + (tp - self.pitch).powi(2)).sqrt();
    }

    fn start_tracking(&mut self) {
        if self.kind == TestKind::Confirm {
            macroquad::rand::srand(self.tracking_seed);
        }
        self.phase = Phase::TrackWait;
        self.target_yaw = 0.0;
        self.target_pitch = 5.0;
        self.live_window = 0.0;
        self.track_sector = gen_range(0, 8);
        self.next_track_goal();
    }

    fn next_track_goal(&mut self) {
        self.onset = PursuitOnset::default();
        self.track_sector = (self.track_sector + 1) % 8;
        self.track_goal = track_destination(self.track_sector, self.settings.yaw_half(),
            self.settings.vertical, gen_range(0.78, 1.0));
    }

    fn reset_track_window(&mut self) {
        self.live_window = 0.0;
        self.live_on = 0.0;
        self.live_aim0 = vec2(self.yaw, self.pitch);
        self.live_tgt0 = vec2(self.target_yaw, self.target_pitch);
    }

    fn begin_duel(&mut self) {
        self.phase = Phase::Flick;
        self.target_ready = false;
        self.windup = gen_range(0.35, 0.65);
        self.windup_vel = gen_range(32.0, 62.0) * Self::random_sign();
        self.target_spawn = get_time();
    }

    fn release_duel_target(&mut self) {
        let half = self.settings.yaw_half();
        let ahead = self.windup_vel.signum() * gen_range(8.0, 22.0);
        self.target_yaw = (self.yaw + ahead).clamp(-half, half);
        self.target_pitch = (self.pitch + gen_range(-6.0, 8.0)).clamp(-20.0, 28.0);
        self.target_ready = true;
        self.target_spawn = get_time();
        self.drift_vel = 0.0;
        self.begin_trace();
    }

    fn begin_counter(&mut self) {
        self.spawn_flick();
        self.stopped = false;
        let mult = SPEEDS[self.settings.speed].1;
        self.drift_vel = 28.0 * mult * Self::random_sign();
        self.stop_in = gen_range(0.4, 0.8);
    }

    fn tick_counter(&mut self, dt: f32) {
        self.stop_in -= dt;
        if self.stop_in <= 0.0 {
            self.stopped = !self.stopped;
            if self.stopped {
                self.stop_in = gen_range(0.32, 0.58);
            } else {
                let mult = SPEEDS[self.settings.speed].1;
                self.drift_vel = 28.0 * mult * Self::random_sign();
                self.stop_in = gen_range(0.4, 0.85);
            }
        }
        if self.stopped {
            return;
        }
        let yaw_half = self.settings.yaw_half() * 0.75;
        if self.target_yaw > yaw_half {
            self.drift_vel = -self.drift_vel.abs();
        } else if self.target_yaw < -yaw_half {
            self.drift_vel = self.drift_vel.abs();
        }
        self.target_yaw += self.drift_vel * dt;
    }

    fn spawn_flick(&mut self) {
        let yaw_half = self.settings.yaw_half();
        let (pitch_min, pitch_max) = self.settings.pitch_range();
        let min_dist = (yaw_half * 0.4).min(20.0);
        loop {
            let yaw = gen_range(-yaw_half, yaw_half);
            let pitch = gen_range(pitch_min, pitch_max);
            let dist = ((yaw - self.target_yaw).powi(2) + (pitch - self.target_pitch).powi(2)).sqrt();
            if dist >= min_dist {
                self.target_yaw = yaw;
                self.target_pitch = pitch;
                break;
            }
        }
        let drift = MOTIONS[self.settings.motion].1;
        self.drift_vel = if gen_range(0.0f32, 1.0) < 0.5 { drift } else { -drift };
        self.spawn_aim = vec2(self.yaw, self.pitch);
        self.flick_started = None;
        self.target_spawn = get_time();
        self.begin_trace();
    }

    fn spawn_micro(&mut self) {
        let (min_dist, max_dist) = match self.settings.zone {
            0 => (4.0, 9.0),
            1 => (6.0, 14.0),
            _ => (8.0, 22.0),
        };
        let dist = gen_range(min_dist, max_dist);
        let angle = gen_range(0.0f32, std::f32::consts::TAU);
        self.target_yaw = (self.yaw + dist * angle.cos()).clamp(-80.0, 80.0);
        self.target_pitch = (self.pitch + dist * angle.sin()).clamp(-25.0, 35.0);
        let drift = MOTIONS[self.settings.motion].1;
        self.drift_vel = drift * Self::random_sign();
        self.target_spawn = get_time();
        self.begin_trace();
    }

    fn spawn_switch(&mut self) {
        let half = self.settings.yaw_half().max(12.0);
        self.bots = [
            (gen_range(-half, -half * 0.3), gen_range(-2.0, 12.0)),
            (gen_range(half * 0.3, half), gen_range(-2.0, 12.0)),
        ];
        self.active = 0;
        let drift = MOTIONS[self.settings.motion].1;
        self.drift_vel = if drift == 0.0 { 0.0 } else { drift };
        self.phase = Phase::Flick;
        self.begin_trace();
    }

    fn primary(&self) -> (f32, f32) {
        if self.kind == TestKind::Switching { self.bots[self.active] } else { (self.target_yaw, self.target_pitch) }
    }

    fn random_sign() -> f32 {
        if gen_range(0.0f32, 1.0) < 0.5 { 1.0 } else { -1.0 }
    }

    pub fn target_pos(&self) -> Vec3 {
        let (yaw, pitch) = self.primary();
        target_at(yaw, pitch)
    }

    pub fn target_radius(&self) -> f32 {
        let radius = self.settings.radius();
        if self.phase == Phase::Flick { radius } else { radius * 1.3 }
    }

    fn aiming_sphere(&self, center: Vec3, radius: f32) -> bool {
        let dir = direction(self.yaw, self.pitch);
        let to_target = center - EYE;
        let along = to_target.dot(dir);
        along > 0.0 && to_target.length_squared() - along * along <= radius * radius
    }

    fn classify(&self, pos: Vec3) -> Hit {
        let radius = self.target_radius();
        if self.settings.humanoid && self.kind != TestKind::Tracking {
            let head = pos + Vec3::Y * radius * 2.1;
            if self.aiming_sphere(head, radius * 0.55) {
                return Hit::Head;
            }
            let chest = pos + Vec3::Y * radius * 0.45;
            let hips = pos - Vec3::Y * radius * 0.65;
            if self.aiming_sphere(chest, radius * 0.9) || self.aiming_sphere(hips, radius * 0.8) {
                return Hit::Body;
            }
            return Hit::Miss;
        }
        if self.aiming_sphere(pos, radius) { Hit::Body } else { Hit::Miss }
    }

    fn aiming_at_target(&self) -> bool {
        self.classify(self.target_pos()) != Hit::Miss
    }

    /// Enregistre un tir et renvoie `true` s'il a touché.
    fn register_shot(&mut self) -> bool {
        self.stats.shots += 1;
        if self.kind == TestKind::Counter && !self.stopped {
            self.feedback = Feedback::Miss;
            return false;
        }
        match self.classify(self.target_pos()) {
            Hit::Head => {
                self.stats.hits += 1;
                self.stats.headshots += 1;
                self.feedback = Feedback::Headshot;
                true
            }
            Hit::Body => {
                self.stats.hits += 1;
                self.feedback = Feedback::Hit;
                true
            }
            Hit::Miss => {
                self.feedback = Feedback::Miss;
                false
            }
        }
    }

    fn note_aim(&mut self, hit: bool) {
        let (ty, tp) = self.primary();
        self.stats.bias_yaw += self.yaw - ty;
        self.stats.bias_pitch += self.pitch - tp;
        self.stats.bias_n += 1;
        self.stats.impacts.push((self.yaw - ty, self.pitch - tp));
        if self.stats.impacts.len() > 80 {
            self.stats.impacts.drain(0..20);
        }
        if self.flick_span < 8.0 {
            self.stats.short_shots += 1;
            if hit {
                self.stats.short_hits += 1;
            }
        } else if self.flick_span > 18.0 {
            self.stats.long_shots += 1;
            if hit {
                self.stats.long_hits += 1;
            }
        }
    }

    /// `counts` : déplacement brut de la souris (comptes du capteur) depuis la frame précédente.
    pub fn update(&mut self, counts: Vec2, shot: bool, zoomed: bool, dt: f32) {
        self.feedback = Feedback::None;
        self.zoomed = zoomed;
        let ads = if zoomed { self.ads_ratio } else { 1.0 };
        let y_sign = if self.invert_y { 1.0 } else { -1.0 };
        let previous_aim = vec2(self.yaw, self.pitch);
        self.yaw += counts.x * self.deg_per_count * ads;
        self.pitch = (self.pitch + y_sign * counts.y * self.deg_per_count * self.v_ratio * ads).clamp(-89.0, 89.0);

        if self.kind == TestKind::Confirm && self.phase == Phase::Flick && self.flick_started.is_none() {
            let axis = (vec2(self.target_yaw, self.target_pitch) - self.spawn_aim).normalize_or_zero();
            if (vec2(self.yaw, self.pitch) - self.spawn_aim).dot(axis) >= 0.6 {
                self.flick_started = Some(get_time());
            }
        }

        match self.phase {
            Phase::Hidden => {
                if shot {
                    self.stats.shots += 1;
                    self.stats.false_starts += 1;
                    self.feedback = Feedback::Miss;
                    self.hidden_until = get_time() + 0.45;
                } else if get_time() >= self.hidden_until {
                    self.spawn_flick();
                    self.phase = Phase::Flick;
                }
            }
            Phase::Flick => {
                let duel_windup = self.kind == TestKind::Duel && !self.target_ready;
                if duel_windup {
                    self.yaw += self.windup_vel * dt;
                    self.windup -= dt;
                    if self.windup <= 0.0 {
                        self.release_duel_target();
                    }
                } else {
                    let peek_hidden = self.kind == TestKind::Peek && self.peek_out < 0.55;
                    if shot && peek_hidden {
                        self.stats.shots += 1;
                        self.feedback = Feedback::Miss;
                    } else if shot {
                        let hit = self.register_shot();
                        self.note_aim(hit);
                        if !hit {
                            self.remember_miss();
                        }
                        self.analyze_trace();
                        if self.kind == TestKind::Live {
                            self.adapt_flick();
                        }
                        if hit {
                            let hit_time = get_time();
                            self.stats.flick_ms.push(((hit_time - self.target_spawn) * 1000.0) as f32);
                            if let Some(started) = self.flick_started.take() {
                                self.stats.click_reaction_ms.push(((started - self.target_spawn) * 1000.0) as f32);
                                self.stats.movement_to_hit_ms.push(((hit_time - started) * 1000.0) as f32);
                            }
                            self.flick_left = self.flick_left.saturating_sub(1);
                            match self.kind {
                                TestKind::Calibration if self.flick_left == 0 => self.start_tracking(),
                                TestKind::Confirm if self.flick_left == 0 => self.start_tracking(),
                                TestKind::Reflex => self.begin_reflex_wait(),
                                TestKind::Switching => {
                                    self.active = 1 - self.active;
                                    self.begin_trace();
                                }
                                TestKind::Micro => self.spawn_micro(),
                                TestKind::Peek => {
                                    self.peek_rewarded = true;
                                    self.peek_going_out = false;
                                }
                                TestKind::Duel => self.begin_duel(),
                                TestKind::Counter => self.begin_counter(),
                                _ => self.spawn_flick(),
                            }
                        }
                    }
                    self.tick_targets(dt);
                    if self.kind == TestKind::Peek && self.peek_out >= 0.55 && self.trace.is_empty() {
                        self.begin_trace();
                    }
                }
            }
            Phase::TrackWait => {
                self.live_window += dt;
                if self.aiming_at_target() || (matches!(self.kind, TestKind::Live | TestKind::Confirm) && self.live_window >= 4.0) {
                    self.phase = Phase::Track;
                    self.reset_track_window();
                }
            }
            Phase::Track => {
                let position = vec2(self.target_yaw, self.target_pitch);
                let remaining = self.track_goal - position;
                let step = 34.0 * SPEEDS[self.settings.speed].1 * dt;
                let mut arrived = remaining.length() <= step;
                let travel = if let Some(duration) = self.discovery_duration {
                    let mirror = if self.tracking_seed & 4 == 0 { 1.0 } else { -1.0 };
                    let (section, target) = discovery_track(1.0 - (self.track_left - dt) / duration, mirror);
                    let before = discovery_track(1.0 - self.track_left / duration, mirror).0;
                    arrived = before != section;
                    let error = vec2(self.yaw, self.pitch).distance(target);
                    self.stats.pursuit_error_time[section] += dt * error;
                    self.stats.pursuit_duration[section] += dt;
                    target - position
                } else { remaining.clamp_length_max(step) };
                self.target_yaw += travel.x;
                self.target_pitch += travel.y;
                let gaze = vec2(self.yaw, self.pitch) - previous_aim;
                self.follow_grace = follow_credit(self.follow_grace, gaze, travel, dt);
                let following = self.follow_grace > 0.0 && self.aiming_at_target();
                self.stats.track_total += dt;
                self.live_window += dt;
                if following {
                    self.stats.track_on += dt;
                    self.live_on += dt;
                }
                if !zoomed && (vec2(self.yaw, self.pitch) - position).length() < 5.0 {
                    let step = vec2(self.deg_per_count, self.deg_per_count * self.v_ratio);
                    let radius = (self.target_radius() / TARGET_DIST).atan().to_degrees();
                    self.fine_motion.observe(counts, dt, step, radius, &mut self.stats);
                } else {
                    self.fine_motion = FineMotion::default();
                }
                if let Some(delay) = self.onset.advance(gaze, travel, dt) {
                    self.stats.reaction_ms.push(delay);
                    self.reset_track_window();
                }
                if self.live_window >= 0.5 || arrived {
                    if self.onset.started { self.analyze_follow(); }
                    self.reset_track_window();
                }
                if arrived {
                    self.next_track_goal();
                }
                self.track_left -= dt;
                if self.track_left <= 0.0 {
                    self.phase = Phase::Done;
                }
            }
            Phase::Done => {}
        }

        if self.kind == TestKind::Live && self.phase == Phase::Flick {
            self.flick_time_left -= dt;
            if self.flick_time_left <= 0.0 {
                self.track_left = 24.0;
                self.start_tracking();
            }
        }

        if self.kind == TestKind::Confirm && self.phase == Phase::Flick {
            self.flick_time_left -= dt;
            if self.flick_time_left <= 0.0 {
                self.start_tracking();
            }
        }

        if self.timed_drill() && self.phase != Phase::Done {
            self.flick_time_left -= dt;
            if self.flick_time_left <= 0.0 {
                self.phase = Phase::Done;
            }
        }

        if self.phase == Phase::Flick && self.kind != TestKind::Tracking {
            self.trace.push((get_time(), self.yaw, self.pitch));
            if self.trace.len() > 360 {
                self.trace.drain(0..120);
            }
        }

        self.on_target = matches!(self.phase, Phase::Track | Phase::TrackWait) && self.aiming_at_target();
    }

    fn remember_miss(&mut self) {
        if self.trace.len() < 2 {
            return;
        }
        self.miss_path = self.trace.iter().map(|sample| (sample.1, sample.2)).collect();
        self.miss_path.push((self.yaw, self.pitch));
        self.miss_target = self.primary();
        self.miss_until = get_time() + 1.4;
        let error = {
            let dy = self.yaw - self.miss_target.0;
            let dp = self.pitch - self.miss_target.1;
            (dy * dy + dp * dp).sqrt()
        };
        if self.worst.as_ref().is_none_or(|replay| error > replay.error) {
            self.worst = Some(MissReplay { path: self.miss_path.clone(), target: self.miss_target, error });
        }
    }

    /// Dessine un raté avec la cible au centre. `radius` est la taille du cadre, en pixels.
    pub fn draw_replay(replay: &MissReplay, cx: f32, cy: f32, radius: f32) {
        let mut reach = replay.error.max(2.0);
        for &(yaw, pitch) in &replay.path {
            let dy = yaw - replay.target.0;
            let dp = pitch - replay.target.1;
            reach = reach.max((dy * dy + dp * dp).sqrt());
        }
        let scale = radius / reach;
        let map = |yaw: f32, pitch: f32| vec2(cx + (yaw - replay.target.0) * scale, cy - (pitch - replay.target.1) * scale);
        draw_rectangle(cx - radius - 18.0, cy - radius - 18.0, radius * 2.0 + 36.0, radius * 2.0 + 36.0, Color::new(0.04, 0.05, 0.07, 0.9));
        draw_rectangle_lines(cx - radius - 18.0, cy - radius - 18.0, radius * 2.0 + 36.0, radius * 2.0 + 36.0, 1.5, Color::new(1.0, 1.0, 1.0, 0.15));
        draw_circle(cx, cy, 7.0, Color::from_rgba(255, 210, 70, 255));
        let color = Color::from_rgba(255, 110, 90, 255);
        for window in replay.path.windows(2) {
            let a = map(window[0].0, window[0].1);
            let b = map(window[1].0, window[1].1);
            draw_line(a.x, a.y, b.x, b.y, 2.5, color);
        }
        if let Some(&(yaw, pitch)) = replay.path.last() {
            let end = map(yaw, pitch);
            draw_circle(end.x, end.y, 4.0, color);
        }
    }

    /// Nuage des clics autour de la cible, au centre du cadre.
    pub fn draw_cloud(points: &[(f32, f32)], cx: f32, cy: f32, radius: f32) {
        let mut reach = 4.0f32;
        for &(yaw, pitch) in points {
            reach = reach.max((yaw * yaw + pitch * pitch).sqrt());
        }
        reach = reach.min(18.0);
        let scale = radius / reach;
        draw_rectangle(cx - radius - 18.0, cy - radius - 18.0, radius * 2.0 + 36.0, radius * 2.0 + 36.0, Color::new(0.04, 0.05, 0.07, 0.9));
        draw_rectangle_lines(cx - radius - 18.0, cy - radius - 18.0, radius * 2.0 + 36.0, radius * 2.0 + 36.0, 1.5, Color::new(1.0, 1.0, 1.0, 0.15));
        draw_line(cx - radius, cy, cx + radius, cy, 1.0, Color::new(1.0, 1.0, 1.0, 0.2));
        draw_line(cx, cy - radius, cx, cy + radius, 1.0, Color::new(1.0, 1.0, 1.0, 0.2));
        draw_circle(cx, cy, 4.0, Color::from_rgba(255, 210, 70, 255));
        for &(yaw, pitch) in points {
            let dist = (yaw * yaw + pitch * pitch).sqrt();
            let color = if dist < 1.5 {
                Color::from_rgba(80, 220, 150, 220)
            } else if dist < 4.0 {
                Color::from_rgba(255, 200, 80, 220)
            } else {
                Color::from_rgba(255, 110, 90, 220)
            };
            draw_circle(cx + yaw * scale, cy - pitch * scale, 3.5, color);
        }
    }

    /// Trace le chemin du viseur menant au dernier tir raté, et marque la cible.
    pub fn draw_miss_path(&self, hfov: f32) {
        if get_time() > self.miss_until || self.miss_path.len() < 2 {
            return;
        }
        let alpha = ((self.miss_until - get_time()) / 1.4).clamp(0.0, 1.0) as f32;
        let px = screen_width() / hfov.max(40.0);
        let (cx, cy) = (screen_width() / 2.0, screen_height() / 2.0);
        let project = |yaw: f32, pitch: f32| vec2(cx + (yaw - self.yaw) * px, cy - (pitch - self.pitch) * px);
        let color = Color::new(1.0, 0.42, 0.35, alpha);
        for window in self.miss_path.windows(2) {
            let a = project(window[0].0, window[0].1);
            let b = project(window[1].0, window[1].1);
            draw_line(a.x, a.y, b.x, b.y, 3.0, color);
        }
        let end = project(self.miss_path.last().unwrap().0, self.miss_path.last().unwrap().1);
        draw_circle(end.x, end.y, 4.0, color);
        let target = project(self.miss_target.0, self.miss_target.1);
        draw_circle_lines(target.x, target.y, 14.0, 2.0, Color::new(1.0, 0.85, 0.3, alpha));
    }

    fn apply_bias(&mut self, bias: f32) {
        if self.live_locked {
            return;
        }
        if bias.abs() < 0.2 {
            self.live_step = (self.live_step * 0.9).max(0.008);
        } else {
            let sign = bias.signum();
            if self.live_sign != 0.0 && sign != self.live_sign {
                self.live_step *= 0.55;
            }
            self.live_sign = sign;
            self.live_mult = (self.live_mult * (1.0 + sign * self.live_step)).clamp(0.45, 2.2);
            self.deg_per_count = self.base_deg * self.live_mult;
        }
        if self.live_step < 0.012 {
            self.live_locked = true;
        }
        if self.live_path.last().is_none_or(|value| (value - self.live_mult).abs() > 0.0008) {
            self.live_path.push(self.live_mult);
        }
    }

    /// Trop de dépassement : sensibilité trop haute. Mouvement qui s'arrête avant la cible : trop basse.
    fn adapt_flick(&mut self) {
        let sideways = self.flick_side > 2.0
            && self.flick_overshoot < self.flick_side
            && (0.75..1.2).contains(&self.flick_reach);
        if sideways || !self.flick_sample {
            return;
        }
        self.stats.calibration_flicks += 1;
        let bias = if self.flick_overshoot > 2.0 {
            -1.0
        } else if self.flick_reach < 0.85 {
            1.0
        } else if self.flick_overshoot > 0.9 {
            -0.45
        } else if self.flick_reach < 0.96 {
            0.45
        } else {
            0.0
        };
        self.apply_bias(bias);
    }

    /// Le viseur qui traîne derrière la cible accélère la souris. Un viseur qui la double la ralentit.
    fn analyze_follow(&mut self) {
        let gaze = vec2(self.yaw, self.pitch) - self.live_aim0;
        let travel = vec2(self.target_yaw, self.target_pitch) - self.live_tgt0;
        if travel.length() < 4.0 || gaze.length() < 0.6 || gaze.dot(travel) <= 0.0 {
            return;
        }
        let ratio = gaze.dot(travel) / travel.length_squared();
        self.stats.follow_samples += 1;
        let bias = if self.live_on >= self.live_window * 0.72 {
            0.0
        } else if ratio < 0.7 {
            self.stats.slow_samples += 1;
            1.0
        } else if ratio > 1.35 {
            self.stats.fast_samples += 1;
            -1.0
        } else {
            0.0
        };
        if self.kind == TestKind::Live {
            self.apply_bias(bias);
        }
    }

    fn analyze_trace(&mut self) {
        self.flick_sample = false;
        let target = self.primary();
        let origin = self.aim_origin;
        let v = (target.0 - origin.0, target.1 - origin.1);
        let vlen2 = v.0 * v.0 + v.1 * v.1;
        if vlen2 < 0.36 || self.trace.len() < 4 {
            return;
        }
        let mut max_t = 0.0f32;
        for &(_, y, p) in &self.trace {
            max_t = max_t.max(((y - origin.0) * v.0 + (p - origin.1) * v.1) / vlen2);
        }
        let overshoot = ((max_t - 1.0).max(0.0) * vlen2.sqrt()).min(40.0);
        let mut side = 0.0f32;
        for &(_, y, p) in &self.trace {
            let t = ((y - origin.0) * v.0 + (p - origin.1) * v.1) / vlen2;
            let dx = y - (origin.0 + t * v.0);
            let dy = p - (origin.1 + t * v.1);
            side = side.max((dx * dx + dy * dy).sqrt());
        }
        self.flick_overshoot = overshoot;
        self.flick_reach = max_t;
        self.flick_side = side;
        self.flick_sample = directed_flick(max_t, vlen2.sqrt());

        // Durée du premier geste puis des corrections jusqu'au clic, à partir de la trace.
        if self.flick_sample {
            let axis = vec2(v.0, v.1).normalize();
            let progress = |sample: &(f64, f32, f32)| (vec2(sample.1, sample.2) - vec2(origin.0, origin.1)).dot(axis);
            if let Some(start) = self.trace.iter().position(|sample| progress(sample) >= 0.6) {
                let mut peak = progress(&self.trace[start]);
                let mut peak_time = self.trace[start].0;
                let mut stop = get_time();
                for sample in &self.trace[start..] {
                    let distance = progress(sample);
                    if distance > peak {
                        peak = distance;
                        peak_time = sample.0;
                    }
                    if peak - distance > 0.35 || sample.0 - peak_time > 0.05 {
                        self.flick_reach = peak / vlen2.sqrt();
                        self.flick_overshoot = (peak - vlen2.sqrt()).max(0.0);
                        stop = peak_time;
                        break;
                    }
                }
                self.stats.first_stroke_ms.push(((stop - self.trace[start].0) * 1000.0) as f32);
                self.stats.adjustment_ms.push(((get_time() - stop).max(0.0) * 1000.0) as f32);
            }
        }

        let now = get_time();
        let recent: Vec<_> = self.trace.iter().copied().filter(|sample| now - sample.0 <= 0.22).collect();
        let mut reversals = 0.0f32;
        let mut reversals_n = 0u32;
        for window in recent.windows(3) {
            let a = (window[1].1 - window[0].1, window[1].2 - window[0].2);
            let b = (window[2].1 - window[1].1, window[2].2 - window[1].2);
            if a.0 * b.0 + a.1 * b.1 < 0.0 {
                reversals += (b.0 * b.0 + b.1 * b.1).sqrt();
                reversals_n += 1;
            }
        }
        let tremor = if reversals_n == 0 { 0.0 } else { reversals / reversals_n as f32 };

        let correction = self
            .trace
            .iter()
            .find(|sample| {
                let dy = sample.1 - target.0;
                let dp = sample.2 - target.1;
                dy * dy + dp * dp < 6.25
            })
            .map(|sample| ((now - sample.0) * 1000.0) as f32)
            .unwrap_or(0.0);

        self.stats.overshoot += overshoot;
        let (excess, backwards, zigzag) = flick_path(&self.trace, vec2(origin.0, origin.1),
            vec2(v.0, v.1).normalize(), vlen2.sqrt());
        self.stats.path_excess += excess;
        self.stats.path_backwards += backwards;
        self.stats.path_zigzag += zigzag;
        self.stats.tremor += tremor;
        self.stats.correction_ms += correction;
        self.stats.traces += 1;
        self.trace.clear();
        self.aim_origin = (self.yaw, self.pitch);
    }

    fn tick_peek(&mut self, dt: f32) {
        let mult = SPEEDS[self.settings.speed].1;
        if self.peek_hold > 0.0 {
            self.peek_hold -= dt;
            self.peek_out = 0.0;
            self.target_yaw = self.cover_yaw;
            self.target_pitch = 3.5;
            return;
        }
        let rate = 1.7 * mult;
        if self.peek_going_out {
            self.peek_out = (self.peek_out + rate * dt).min(1.0);
            if self.peek_out >= 1.0 {
                self.peek_shown_for += dt;
                if self.peek_shown_for >= 0.6 / mult {
                    self.peek_going_out = false;
                }
            }
        } else {
            self.peek_out = (self.peek_out - rate * 1.3 * dt).max(0.0);
            if self.peek_out <= 0.0 {
                if !self.peek_rewarded {
                    self.stats.expired += 1;
                }
                self.peek_rewarded = false;
                self.peek_shown_for = 0.0;
                self.peek_sign = -self.peek_sign;
                self.cover_yaw = self.peek_sign * gen_range(14.0, 30.0);
                self.peek_hold = gen_range(0.3, 0.9);
                self.peek_going_out = true;
                self.trace.clear();
            }
        }
        self.target_yaw = self.cover_yaw - self.peek_sign * self.peek_out * 15.0;
        self.target_pitch = 3.5;
    }

    fn tick_targets(&mut self, dt: f32) {
        if self.kind == TestKind::Peek {
            self.tick_peek(dt);
            return;
        }
        if self.kind == TestKind::Counter {
            self.tick_counter(dt);
            return;
        }
        if self.kind == TestKind::Duel && !self.target_ready {
            return;
        }
        let yaw_half = self.settings.yaw_half();
        if self.kind == TestKind::Switching {
            for (i, bot) in self.bots.iter_mut().enumerate() {
                let dir = if i == 0 { 1.0 } else { -1.0 };
                bot.0 += self.drift_vel * dir * dt;
                if bot.0 > yaw_half {
                    self.drift_vel = -self.drift_vel.abs();
                } else if bot.0 < -yaw_half {
                    self.drift_vel = self.drift_vel.abs();
                }
            }
            return;
        }
        if self.kind == TestKind::Reflex {
            if get_time() - self.target_spawn > 1.5 {
                self.stats.expired += 1;
                self.begin_reflex_wait();
            }
            return;
        }
        if self.target_yaw > yaw_half {
            self.drift_vel = -self.drift_vel.abs();
        } else if self.target_yaw < -yaw_half {
            self.drift_vel = self.drift_vel.abs();
        }
        self.target_yaw += self.drift_vel * dt;

        let lifetime = LIFETIMES[self.settings.lifetime].1;
        if lifetime > 0.0 && get_time() - self.target_spawn > lifetime as f64 {
            self.stats.expired += 1;
            if self.kind == TestKind::Micro {
                self.spawn_micro();
            } else if self.kind == TestKind::Duel {
                self.begin_duel();
            } else if self.kind == TestKind::Counter {
                self.begin_counter();
            } else {
                self.spawn_flick();
            }
        }
    }

    pub fn status(&self) -> String {
        match self.phase {
            Phase::Hidden => format!("Réflexes — {:.0} s  ·  attendez la cible", self.flick_time_left.max(0.0).ceil()),
            Phase::Flick if self.kind == TestKind::Live => format!(
                "Flick — {:.0} s  ·  {}",
                self.flick_time_left.max(0.0).ceil(),
                if self.live_locked { "sensibilité stabilisée" } else { "la sensibilité s'ajuste" }
            ),
            Phase::Track if self.kind == TestKind::Live => format!(
                "Tracking — {:.0} s  ·  {}",
                self.track_left.max(0.0).ceil(),
                if self.live_locked { "sensibilité stabilisée" } else { "la sensibilité s'ajuste" }
            ),
            Phase::Flick if self.kind == TestKind::Duel && !self.target_ready => {
                format!("Le viseur bouge — {:.0} s", self.flick_time_left.max(0.0).ceil())
            }
            Phase::Flick if self.kind == TestKind::Counter && self.stopped => {
                format!("Immobile — tirez  ·  {:.0} s", self.flick_time_left.max(0.0).ceil())
            }
            Phase::Flick if self.kind == TestKind::Counter => {
                format!("Elle bouge — attendez l'arrêt  ·  {:.0} s", self.flick_time_left.max(0.0).ceil())
            }
            Phase::Flick if self.timed_drill() => {
                let label = match self.kind {
                    TestKind::Micro => "Micro",
                    TestKind::Switching => "Switching",
                    TestKind::Reflex => "Réflexes",
                    TestKind::Peek => "Peek",
                    TestKind::Warmup => "Échauffement",
                    TestKind::Duel => "Flick en mouvement",
                    TestKind::Counter => "Contre-strafe",
                    _ => "Flick",
                };
                format!("{label} — {:.0} s  ·  {} touchées", self.flick_time_left.max(0.0).ceil(), self.stats.hits)
            }
            Phase::Flick if self.kind == TestKind::Confirm => {
                format!("Confirmation — {} cibles restantes", self.flick_left)
            }
            Phase::Flick => format!("Flick — {} cibles restantes", self.flick_left),
            Phase::TrackWait => "Tracking — placez le viseur sur la cible".to_owned(),
            Phase::Track => format!("Tracking — {:.1} s", self.track_left.max(0.0)),
            Phase::Done => String::new(),
        }
    }
}

pub fn camera(yaw: f32, pitch: f32, hfov_deg: f32) -> Camera3D {
    let aspect = screen_width() / screen_height();
    let vfov = 2.0 * ((hfov_deg.to_radians() / 2.0).tan() / aspect).atan();
    Camera3D {
        position: EYE,
        target: EYE + direction(yaw, pitch),
        up: Vec3::Y,
        fovy: vfov,
        aspect: Some(aspect),
        ..Default::default()
    }
}

pub fn draw_world() {
    clear_background(Color::from_rgba(18, 20, 28, 255));
    draw_plane(vec3(0.0, -0.01, 0.0), vec2(40.0, 40.0), None, Color::from_rgba(34, 38, 50, 255));
    draw_grid(40, 2.0, Color::from_rgba(80, 88, 112, 255), Color::from_rgba(50, 55, 70, 255));

    let wall = Color::from_rgba(28, 32, 44, 255);
    draw_cube(vec3(0.0, 8.0, -40.0), vec3(80.0, 16.0, 0.5), None, wall);
    draw_cube(vec3(0.0, 8.0, 40.0), vec3(80.0, 16.0, 0.5), None, wall);
    draw_cube(vec3(-40.0, 8.0, 0.0), vec3(0.5, 16.0, 80.0), None, wall);
    draw_cube(vec3(40.0, 8.0, 0.0), vec3(0.5, 16.0, 80.0), None, wall);

    for i in 0..12 {
        let pos = direction(i as f32 * 30.0, 0.0) * 24.0 + vec3(0.0, 4.0, 0.0);
        let color = if i == 0 {
            Color::from_rgba(70, 130, 200, 255)
        } else {
            Color::from_rgba(60, 66, 86, 255)
        };
        draw_cube(pos, vec3(1.0, 8.0, 1.0), None, color);
    }
}

fn draw_bot(pos: Vec3, radius: f32, color: Color, humanoid: bool) {
    if humanoid {
        let head = pos + Vec3::Y * radius * 2.1;
        draw_cube(pos, vec3(radius * 1.35, radius * 2.7, radius * 0.7), None, color);
        draw_sphere(head, radius * 0.55, None, Color::from_rgba(255, 214, 180, 255));
    } else {
        draw_sphere(pos, radius, None, color);
    }
}

pub fn draw_target(test: &AimTest) {
    if test.kind == TestKind::Peek {
        let cover = EYE + direction(test.cover_yaw, 0.0) * 7.5 + vec3(0.0, 1.4, 0.0);
        draw_cube(cover, vec3(0.55, 3.6, 2.4), None, Color::from_rgba(48, 54, 72, 255));
        if test.peek_out < 0.2 {
            return;
        }
    }
    if test.phase == Phase::Hidden || test.phase == Phase::Done {
        return;
    }
    if test.kind == TestKind::Duel && !test.target_ready {
        return;
    }
    let radius = test.target_radius();
    let humanoid = test.settings.humanoid && test.kind != TestKind::Tracking;
    if test.kind == TestKind::Switching {
        for (i, &(yaw, pitch)) in test.bots.iter().enumerate() {
            let active = i == test.active;
            let color = if active {
                Color::from_rgba(235, 64, 72, 255)
            } else {
                Color::from_rgba(120, 70, 80, 255)
            };
            draw_bot(target_at(yaw, pitch), radius, color, humanoid);
        }
        return;
    }
    let color = if test.kind == TestKind::Counter && test.stopped {
        Color::from_rgba(70, 220, 140, 255)
    } else {
        match test.phase {
            Phase::Flick => Color::from_rgba(235, 64, 72, 255),
            _ if test.on_target => Color::from_rgba(70, 220, 120, 255),
            _ => Color::from_rgba(245, 160, 50, 255),
        }
    };
    draw_bot(test.target_pos(), radius, color, humanoid);
}

pub const XHAIR_COLORS: &[(&str, Color)] = &[
    ("Turquoise", Color::from_rgba(0, 255, 200, 255)),
    ("Blanc", Color::from_rgba(245, 245, 245, 255)),
    ("Jaune", Color::from_rgba(255, 220, 60, 255)),
    ("Vert", Color::from_rgba(80, 255, 120, 255)),
    ("Rouge", Color::from_rgba(255, 70, 70, 255)),
    ("Cyan", Color::from_rgba(80, 200, 255, 255)),
];
pub const XHAIR_GAPS: &[(&str, f32)] = &[("Serré", 2.0), ("Normal", 5.0), ("Large", 9.0), ("Très large", 14.0)];
pub const XHAIR_LENGTHS: &[(&str, f32)] = &[("Court", 5.0), ("Moyen", 9.0), ("Long", 15.0)];
pub const XHAIR_THICK: &[(&str, f32)] = &[("Fin", 1.0), ("Normal", 2.0), ("Épais", 4.0)];

#[derive(Clone, Copy)]
pub struct Crosshair {
    pub color: usize,
    pub gap: usize,
    pub length: usize,
    pub thick: usize,
    pub dot: bool,
}

impl Default for Crosshair {
    fn default() -> Self {
        Self { color: 0, gap: 1, length: 1, thick: 1, dot: true }
    }
}

pub fn draw_crosshair(crosshair: &Crosshair) {
    draw_crosshair_at(crosshair, screen_width() / 2.0, screen_height() / 2.0);
}

pub fn draw_crosshair_at(crosshair: &Crosshair, cx: f32, cy: f32) {
    let color = XHAIR_COLORS[crosshair.color % XHAIR_COLORS.len()].1;
    let gap = XHAIR_GAPS[crosshair.gap % XHAIR_GAPS.len()].1;
    let len = XHAIR_LENGTHS[crosshair.length % XHAIR_LENGTHS.len()].1;
    let w = XHAIR_THICK[crosshair.thick % XHAIR_THICK.len()].1;
    draw_line(cx - gap - len, cy, cx - gap, cy, w, color);
    draw_line(cx + gap, cy, cx + gap + len, cy, w, color);
    draw_line(cx, cy - gap - len, cx, cy - gap, w, color);
    draw_line(cx, cy + gap, cx, cy + gap + len, w, color);
    if crosshair.dot {
        draw_circle(cx, cy, (w * 0.8).max(1.2), color);
    }
}

#[cfg(test)]
mod calibration_tests {
    use super::*;

    #[test]
    fn only_directed_motion_counts_towards_calibration() {
        assert!(!directed_flick(0.0, 20.0));
        assert!(!directed_flick(0.01, 20.0));
        assert!(!directed_flick(-0.2, 20.0));
        assert!(directed_flick(0.5, 10.0));
        assert!(directed_flick(1.2, 10.0));
    }
}

#[cfg(test)]
mod tracking_tests {
    use super::*;

    #[test]
    fn discovery_path_is_continuous_and_visits_all_four_patterns() {
        let mut last = discovery_track(0.0, 1.0).1;
        let mut samples = [0; 4];
        for i in 1..=800 {
            let t = i as f32 / 800.0;
            let (section, pos) = discovery_track(t, 1.0);
            samples[section] += 1;
            assert!(pos.distance(last) < 1.0);
            assert_eq!(pos.x, -discovery_track(t, -1.0).1.x);
            last = pos;
        }
        assert!(samples.iter().all(|&n| n >= 199));
    }

    #[test]
    fn flick_paths_distinguish_direct_motion_backtracking_and_alternating_deviations() {
        let metrics = |points: &[(f64, f32, f32)]| flick_path(points, Vec2::ZERO, Vec2::X, 10.0);
        assert_eq!(metrics(&[(0.0, 10.0, 0.0)]), (0.0, 0.0, 0.0));
        assert!(metrics(&[(0.0, 12.0, 0.0), (0.1, 10.0, 0.0)]).1 > 0.19);
        let zig = metrics(&[(0.0, 2.0, 2.0), (0.1, 5.0, -2.0), (0.2, 8.0, 2.0), (0.3, 10.0, 0.0)]);
        assert!(zig.0 > 0.0 && zig.2 > 0.0);
    }

    #[test]
    fn path_visits_both_axes_and_stays_above_floor() {
        for radius in [0.78, 1.0] {
            for half in [25.0, 50.0, 80.0] {
                let goals = (0..8).map(|i| track_destination(i, half, true, radius)).collect::<Vec<_>>();
                assert!((goals[0].x - goals[1].x).abs() > half);
                assert!((goals[4].y - goals[5].y).abs() > half * 0.5);
                assert!(goals.iter().all(|p| target_at(p.x, p.y).y > 0.6));
                for sector in 0..8 {
                    assert_eq!(track_destination(sector, half, false, radius).y, 5.0);
                }
            }
        }
    }

    #[test]
    fn correction_windows_are_comparable_across_fps_and_axes() {
        for fps in [60, 120, 240] {
            for axis in [Vec2::X, Vec2::Y] {
                let mut bins = FineMotion::default();
                let mut stats = Stats::default();
                // Rejouer 60 impulsions entières de capteur par seconde pendant 2 s.
                for frame in 0..(2 * fps) {
                    let counts = if frame % (fps / 60) == 0 { axis } else { Vec2::ZERO };
                    bins.observe(counts, 1.0 / fps as f32, vec2(0.1, 0.1), 1.0, &mut stats);
                }
                assert_eq!((stats.fine_windows, stats.coarse_steps), (40, 40));
                assert!(stats.try_finer_dpi());
            }
        }
    }

    #[test]
    fn reaction_clock_stops_once_after_directed_motion() {
        let mut onset = PursuitOnset::default();
        for _ in 0..10 {
            assert!(onset.advance(Vec2::ZERO, Vec2::X, 0.01).is_none());
        }
        assert!(onset.advance(Vec2::Y, Vec2::X, 0.01).is_none());
        let delay = onset.advance(Vec2::X, Vec2::X, 0.01).unwrap();
        assert!((delay - 120.0).abs() < 0.01);
        assert!(onset.advance(Vec2::X, Vec2::X, 0.01).is_none());
    }

    #[test]
    fn stationary_mouse_cannot_start_or_sustain_credit() {
        let travel = vec2(0.0, 1.0);
        assert_eq!(follow_credit(0.0, Vec2::ZERO, travel, 0.016), 0.0);
        assert_eq!(follow_credit(0.0, -travel, travel, 0.016), 0.0);
        let mut grace = follow_credit(0.0, travel, travel, 0.016);
        assert!(grace > 0.0);
        for _ in 0..12 {
            grace = follow_credit(grace, Vec2::ZERO, travel, 0.016);
        }
        assert_eq!(grace, 0.0);
    }

    #[test]
    fn advice_requires_repeated_measurements() {
        let mut stats = Stats::default();
        assert_eq!(stats.tracking_sensitivity_factor(), None);
        stats.follow_samples = 10;
        stats.slow_samples = 7;
        assert_eq!(stats.tracking_sensitivity_factor(), Some(1.05));
        stats.slow_samples = 0;
        stats.fast_samples = 7;
        assert_eq!(stats.tracking_sensitivity_factor(), Some(0.95));
        stats.fast_samples = 5;
        assert_eq!(stats.tracking_sensitivity_factor(), Some(1.0));
        stats.coarse_steps = 15;
        stats.fine_windows = 29;
        assert!(!stats.try_finer_dpi());
        stats.fine_windows = 30;
        assert!(stats.try_finer_dpi());
    }
}
