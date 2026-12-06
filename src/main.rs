#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod aim;
mod dpi_hid;
mod games;
mod mouse_info;
mod persist;
mod sfx;
mod win;

use aim::{
    AimTest, Crosshair, DEFAULT_DURATION, DURATIONS, LIFETIMES, MOTIONS, MissReplay, NORMAL, PRESETS,
    Phase, SIZES, SPEEDS, Settings, Stats, TestKind, XHAIR_COLORS, XHAIR_GAPS, XHAIR_LENGTHS,
    XHAIR_THICK, ZONES,
};
use persist::Entry;
use sfx::Sfx;
use games::GAMES;
use mouse_info::MouseInfo;
use macroquad::miniquad;
use macroquad::prelude::*;
use macroquad::rand::{gen_range, srand};


const RESULTS_FILE: &str = "resultats_sensibilite.txt";
const RECORDS_FILE: &str = "records_entrainement.txt";

const MENU: &[(&str, &str)] = &[
    ("Calibrer ma sensibilité", "Partir de zéro ou affiner mon réglage actuel"),
    ("Entraînement", "Choisir un exercice, un défi ou une routine"),
    ("Historique", "Revoir mes scores et mes sensibilités"),
    ("Réglages et aide", "Personnaliser le viseur, le son et les commandes"),
];

const CALIBRATION_MENU: &[(&str, &str)] = &[
    ("Partir de zéro", "Je connais mon DPI ou je souhaite le mesurer"),
    ("Affiner mon réglage", "Je connais ma sensibilité dans un jeu"),
    ("Retour", "Revenir à l'accueil"),
];

const SETTINGS_MENU: &[(&str, &str)] = &[
    ("Viseur", "Couleur, dimensions et point central"),
    ("Options", "Volume sonore et inversion de l'axe vertical"),
    ("Aide", "Comprendre le DPI, la sensibilité et le champ de vision"),
    ("Retour", "Revenir à l'accueil"),
];

const TRAIN_MENU: &[(&str, &str)] = &[
    ("Flick", "De grands mouvements pour éliminer des cibles éloignées"),
    ("Tracking", "Suivez la boule sur de longues traversées horizontales, verticales et diagonales"),
    ("Micro-ajustements", "De toutes petites corrections autour du viseur"),
    ("Switching", "Alternez rapidement entre deux cibles"),
    ("Réflexes", "Tirez dès que la cible apparaît"),
    ("Peeks", "La cible sort d'un mur : tirez pendant qu'elle est visible"),
    ("Flick en mouvement", "Le viseur dérive, puis une cible apparaît"),
    ("Contre-strafe", "La cible s'arrête net : tirez seulement à ce moment"),
    ("Échauffement", "S'arrête dès que vous retrouvez votre niveau récent"),
    ("Défi du jour", "Les mêmes cibles chaque jour, pour comparer à hier"),
    ("Routine du jour", "10 minutes : flick, vos points faibles, et 15 s de repos entre chaque"),
    ("Retour", "Revenir au menu principal"),
];

const ROUTINE: &[TestKind] = &[TestKind::Flick, TestKind::Tracking, TestKind::Micro, TestKind::Switching, TestKind::Reflex];

/// Records par mode, difficulté et durée. Modes 6 et 7 : flick en mouvement, contre-strafe.
type Records = [[[f32; 4]; 4]; 8];

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Preset,
    Duration,
    Size,
    Speed,
    Motion,
    Lifetime,
    Zone,
    Vertical,
    Shape,
}

fn training_rows(kind: TestKind) -> &'static [Row] {
    match kind {
        TestKind::Tracking => &[Row::Preset, Row::Duration, Row::Size, Row::Speed, Row::Vertical, Row::Zone],
        TestKind::Micro => &[Row::Preset, Row::Duration, Row::Size, Row::Zone, Row::Shape],
        TestKind::Switching => &[Row::Preset, Row::Duration, Row::Size, Row::Motion, Row::Zone, Row::Shape],
        TestKind::Reflex => &[Row::Preset, Row::Duration, Row::Size, Row::Zone, Row::Shape],
        TestKind::Peek => &[Row::Preset, Row::Duration, Row::Size, Row::Speed, Row::Shape],
        TestKind::Warmup => &[Row::Preset, Row::Size, Row::Shape],
        _ => &[Row::Preset, Row::Duration, Row::Size, Row::Motion, Row::Lifetime, Row::Zone, Row::Shape],
    }
}

fn cycle(value: usize, len: usize, delta: i32) -> usize {
    (value as i32 + delta).rem_euclid(len as i32) as usize
}

fn row_label(row: Row) -> &'static str {
    match row {
        Row::Preset => "Difficulté",
        Row::Duration => "Durée",
        Row::Size => "Taille des cibles",
        Row::Speed => "Vitesse de la cible",
        Row::Motion => "Cibles mobiles",
        Row::Lifetime => "Durée de vie des cibles",
        Row::Zone => "Zone d'apparition",
        Row::Vertical => "Mouvements verticaux",
        Row::Shape => "Forme des cibles",
    }
}

fn row_value(row: Row, settings: &Settings) -> &'static str {
    match row {
        Row::Preset => settings.matching_preset().map_or("Personnalisé", |p| PRESETS[p]),
        Row::Duration => DURATIONS[settings.duration].0,
        Row::Size => SIZES[settings.size].0,
        Row::Speed => SPEEDS[settings.speed].0,
        Row::Motion => MOTIONS[settings.motion].0,
        Row::Lifetime => LIFETIMES[settings.lifetime].0,
        Row::Zone => ZONES[settings.zone].0,
        Row::Vertical => {
            if settings.vertical {
                "Oui"
            } else {
                "Non"
            }
        }
        Row::Shape => {
            if settings.humanoid {
                "Humanoïde"
            } else {
                "Sphère"
            }
        }
    }
}

fn adjust_row(row: Row, settings: &mut Settings, delta: i32) {
    match row {
        Row::Preset => {
            let preset = settings.matching_preset().map_or(NORMAL, |p| cycle(p, PRESETS.len(), delta));
            *settings = Settings::preset(preset, settings.duration);
        }
        Row::Duration => settings.duration = cycle(settings.duration, DURATIONS.len(), delta),
        Row::Size => settings.size = cycle(settings.size, SIZES.len(), delta),
        Row::Speed => settings.speed = cycle(settings.speed, SPEEDS.len(), delta),
        Row::Motion => settings.motion = cycle(settings.motion, MOTIONS.len(), delta),
        Row::Lifetime => settings.lifetime = cycle(settings.lifetime, LIFETIMES.len(), delta),
        Row::Zone => settings.zone = cycle(settings.zone, ZONES.len(), delta),
        Row::Vertical => settings.vertical = !settings.vertical,
        Row::Shape => settings.humanoid = !settings.humanoid,
    }
}

fn settings_summary(settings: &Settings) -> String {
    let preset = settings.matching_preset().map_or("Personnalisé", |p| PRESETS[p]);
    format!("{preset}  ·  {}", DURATIONS[settings.duration].0)
}

fn record_index(kind: TestKind) -> Option<usize> {
    match kind {
        TestKind::Flick => Some(0),
        TestKind::Tracking => Some(1),
        TestKind::Micro => Some(2),
        TestKind::Switching => Some(3),
        TestKind::Reflex => Some(4),
        TestKind::Peek => Some(5),
        TestKind::Duel => Some(6),
        TestKind::Counter => Some(7),
        TestKind::Calibration | TestKind::Warmup | TestKind::Live | TestKind::Confirm => None,
    }
}

fn history_index(kind: TestKind) -> Option<usize> {
    match kind {
        TestKind::Warmup => Some(6),
        TestKind::Duel => Some(7),
        TestKind::Counter => Some(8),
        _ => record_index(kind),
    }
}

fn load_records() -> Records {
    let mut records = [[[0.0; 4]; 4]; 8];
    let Ok(text) = std::fs::read_to_string(RECORDS_FILE) else {
        return records;
    };
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if let [mode, preset, duration, score] = parts[..]
            && let (Ok(mode), Ok(preset), Ok(duration), Ok(score)) =
                (mode.parse::<usize>(), preset.parse::<usize>(), duration.parse::<usize>(), score.parse())
            && mode < 8
            && preset < PRESETS.len()
            && duration < DURATIONS.len()
        {
            records[mode][preset][duration] = score;
        }
    }
    records
}

fn mode_name(kind: TestKind) -> &'static str {
    match kind {
        TestKind::Calibration => "Trouver ma sensibilité",
        TestKind::Live => "Réglage en direct",
        TestKind::Flick => "Flick",
        TestKind::Tracking => "Tracking",
        TestKind::Micro => "Micro-ajustements",
        TestKind::Switching => "Switching",
        TestKind::Reflex => "Réflexes",
        TestKind::Peek => "Peeks",
        TestKind::Warmup => "Échauffement",
        TestKind::Confirm => "Confirmation",
        TestKind::Duel => "Flick en mouvement",
        TestKind::Counter => "Contre-strafe",
    }
}

fn routine_settings() -> Settings {
    Settings::preset(NORMAL, DURATIONS.len() - 1)
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Aim Calibration".to_owned(),
        fullscreen: true,
        high_dpi: true,
        sample_count: 4,
        platform: miniquad::conf::Platform {
            swap_interval: Some(0),
            ..Default::default()
        },
        ..Default::default()
    }
}

struct Ui {
    font: Option<Font>,
}

impl Ui {
    fn load() -> Self {
        let font = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf")
            .ok()
            .and_then(|bytes| load_ttf_font_from_bytes(&bytes).ok());
        Self { font }
    }

    fn scale() -> f32 {
        screen_height() / 1080.0
    }

    fn width(&self, s: &str, size: f32) -> f32 {
        measure_text(s, self.font.as_ref(), (size * Self::scale()) as u16, 1.0).width
    }

    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        let params = TextParams {
            font: self.font.as_ref(),
            font_size: (size * Self::scale()) as u16,
            color,
            ..Default::default()
        };
        draw_text_ex(s, x, y * Self::scale(), params);
    }

    fn center(&self, s: &str, y: f32, size: f32, color: Color) {
        self.center_at(s, screen_width() / 2.0, y, size, color);
    }

    fn center_at(&self, s: &str, cx: f32, y: f32, size: f32, color: Color) {
        self.text(s, cx - self.width(s, size) / 2.0, y, size, color);
    }
}

const WHITE_SOFT: Color = Color::new(0.92, 0.93, 0.96, 1.0);
const GREY: Color = Color::new(0.6, 0.63, 0.7, 1.0);
const ACCENT: Color = Color::new(0.0, 1.0, 0.78, 1.0);
const GOLD: Color = Color::new(1.0, 0.8, 0.3, 1.0);
const RED: Color = Color::new(1.0, 0.4, 0.4, 1.0);

#[derive(PartialEq, Clone, Copy)]
enum Screen {
    MainMenu,
    CalibrationMenu,
    SettingsMenu,
    TrainMenu,
    Setup,
    TrainingIntro,
    TrainingResult,
    Crosshair,
    Options,
    History,
    RoutineBrief,
    RoutineRest,
    RoutineSummary,
    Playing,
    Paused,
    ConfirmIntro,
    PhysicalDpi,
    RestoreDpi,
    Final,
    Transfer,
    FollowAdvice,
    Help,
    DpiMeasure,
    HardwareDpi,
}

#[derive(Clone, Copy, PartialEq)]
enum TrialStage {
    Explore,
    Narrow,
    Initial,
    Replay,
    Sensor,
}

const DAILY_SEED: u64 = 0xA11_DA17;
const DISCOVERY_CM: [f32; 3] = [24.0, 8.0, 72.0];

const TRANSFER_STEPS: [&str; 4] = [
    "J'ai ouvert les options souris du jeu",
    "J'ai collé la sensibilité (touche C sur le résultat)",
    "L'accélération de la souris est désactivée dans le jeu",
    "L'entrée brute est activée, si le jeu la propose",
];

const MEASURE_REFS: &[(&str, f32)] = &[
    ("Carte bancaire (8,56 cm)", 8.56),
    ("Règle — 10 cm", 10.0),
    ("Règle — 20 cm", 20.0),
];

struct App {
    ui: Ui,
    screen: Screen,
    mode: TestKind,
    from_zero: bool,
    calibrated_training_cm: Option<f32>,
    menu_pointer: Option<Vec2>,
    menu_sel: usize,
    calibration_sel: usize,
    settings_sel: usize,
    train_sel: usize,
    help_return: Screen,
    crosshair: Crosshair,
    xhair_row: usize,
    history: Vec<Entry>,
    history_mode: usize,
    v_ratio: f32,
    ads_ratio: f32,
    invert_y: bool,
    volume: u8,
    options_row: usize,
    worst_miss: Option<MissReplay>,
    week: i64,
    week_done: u32,
    week_goal: u32,
    warmup_rate: f32,
    warmup_reached: bool,
    live_note: Option<String>,
    session_stats: Option<Stats>,
    pointer_accel: bool,
    game_tunes: Vec<persist::GameTune>,
    routine_plan: Vec<TestKind>,
    routine_focus: Vec<bool>,
    rest_until: f64,
    sens_history: Vec<persist::SensEntry>,
    live_path_cm: Vec<f32>,
    confirm_cm: [f32; 3],
    confirm_order: Vec<usize>,
    stage: TrialStage,
    initial_scores: [f32; 3],
    initial_components: [[f32; 6]; 3],
    decision_note: String,
    dpi_windows: (u32, u32),
    original_dpi: f32,
    sensor_text: String,
    reliability: String,
    sensor_result: String,
    sensor_short: bool,
    request_dpi_test: bool,
    confirm_slot: usize,
    confirm_stats: [Option<Stats>; 3],
    last_elapsed: f32,
    in_routine: bool,
    in_daily: bool,
    transfer: u8,
    transfer_row: usize,
    pointer_speed: u32,
    routine_i: usize,
    routine_scores: Vec<(TestKind, f32)>,
    sfx: Sfx,
    train: Settings,
    train_row: usize,
    result_settings: Settings,
    train_cm: f32,
    training_result: Option<Stats>,
    records: Records,
    new_record: bool,
    field: usize,
    dpi_text: String,
    sens_text: String,
    v_sens_text: String,
    ads_text: String,
    fov_text: String,
    game: usize,
    error: Option<String>,
    notice: Option<String>,
    dpi: f32,
    fov: f32,
    base_cm: f32,
    test: Option<AimTest>,
    last_mouse: Option<Vec2>,
    measure_ref: usize,
    measures: Vec<f32>,
    measuring: bool,
    measure_counts: Vec2,
    measure_error: Option<String>,
    mice: Vec<MouseInfo>,
    dpi_reply: Option<std::sync::mpsc::Receiver<dpi_hid::Scan>>,
    dpi_readings: Vec<dpi_hid::Reading>,
    dpi_index: usize,
    dpi_unavailable: Vec<String>,
    auto_dpi: bool,
    dpi_return: Screen,
    dpi_source: String,
}

impl App {
    fn new(sfx: Sfx) -> Self {
        let profile = persist::load_profile();
        Self {
            ui: Ui::load(),
            screen: Screen::MainMenu,
            mode: TestKind::Calibration,
            from_zero: false,
            calibrated_training_cm: None,
            menu_pointer: None,
            menu_sel: 0,
            calibration_sel: 0,
            settings_sel: 0,
            train_sel: 0,
            help_return: Screen::MainMenu,
            crosshair: profile.crosshair,
            xhair_row: 0,
            history: persist::load_history(),
            history_mode: 0,
            v_ratio: 1.0,
            ads_ratio: 1.0,
            invert_y: profile.invert_y,
            volume: profile.volume,
            options_row: 0,
            worst_miss: None,
            week: profile.week,
            week_done: profile.week_done,
            week_goal: profile.week_goal,
            warmup_rate: 0.0,
            warmup_reached: false,
            live_note: None,
            session_stats: None,
            pointer_accel: win::enhance_pointer_precision(),
            game_tunes: profile.games,
            routine_plan: Vec::new(),
            routine_focus: Vec::new(),
            rest_until: 0.0,
            sens_history: persist::load_sens_history(),
            live_path_cm: Vec::new(),
            confirm_cm: [0.0; 3],
            confirm_order: vec![0, 1, 2],
            stage: TrialStage::Initial,
            initial_scores: [0.0; 3],
            initial_components: [[0.0; 6]; 3],
            decision_note: String::new(),
            dpi_windows: (0, 0),
            original_dpi: 800.0,
            sensor_text: String::new(),
            reliability: String::new(),
            sensor_result: String::new(),
            sensor_short: false,
            request_dpi_test: false,
            confirm_slot: 0,
            confirm_stats: [None, None, None],
            last_elapsed: 0.0,
            in_routine: false,
            in_daily: false,
            transfer: profile.transfer,
            transfer_row: 0,
            pointer_speed: win::pointer_speed(),
            routine_i: 0,
            routine_scores: Vec::new(),
            sfx,
            train: profile.train,
            train_row: 0,
            result_settings: Settings::preset(NORMAL, DEFAULT_DURATION),
            train_cm: games::DEFAULT_CM_PER_360,
            training_result: None,
            records: load_records(),
            new_record: false,
            field: 0,
            dpi_text: profile.dpi,
            sens_text: profile.sens,
            v_sens_text: profile.vsens,
            ads_text: profile.ads,
            fov_text: profile.fov,
            game: profile.game.min(GAMES.len()),
            error: None,
            notice: None,
            dpi: 800.0,
            fov: 103.0,
            base_cm: 0.0,
            test: None,
            last_mouse: None,
            measure_ref: 0,
            measures: Vec::new(),
            measuring: false,
            measure_counts: Vec2::ZERO,
            measure_error: None,
            mice: mouse_info::detect(),
            dpi_reply: None,
            dpi_readings: Vec::new(),
            dpi_index: 0,
            dpi_unavailable: Vec::new(),
            auto_dpi: false,
            dpi_return: Screen::Setup,
            dpi_source: "Valeur enregistrée ou par défaut".to_owned(),
        }
    }

    /// Le dernier choix de jeu (index `GAMES.len()`) signifie « je ne connais pas ma sensibilité ».
    fn unknown_game(&self) -> bool {
        self.game == GAMES.len()
    }

    fn measured_dpi(&self) -> Option<f32> {
        if self.measures.is_empty() {
            None
        } else {
            Some(self.measures.iter().sum::<f32>() / self.measures.len() as f32)
        }
    }

    fn grab(&mut self, on: bool) {
        set_cursor_grab(on);
        show_mouse(!on);
        self.last_mouse = None;
    }

    /// Avec le curseur capturé et `high_dpi`, macroquad cumule les comptes bruts (WM_INPUT).
    fn mouse_counts(&mut self) -> Vec2 {
        let (x, y) = mouse_position();
        let pos = vec2(x, y) * miniquad::window::dpi_scale();
        let delta = self.last_mouse.map_or(Vec2::ZERO, |last| pos - last);
        self.last_mouse = Some(pos);
        delta
    }

    /// Valide les champs de réglage ; renvoie la sensibilité en cm/360°.
    fn read_settings(&mut self) -> Option<f32> {
        let parse = |s: &str| s.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0);
        let Some(dpi) = parse(&self.dpi_text).filter(|dpi| (50.0..=64000.0).contains(dpi)) else {
            self.error = Some("Le DPI doit être compris entre 50 et 64000.".to_owned());
            return None;
        };
        if self.from_zero {
            self.dpi = dpi;
            self.fov = 103.0;
            self.v_ratio = 1.0;
            self.ads_ratio = 1.0;
            self.error = None;
            self.notice = None;
            return Some(DISCOVERY_CM[0]);
        }
        let sens = if self.unknown_game() { Some(1.0) } else { parse(&self.sens_text) };
        let (Some(sens), Some(fov)) = (sens, parse(&self.fov_text)) else {
            self.error = Some("Vérifiez la sensibilité et le FOV.".to_owned());
            return None;
        };
        if !(60.0..=130.0).contains(&fov) {
            self.error = Some("Le FOV horizontal doit être compris entre 60 et 130.".to_owned());
            return None;
        }
        let vsens = parse(&self.v_sens_text).unwrap_or(1.0);
        if !(0.1..=2.0).contains(&vsens) {
            self.error = Some("La sensibilité verticale doit être comprise entre 0,1 et 2.".to_owned());
            return None;
        }
        self.v_ratio = vsens;
        let ads = parse(&self.ads_text).unwrap_or(1.0);
        if !(0.1..=2.0).contains(&ads) {
            self.error = Some("La sensibilité en visée doit être comprise entre 0,1 et 2.".to_owned());
            return None;
        }
        self.ads_ratio = ads;
        let cm = match GAMES.get(self.game) {
            Some(game) => games::cm_per_360(game.yaw, sens, dpi),
            None => games::DEFAULT_CM_PER_360,
        };
        if !(5.0..=200.0).contains(&cm) {
            self.error = Some(format!("{cm:.1} cm/360° semble irréaliste : vérifiez vos valeurs."));
            return None;
        }
        self.error = None;
        self.notice = None;
        self.dpi = dpi;
        self.fov = fov;
        Some(cm)
    }

    fn start(&mut self, live: bool) {
        let Some(cm) = self.read_settings() else { return };
        self.start_with_cm(live, cm);
    }

    fn start_with_cm(&mut self, live: bool, cm: f32) {
        match self.mode {
            TestKind::Calibration if self.from_zero => {
                self.live_path_cm.clear();
                self.live_note = None;
                self.session_stats = None;
                self.begin_confirm(cm, None);
                self.confirm_cm = DISCOVERY_CM;
                self.stage = TrialStage::Explore;
            }
            TestKind::Calibration if live => {
                self.stage = TrialStage::Initial;
                self.base_cm = cm;
                self.train_cm = cm;
                self.live_note = None;
                self.spawn_test_at(cm, TestKind::Live, self.train);
                self.grab(true);
                self.screen = Screen::Playing;
            }
            TestKind::Calibration => {
                self.base_cm = cm;
                self.live_note = None;
                self.session_stats = None;
                self.live_path_cm.clear();
                self.begin_confirm(cm, None);
            }
            _ => {
                self.train_cm = cm;
                if self.in_daily {
                    self.train = Settings::preset(NORMAL, DEFAULT_DURATION);
                    self.mode = TestKind::Flick;
                    self.screen = Screen::Playing;
                    self.spawn_test(cm);
                    self.grab(true);
                } else if self.in_routine {
                    self.routine_i = 0;
                    self.routine_scores.clear();
                    self.build_routine();
                    self.mode = self.routine_plan[0];
                    self.train = routine_settings();
                    self.screen = Screen::RoutineBrief;
                } else {
                    self.screen = Screen::TrainingIntro;
                }
            }
        }
        self.save_profile();
    }

    fn spawn_test(&mut self, cm: f32) {
        self.spawn_test_at(cm, self.mode, self.train);
    }

    fn spawn_test_at(&mut self, cm: f32, kind: TestKind, settings: Settings) {
        if kind == TestKind::Warmup {
            self.warmup_reached = false;
            let rates: Vec<f32> = self
                .history
                .iter()
                .filter(|entry| entry.mode == 0 && entry.duration > 1.0)
                .rev()
                .take(5)
                .map(|entry| entry.score / entry.duration)
                .collect();
            self.warmup_rate = if rates.is_empty() { 0.0 } else { rates.iter().sum::<f32>() / rates.len() as f32 * 0.9 };
        }
        let deg_per_count = games::deg_per_count(cm, self.dpi);
        if self.in_daily && kind == TestKind::Flick {
            srand(DAILY_SEED);
        }
        self.worst_miss = None;
        self.test = Some(AimTest::new(deg_per_count, kind, settings, self.v_ratio, self.ads_ratio, self.invert_y));
    }

    fn bump_week(&mut self) {
        let week = persist::current_week();
        if self.week != week {
            self.week = week;
            self.week_done = 0;
        }
        self.week_done = self.week_done.saturating_add(1);
    }

    fn cycle_goal(&mut self, delta: i32) {
        let goals = persist::WEEK_GOALS;
        let index = goals.iter().position(|goal| *goal == self.week_goal).unwrap_or(1);
        self.week_goal = goals[cycle(index, goals.len(), delta)];
        self.save_profile();
    }

    fn update_options(&mut self, escape: bool) {
        if escape || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            self.sfx.set_volume(self.volume);
            self.save_profile();
            self.screen = Screen::SettingsMenu;
            return;
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::Up) {
            self.options_row = 1 - self.options_row;
        }
        let delta = if is_key_pressed(KeyCode::Right) { 1 } else if is_key_pressed(KeyCode::Left) { -1 } else { 0 };
        if delta == 0 {
            return;
        }
        if self.options_row == 0 {
            self.invert_y = !self.invert_y;
        } else {
            self.volume = (self.volume as i16 + delta * 10).clamp(0, 100) as u8;
            self.sfx.set_volume(self.volume);
            self.sfx.hit();
        }
        self.save_profile();
    }

    fn view_fov(&self) -> f32 {
        if self.test.as_ref().is_some_and(|test| test.zoomed) { self.fov / aim::ADS_ZOOM } else { self.fov }
    }

    fn remember_game(&mut self) {
        let slot = self.game.min(self.game_tunes.len().saturating_sub(1));
        if let Some(tune) = self.game_tunes.get_mut(slot) {
            tune.sens = self.sens_text.clone();
            tune.fov = self.fov_text.clone();
            tune.vsens = self.v_sens_text.clone();
            tune.ads = self.ads_text.clone();
        }
    }

    fn apply_game(&mut self) {
        let slot = self.game.min(self.game_tunes.len().saturating_sub(1));
        if let Some(tune) = self.game_tunes.get(slot) {
            self.sens_text = tune.sens.clone();
            self.fov_text = tune.fov.clone();
            self.v_sens_text = tune.vsens.clone();
            self.ads_text = tune.ads.clone();
        }
    }

    /// Flick, puis les deux exercices les plus loin de leur record, chacun retravaillé.
    fn build_routine(&mut self) {
        const POOL: [TestKind; 5] = [
            TestKind::Tracking,
            TestKind::Micro,
            TestKind::Switching,
            TestKind::Reflex,
            TestKind::Peek,
        ];
        let mut ranked = Vec::new();
        for kind in POOL {
            let Some(mode) = record_index(kind) else { continue };
            let scores: Vec<f32> = self.history.iter().filter(|entry| entry.mode == mode).map(|entry| entry.score).collect();
            if scores.len() < 2 {
                continue;
            }
            let best = scores.iter().copied().fold(0.0f32, f32::max);
            if best <= 0.0 {
                continue;
            }
            let n = scores.len().min(5);
            let recent = scores[scores.len() - n..].iter().sum::<f32>() / n as f32;
            ranked.push((kind, recent / best));
        }
        ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
        let plan = if ranked.len() >= 2 {
            vec![TestKind::Flick, ranked[0].0, ranked[1].0, ranked[0].0, TestKind::Flick]
        } else if let Some((kind, _)) = ranked.first() {
            let filler = POOL.into_iter().find(|item| item != kind).unwrap_or(TestKind::Tracking);
            vec![TestKind::Flick, *kind, filler, *kind, TestKind::Flick]
        } else {
            ROUTINE.to_vec()
        };
        let weak: Vec<TestKind> = ranked.iter().take(2).map(|(kind, _)| *kind).collect();
        self.routine_focus = if ranked.is_empty() {
            vec![false; plan.len()]
        } else {
            plan.iter().enumerate().map(|(i, kind)| i != 0 && i + 1 != plan.len() && weak.contains(kind)).collect()
        };
        self.routine_plan = plan;
    }

    fn save_profile(&mut self) {
        self.remember_game();
        persist::save_profile(&persist::Profile {
            dpi: self.dpi_text.clone(),
            sens: self.sens_text.clone(),
            fov: self.fov_text.clone(),
            vsens: self.v_sens_text.clone(),
            ads: self.ads_text.clone(),
            invert_y: self.invert_y,
            volume: self.volume,
            week: self.week,
            week_done: self.week_done,
            week_goal: self.week_goal,
            transfer: self.transfer,
            game: self.game,
            games: self.game_tunes.clone(),
            train: self.train,
            crosshair: self.crosshair,
        });
    }

    /// Met à jour la sélection d'un menu. Renvoie `(sélection, validé)`.
    fn menu_action(&mut self, len: usize, mut sel: usize, clicked: bool) -> (usize, bool) {
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::Tab) {
            sel = cycle(sel, len, 1);
        }
        if is_key_pressed(KeyCode::Up) {
            sel = cycle(sel, len, -1);
        }
        let (mx, my) = mouse_position();
        let hovered = (0..len).find(|&i| menu_rect(i, len).contains(vec2(mx, my)));
        let pointer = vec2(mx, my);
        let moved = self.menu_pointer.replace(pointer) != Some(pointer);
        if (moved || clicked) && let Some(i) = hovered {
            sel = i;
        }
        let activate = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || (clicked && hovered.is_some());
        (sel, activate)
    }

    fn update_crosshair(&mut self, escape: bool) {
        const ROWS: usize = 5;
        if escape || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            self.save_profile();
            self.screen = Screen::SettingsMenu;
            return;
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::Tab) {
            self.xhair_row = cycle(self.xhair_row, ROWS, 1);
        }
        if is_key_pressed(KeyCode::Up) {
            self.xhair_row = cycle(self.xhair_row, ROWS, -1);
        }
        let delta = if is_key_pressed(KeyCode::Right) { 1 } else if is_key_pressed(KeyCode::Left) { -1 } else { 0 };
        if delta != 0 {
            let crosshair = &mut self.crosshair;
            match self.xhair_row {
                0 => crosshair.color = cycle(crosshair.color, XHAIR_COLORS.len(), delta),
                1 => crosshair.gap = cycle(crosshair.gap, XHAIR_GAPS.len(), delta),
                2 => crosshair.length = cycle(crosshair.length, XHAIR_LENGTHS.len(), delta),
                3 => crosshair.thick = cycle(crosshair.thick, XHAIR_THICK.len(), delta),
                _ => crosshair.dot = !crosshair.dot,
            }
            self.save_profile();
        }
    }

    fn open_help(&mut self) {
        self.help_return = self.screen;
        self.screen = Screen::Help;
    }

    fn open_calibration(&mut self, from_zero: bool) {
        self.from_zero = from_zero;
        self.field = 0;
        self.in_daily = false;
        self.in_routine = false;
        self.error = None;
        self.mode = TestKind::Calibration;
        self.screen = Screen::Setup;
        self.auto_dpi = true;
        self.scan_hardware();
    }

    fn activate_train(&mut self, item: usize) {
        self.from_zero = false;
        const MODES: [TestKind; 9] = [
            TestKind::Flick,
            TestKind::Tracking,
            TestKind::Micro,
            TestKind::Switching,
            TestKind::Reflex,
            TestKind::Peek,
            TestKind::Duel,
            TestKind::Counter,
            TestKind::Warmup,
        ];
        self.in_daily = false;
        if let Some(mode) = MODES.get(item) {
            self.mode = *mode;
            self.in_routine = false;
            self.error = None;
            self.screen = Screen::Setup;
        } else if item == MODES.len() {
            self.in_daily = true;
            self.in_routine = false;
            self.mode = TestKind::Flick;
            self.error = None;
            self.screen = Screen::Setup;
        } else if item == MODES.len() + 1 {
            self.in_routine = true;
            self.mode = TestKind::Flick;
            self.error = None;
            self.screen = Screen::Setup;
        } else {
            self.screen = Screen::MainMenu;
        }
        if self.screen == Screen::Setup && let Some(cm) = self.calibrated_training_cm.take() {
            self.start_with_cm(false, cm);
        } else if self.screen == Screen::Setup {
            self.auto_dpi = true;
            self.scan_hardware();
        }
    }

    /// Les records ne sont tenus que pour les difficultés prédéfinies.
    fn record_slot(&mut self, settings: &Settings) -> Option<&mut f32> {
        let mode = record_index(self.mode)?;
        let preset = settings.matching_preset()?;
        Some(&mut self.records[mode][preset][settings.duration])
    }

    fn record(&self, settings: &Settings) -> Option<f32> {
        let mode = record_index(self.mode)?;
        let preset = settings.matching_preset()?;
        Some(self.records[mode][preset][settings.duration])
    }

    fn finish_training(&mut self, stats: Stats) {
        let score = stats.training_score(self.mode);
        let settings = self.train;
        self.new_record = false;
        if !self.in_daily
            && let Some(best) = self.record_slot(&settings)
            && score > *best
        {
            *best = score;
            self.new_record = true;
        }
        if self.new_record {
            self.save_records();
        }
        self.result_settings = settings;
        self.training_result = Some(stats.clone());
        self.bump_week();
        self.save_profile();
        let history_mode = if self.in_daily { Some(9) } else { history_index(self.mode) };
        if let Some(mode) = history_mode {
            let note = if self.in_daily {
                format!("défi · précision {:.0} %", stats.accuracy() * 100.0)
            } else {
                match self.mode {
                    TestKind::Tracking => format!("suivi {:.0} %", stats.tracking_pct()),
                    TestKind::Reflex => format!("réaction {:.0} ms", stats.avg_flick_ms()),
                    _ => format!("précision {:.0} %", stats.accuracy() * 100.0),
                }
            };
            let duration = if self.mode == TestKind::Warmup {
                self.last_elapsed.max(1.0)
            } else {
                DURATIONS[self.result_settings.duration].1
            };
            let entry = Entry {
                time: miniquad::date::now(),
                mode,
                score: stats.training_score(self.mode),
                duration,
                note,
            };
            persist::append_history(&entry);
            self.history.push(entry);
        }
        if self.in_routine {
            self.routine_scores.push((self.mode, stats.training_score(self.mode)));
            self.routine_i += 1;
            if self.routine_i >= self.routine_plan.len() {
                self.in_routine = false;
                self.screen = Screen::RoutineSummary;
            } else {
                self.mode = self.routine_plan[self.routine_i];
                self.train = routine_settings();
                self.rest_until = miniquad::date::now() + 15.0;
                self.screen = Screen::RoutineRest;
            }
        } else {
            self.screen = Screen::TrainingResult;
        }
    }

    fn save_records(&self) {
        let mut out = String::new();
        for (mode, presets) in self.records.iter().enumerate() {
            for (preset, durations) in presets.iter().enumerate() {
                for (duration, score) in durations.iter().enumerate() {
                    if *score > 0.0 {
                        out += &format!("{mode} {preset} {duration} {score}\n");
                    }
                }
            }
        }
        let _ = std::fs::write(RECORDS_FILE, out);
    }

    fn finish_live(&mut self, stats: Stats, mult: f32, step: f32, locked: bool, path: Vec<f32>) {
        if stats.calibration_flicks < aim::MIN_CALIBRATION_FLICKS {
            self.error = Some(format!(
                "{} gestes mesurés sur {} requis. Relancez et déplacez le viseur vers les cibles avant de cliquer.",
                stats.calibration_flicks, aim::MIN_CALIBRATION_FLICKS
            ));
            self.screen = Screen::Setup;
            return;
        }
        let start = self.base_cm;
        self.live_path_cm = path.into_iter().map(|factor| start / factor.max(0.05)).collect();
        let found = start / mult;
        if self.live_path_cm.last().is_none_or(|cm| (cm - found).abs() > 0.05) {
            self.live_path_cm.push(found);
        }
        if self.live_path_cm.len() == 1 {
            self.live_path_cm.push(found);
        }
        self.base_cm = found;
        self.live_note = Some(if locked {
            format!("Réglage stabilisé pendant le jeu, à environ ±{:.0} %.", (step * 100.0).max(1.0))
        } else {
            "La session s'est terminée avant stabilisation. Relancez pour affiner.".to_owned()
        });
        self.session_stats = Some(stats);
        let starting_cm = (!self.from_zero && !self.unknown_game()).then_some(start);
        self.begin_confirm(found, starting_cm);
    }

    fn begin_confirm(&mut self, found: f32, starting_cm: Option<f32>) {
        self.confirm_cm = trial_settings(found, starting_cm);
        self.stage = TrialStage::Initial;
        self.original_dpi = self.dpi;
        self.reliability.clear();
        self.decision_note.clear();
        self.dpi_windows = (0, 0);
        self.sensor_result.clear();
        self.sensor_short = false;
        self.request_dpi_test = false;
        self.confirm_order = vec![0, 1, 2];
        for i in (1..3).rev() {
            self.confirm_order.swap(i, gen_range(0, i + 1));
        }
        self.confirm_slot = 0;
        self.confirm_stats = [None, None, None];
        self.error = None;
        self.screen = Screen::ConfirmIntro;
    }

    fn launch_trial(&mut self) {
        let cm = self.confirm_cm[self.confirm_order[self.confirm_slot]];
        let short = self.stage == TrialStage::Replay || (self.stage == TrialStage::Sensor && self.sensor_short);
        let seed = if short { 0xDEC1_DE02 } else { 0xCA11_BA7E };
        srand(seed);
        self.spawn_test_at(cm, TestKind::Confirm, self.train);
        self.test.as_mut().unwrap().configure_trial(seed, short, self.from_zero);
        self.grab(true);
        self.screen = Screen::Playing;
    }

    fn finish_trial(&mut self, stats: Stats) {
        if stats.trial_score().is_none() {
            self.error = Some("Mesure insuffisante. Touchez au moins cinq cibles puis accompagnez la boule.".to_owned());
            self.screen = Screen::ConfirmIntro;
            return;
        }
        let index = self.confirm_order[self.confirm_slot];
        if self.stage == TrialStage::Sensor {
            let reference = self.confirm_stats[index].as_ref().unwrap().trial_score().unwrap();
            let gain = stats.trial_score().unwrap() - reference;
            if gain > 3.0 {
                self.sensor_result = format!("DPI confirmé sur le même parcours (+{gain:.1} points).");
                self.session_stats = Some(stats);
                self.settle_sens(self.confirm_cm[index]);
            } else {
                self.sensor_result = format!("DPI initial retenu : écart du second essai {gain:+.1} points.");
                self.screen = Screen::RestoreDpi;
            }
            return;
        }
        self.dpi_windows.0 += stats.fine_windows;
        self.dpi_windows.1 += stats.coarse_steps;
        self.confirm_stats[index] = Some(stats);
        self.error = None;
        self.confirm_slot += 1;
        if self.confirm_slot < self.confirm_order.len() {
            self.launch_trial();
            return;
        }
        let components = self.confirm_stats.each_ref().map(|trial| trial.as_ref().unwrap().trial_components().unwrap());
        let scores = components.map(|c| c.iter().sum::<f32>());
        let mut ranking = [0usize, 1, 2];
        ranking.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
        let first = ranking[0];
        let second = ranking[1];
        if matches!(self.stage, TrialStage::Explore | TrialStage::Narrow) {
            let exploring = self.stage == TrialStage::Explore;
            let best = self.confirm_cm[first];
            let request_dpi_test = self.request_dpi_test;
            self.begin_confirm(best, None);
            self.request_dpi_test = request_dpi_test;
            if exploring {
                let factor = 3.0_f32.sqrt();
                self.confirm_cm = [best, (best / factor).max(5.0), (best * factor).min(200.0)];
                self.stage = TrialStage::Narrow;
            }
            self.base_cm = best;
            self.launch_trial();
            return;
        }
        let best = if self.stage == TrialStage::Initial {
            self.initial_scores = scores;
            self.initial_components = components;
            if scores[first] - scores[second] <= 3.0 {
                // Inverser l'ordre de passage des deux finalistes.
                self.confirm_order.retain(|&i| i == first || i == second);
                self.confirm_order.reverse();
                self.confirm_slot = 0;
                self.stage = TrialStage::Replay;
                self.launch_trial();
                return;
            }
            self.reliability = format!("Résultat stable sur ce parcours : avance de {:.1} points.", scores[first] - scores[second]);
            winning_trial(scores)
        } else {
            let a = self.confirm_order[0];
            let b = self.confirm_order[1];
            let (selected, stable, gap) = replay_winner([a, b], self.initial_scores, scores);
            self.reliability = if stable {
                format!("Résultat stable : même gagnant sur deux parcours (+{gap:.1} points en moyenne).")
            } else {
                format!("Estimation provisoire : départage serré ou contradictoire ({gap:.1} points en moyenne).")
            };
            selected
        };
        let winner = self.confirm_stats[best].as_ref().unwrap().clone();
        let rival = if self.stage == TrialStage::Replay {
            *self.confirm_order.iter().find(|&&i| i != best).unwrap()
        } else { *ranking.iter().find(|&&i| i != best).unwrap() };
        let compared = if self.stage == TrialStage::Replay {
            std::array::from_fn(|i| std::array::from_fn(|j| (self.initial_components[i][j] + components[i][j]) * 0.5))
        } else { components };
        self.decision_note = explain_selection(compared[best], compared[rival]);
        let (fine, coarse) = self.dpi_windows;
        self.sensor_short = self.stage == TrialStage::Replay;
        self.base_cm = self.confirm_cm[best];
        self.confirm_order = vec![best];
        self.confirm_slot = 0;
        self.live_note = Some(self.reliability.clone());
        self.session_stats = Some(winner);
        let coarse_motion = fine >= 30 && coarse as f32 >= fine as f32 * 0.5 && self.dpi <= 32000.0;
        if coarse_motion || self.request_dpi_test {
            self.sensor_text = if coarse_motion { format!("{:.0}", self.dpi * 2.0) } else { String::new() };
            self.stage = TrialStage::Sensor;
            self.screen = Screen::PhysicalDpi;
        } else {
            self.sensor_result = if fine < 30 { "DPI initial conservé : peu de corrections fines mesurées." }
                else { "DPI initial conservé : aucun essai matériel supplémentaire suggéré." }.to_owned();
            self.settle_sens(self.base_cm);
        }
    }

    fn record_sens(&mut self, cm: f32) {
        let entry = persist::SensEntry { time: miniquad::date::now(), cm };
        persist::append_sens(&entry);
        self.sens_history.push(entry);
    }

    fn settle_sens(&mut self, cm: f32) {
        self.base_cm = cm;
        if self.unknown_game() {
            self.game = 0;
            self.apply_game();
        }
        let sens = games::sens_for(GAMES[self.game].yaw, cm, self.dpi);
        self.sens_text = format!("{sens:.3}");
        self.save_profile();
        self.record_sens(cm);
        self.screen = Screen::Final;
    }

    fn copy_result(&mut self) {
        let cm = self.base_cm;
        let game = GAMES.get(self.game).unwrap_or(&GAMES[0]);
        let sens = games::sens_for(game.yaw, cm, self.dpi);
        let line = format!("{} · {:.0} DPI · {sens:.4}", game.name, self.dpi);
        self.notice = Some(if win::copy_text(&line) {
            format!("Copié : {line}")
        } else {
            "Impossible de copier dans le presse-papiers.".to_owned()
        });
    }

    fn save(&mut self) {
        let cm = self.base_cm;
        let mut out = format!(
            "Aim Calibration — résultat\n\nSensibilité recommandée : {cm:.2} cm/360° ({:.2} pouces/360°)\nDPI : {}\n\n",
            cm / 2.54,
            self.dpi
        );
        out += &format!("{}\n{}\n{}\n\n", self.reliability, self.decision_note, self.sensor_result);
        for game in GAMES {
            let sens = games::sens_for(game.yaw, cm, self.dpi);
            out += &format!("{:<30} {:.4}   (eDPI {:.0})\n", game.name, sens, sens * self.dpi);
        }
        self.notice = Some(match std::fs::write(RESULTS_FILE, out) {
            Ok(()) => format!("Résultat sauvegardé dans {RESULTS_FILE}"),
            Err(e) => format!("Échec de la sauvegarde : {e}"),
        });
    }

    /// Renvoie `true` pour quitter l'application.
    fn update(&mut self) -> bool {
        let mut chars = Vec::new();
        while let Some(c) = get_char_pressed() {
            chars.push(c.to_ascii_lowercase());
        }
        let clicked = is_mouse_button_pressed(MouseButton::Left);
        let escape = is_key_pressed(KeyCode::Escape);

        if self.screen != Screen::Setup || chars.iter().any(char::is_ascii_digit) || is_key_pressed(KeyCode::Backspace) {
            self.auto_dpi = false;
        }
        if let Some(rx) = &self.dpi_reply {
            match rx.try_recv() {
                Ok(scan) => {
                    self.dpi_readings = scan.readings;
                    self.dpi_unavailable = scan.unavailable;
                    self.dpi_reply = None;
                    if self.auto_dpi && self.dpi_readings.len() == 1 && self.mice.len() == 1 {
                        let found = &self.dpi_readings[0];
                        self.dpi_text = found.x.to_string();
                        self.dpi_source = format!("DPI horizontal lu sur {}", found.device);
                    }
                    self.auto_dpi = false;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.dpi_reply = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if chars.contains(&'l') && (matches!(self.screen, Screen::Setup | Screen::PhysicalDpi)
            || (self.screen == Screen::DpiMeasure && !self.measuring)) {
            self.dpi_return = self.screen;
            self.screen = Screen::HardwareDpi;
            self.scan_hardware();
            return false;
        }
        match self.screen {
            Screen::MainMenu => {
                if escape || (clicked && home_quit_rect().contains(mouse_position().into())) {
                    self.save_profile();
                    return true;
                }
                let (sel, go) = self.menu_action(MENU.len(), self.menu_sel, clicked);
                self.menu_sel = sel;
                if go {
                    self.calibrated_training_cm = None;
                    self.screen = match sel {
                        0 => Screen::CalibrationMenu,
                        1 => Screen::TrainMenu,
                        2 => Screen::History,
                        _ => Screen::SettingsMenu,
                    };
                    return false;
                }
                if is_key_pressed(KeyCode::F1) {
                    self.open_help();
                }
                if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
                    self.cycle_goal(-1);
                }
                if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
                    self.cycle_goal(1);
                }
            }
            Screen::CalibrationMenu => {
                let (sel, go) = self.menu_action(CALIBRATION_MENU.len(), self.calibration_sel, clicked);
                self.calibration_sel = sel;
                if escape || (go && sel == 2) {
                    self.screen = Screen::MainMenu;
                } else if go {
                    self.open_calibration(sel == 0);
                }
            }
            Screen::SettingsMenu => {
                let (sel, go) = self.menu_action(SETTINGS_MENU.len(), self.settings_sel, clicked);
                self.settings_sel = sel;
                if escape || (go && sel == 3) {
                    self.screen = Screen::MainMenu;
                } else if go {
                    match sel {
                        0 => self.screen = Screen::Crosshair,
                        1 => self.screen = Screen::Options,
                        _ => self.open_help(),
                    }
                }
            }
            Screen::TrainMenu => {
                if escape {
                    self.screen = Screen::MainMenu;
                } else {
                    let (sel, go) = self.menu_action(TRAIN_MENU.len(), self.train_sel, clicked);
                    self.train_sel = sel;
                    if go {
                        self.activate_train(sel);
                    }
                }
            }
            Screen::Crosshair => self.update_crosshair(escape),
            Screen::Options => self.update_options(escape),
            Screen::History => {
                if escape || clicked {
                    self.screen = Screen::MainMenu;
                } else if is_key_pressed(KeyCode::Left) {
                    self.history_mode = cycle(self.history_mode, 11, -1);
                } else if is_key_pressed(KeyCode::Right) {
                    self.history_mode = cycle(self.history_mode, 11, 1);
                }
            }
            Screen::RoutineRest => {
                if escape {
                    self.in_routine = false;
                    self.screen = Screen::MainMenu;
                } else if clicked || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || miniquad::date::now() >= self.rest_until {
                    self.screen = Screen::RoutineBrief;
                }
            }
            Screen::RoutineBrief => {
                if escape {
                    self.in_routine = false;
                    self.screen = Screen::MainMenu;
                } else if clicked || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.spawn_test(self.train_cm);
                    self.grab(true);
                    self.screen = Screen::Playing;
                }
            }
            Screen::RoutineSummary => {
                if escape || clicked || is_key_pressed(KeyCode::Enter) {
                    self.screen = Screen::MainMenu;
                }
            }
            Screen::Setup => {
                if escape {
                    self.save_profile();
                    self.in_routine = false;
                    self.in_daily = false;
                    self.screen = if self.mode == TestKind::Calibration { Screen::CalibrationMenu } else { Screen::TrainMenu };
                    return false;
                }
                if is_key_pressed(KeyCode::F1) || chars.contains(&'h') {
                    self.open_help();
                    return false;
                }
                if chars.contains(&'m') {
                    self.measure_error = None;
                    self.screen = Screen::DpiMeasure;
                    return false;
                }
                if self.from_zero {
                    self.field = 0;
                } else if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::Tab) {
                    self.field = (self.field + 1) % 6;
                }
                if !self.from_zero && is_key_pressed(KeyCode::Up) {
                    self.field = (self.field + 5) % 6;
                }
                if self.field == 1 {
                    let choices = GAMES.len() + 1;
                    if is_key_pressed(KeyCode::Left) {
                        self.remember_game();
                        self.game = (self.game + choices - 1) % choices;
                        self.apply_game();
                    }
                    if is_key_pressed(KeyCode::Right) {
                        self.remember_game();
                        self.game = (self.game + 1) % choices;
                        self.apply_game();
                    }
                }
                let field = self.field;
                if field == 0 && (chars.iter().any(char::is_ascii_digit) || is_key_pressed(KeyCode::Backspace)) {
                    self.dpi_source = "DPI saisi".to_owned();
                }
                let unknown = self.unknown_game();
                let text = match field {
                    0 => Some(&mut self.dpi_text),
                    2 if !unknown => Some(&mut self.sens_text),
                    3 => Some(&mut self.fov_text),
                    4 => Some(&mut self.v_sens_text),
                    5 => Some(&mut self.ads_text),
                    _ => None,
                };
                if let Some(text) = text {
                    for &c in &chars {
                        if text.len() >= 8 {
                            break;
                        }
                        if c.is_ascii_digit() {
                            text.push(c);
                        } else if (c == '.' || c == ',') && field != 0 && !text.contains('.') {
                            text.push('.');
                        }
                    }
                    if is_key_pressed(KeyCode::Backspace) {
                        text.pop();
                    }
                }
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.start(self.mode == TestKind::Calibration);
                } else if chars.contains(&'c') && self.mode == TestKind::Calibration && !self.from_zero {
                    self.start(false);
                }
            }
            Screen::TrainingIntro => {
                let rows = training_rows(self.mode);
                self.train_row = self.train_row.min(rows.len() - 1);
                if escape {
                    self.screen = Screen::Setup;
                } else if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::Tab) {
                    self.train_row = cycle(self.train_row, rows.len(), 1);
                } else if is_key_pressed(KeyCode::Up) {
                    self.train_row = cycle(self.train_row, rows.len(), -1);
                } else if is_key_pressed(KeyCode::Left) {
                    adjust_row(rows[self.train_row], &mut self.train, -1);
                } else if is_key_pressed(KeyCode::Right) {
                    adjust_row(rows[self.train_row], &mut self.train, 1);
                } else if clicked || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.spawn_test(self.train_cm);
                    self.grab(true);
                    self.screen = Screen::Playing;
                }
            }
            Screen::TrainingResult => {
                if escape {
                    self.in_daily = false;
                    self.screen = Screen::MainMenu;
                } else if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || chars.contains(&'r') {
                    if self.in_daily {
                        self.train = Settings::preset(NORMAL, DEFAULT_DURATION);
                        self.mode = TestKind::Flick;
                        self.spawn_test(self.train_cm);
                        self.grab(true);
                        self.screen = Screen::Playing;
                    } else {
                        self.screen = Screen::TrainingIntro;
                    }
                }
            }
            Screen::Playing => {
                if escape {
                    self.grab(false);
                    self.screen = Screen::Paused;
                    return false;
                }
                let counts = self.mouse_counts();
                let dt = get_frame_time().min(0.1);
                let Some(test) = self.test.as_mut() else {
                    return false;
                };
                test.update(counts, clicked, is_mouse_button_down(MouseButton::Right), dt);
                match test.feedback {
                    aim::Feedback::Hit => self.sfx.hit(),
                    aim::Feedback::Headshot => self.sfx.head(),
                    aim::Feedback::Miss => self.sfx.miss(),
                    aim::Feedback::None => {}
                }
                if self.mode == TestKind::Warmup && test.phase != Phase::Done {
                    let elapsed = test.elapsed();
                    let rate = if elapsed > 0.0 { test.stats.click_score() / elapsed } else { 0.0 };
                    let ready = if self.warmup_rate > 0.0 { elapsed >= 20.0 && rate >= self.warmup_rate } else { elapsed >= 45.0 };
                    if ready {
                        self.warmup_reached = self.warmup_rate > 0.0;
                        test.request_finish();
                    }
                }
                if test.phase == Phase::Done {
                    self.last_elapsed = test.elapsed();
                    self.sfx.done();
                    let stats = test.stats.clone();
                    let kind = test.kind;
                    let live = (test.live_mult, test.live_step, test.live_locked);
                    let path = test.live_path.clone();
                    self.worst_miss = test.worst.clone();
                    self.test = None;
                    self.grab(false);
                    if kind == TestKind::Live {
                        self.finish_live(stats, live.0, live.1, live.2, path);
                        return false;
                    }
                    if kind == TestKind::Confirm {
                        self.finish_trial(stats);
                    } else {
                        self.finish_training(stats);
                    }
                }
            }
            Screen::Paused => {
                if clicked {
                    if self.test.as_ref().is_some_and(|t| t.kind == TestKind::Confirm) {
                        self.launch_trial();
                    } else {
                        self.grab(true);
                        self.screen = Screen::Playing;
                    }
                } else if chars.contains(&'q') {
                    self.test = None;
                    self.in_routine = false;
                    if self.mode == TestKind::Calibration && self.stage == TrialStage::Sensor && self.dpi != self.original_dpi {
                        self.sensor_result = "Essai interrompu : DPI initial conservé.".to_owned();
                        self.screen = Screen::RestoreDpi;
                    } else { self.screen = Screen::MainMenu; }
                }
            }
            Screen::PhysicalDpi => {
                if escape {
                    self.sensor_result = "Essai matériel passé : DPI initial conservé.".to_owned();
                    self.settle_sens(self.base_cm);
                } else {
                    if is_key_pressed(KeyCode::Backspace) { self.sensor_text.pop(); }
                    for c in chars.iter().filter(|c| c.is_ascii_digit()) {
                        if self.sensor_text.len() < 5 { self.sensor_text.push(*c); }
                    }
                    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                        if let Some(dpi) = self.sensor_text.parse::<f32>().ok().filter(|d| (50.0..=64000.0).contains(d) && *d != self.original_dpi) {
                            self.dpi = dpi;
                            self.dpi_text = format!("{dpi:.0}");
                            self.dpi_source = "DPI confirmé pour l’essai matériel".to_owned();
                            self.error = None;
                            self.launch_trial();
                        } else { self.error = Some("Saisissez un autre DPI entre 50 et 64000.".to_owned()); }
                    }
                }
            }
            Screen::RestoreDpi => {
                if clicked || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.dpi = self.original_dpi;
                    self.dpi_text = format!("{:.0}", self.dpi);
                    self.dpi_source = "DPI initial rétabli".to_owned();
                    self.settle_sens(self.base_cm);
                }
            }
            Screen::ConfirmIntro => {
                if escape {
                    if self.stage == TrialStage::Sensor {
                        self.sensor_result = "Essai matériel incomplet : DPI initial conservé.".to_owned();
                        self.screen = Screen::RestoreDpi;
                    } else { self.screen = Screen::Setup; }
                } else if matches!(self.stage, TrialStage::Initial | TrialStage::Explore) && chars.contains(&'p') {
                    self.request_dpi_test = !self.request_dpi_test;
                } else if clicked || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.launch_trial();
                }
            }
            Screen::FollowAdvice => {
                if escape || clicked || chars.contains(&'d') || is_key_pressed(KeyCode::Enter) {
                    self.screen = Screen::Final;
                }
            }
            Screen::Final => {
                if chars.contains(&'d') {
                    self.screen = Screen::FollowAdvice;
                } else if chars.contains(&'e') {
                    self.calibrated_training_cm = Some(self.base_cm);
                    self.notice = None;
                    self.screen = Screen::TrainMenu;
                } else if chars.contains(&'s') {
                    self.save();
                } else if chars.contains(&'c') {
                    self.copy_result();
                } else if chars.contains(&'t') {
                    self.transfer_row = 0;
                    self.screen = Screen::Transfer;
                } else if chars.contains(&'r') {
                    self.notice = None;
                    self.from_zero = false;
                    self.screen = Screen::Setup;
                } else if escape {
                    self.notice = None;
                    self.screen = Screen::MainMenu;
                }
            }
            Screen::Transfer => self.update_transfer(&chars, escape),
            Screen::Help => {
                if escape || clicked || is_key_pressed(KeyCode::F1) || is_key_pressed(KeyCode::Enter) {
                    self.screen = self.help_return;
                }
            }
            Screen::HardwareDpi => {
                if escape { self.screen = self.dpi_return; }
                else if chars.contains(&'r') { self.scan_hardware(); }
                else if !self.dpi_readings.is_empty() {
                    let len = self.dpi_readings.len();
                    if is_key_pressed(KeyCode::Right) { self.dpi_index = cycle(self.dpi_index, len, 1); }
                    if is_key_pressed(KeyCode::Left) { self.dpi_index = cycle(self.dpi_index, len, -1); }
                    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                        let found = &self.dpi_readings[self.dpi_index];
                        if self.dpi_return == Screen::PhysicalDpi {
                            self.sensor_text = found.x.to_string();
                            self.screen = Screen::PhysicalDpi;
                        } else {
                            self.dpi_text = found.x.to_string();
                            self.dpi_source = format!("DPI lu sur {}", found.device);
                            self.screen = Screen::Setup;
                        }
                        self.error = None;
                    }
                }
            }
            Screen::DpiMeasure => self.update_dpi_measure(&chars, escape),
        }
        false
    }

    fn update_transfer(&mut self, chars: &[char], escape: bool) {
        if escape || is_key_pressed(KeyCode::Enter) && chars.is_empty() {
            self.save_profile();
            self.screen = Screen::Final;
            return;
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::Tab) {
            self.transfer_row = (self.transfer_row + 1) % TRANSFER_STEPS.len();
        }
        if is_key_pressed(KeyCode::Up) {
            self.transfer_row = (self.transfer_row + TRANSFER_STEPS.len() - 1) % TRANSFER_STEPS.len();
        }
        let digit = chars.iter().find_map(|c| c.to_digit(10)).map(|n| n as usize);
        let toggle = chars.contains(&' ') || is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::Left);
        if let Some(n) = digit.filter(|n| (1..=TRANSFER_STEPS.len()).contains(n)) {
            self.transfer ^= 1 << (n - 1);
            self.transfer_row = n - 1;
            self.save_profile();
        } else if toggle {
            self.transfer ^= 1 << self.transfer_row;
            self.save_profile();
        }
    }

    fn scan_hardware(&mut self) {
        if self.dpi_reply.is_some() { return; }
        self.dpi_readings.clear();
        self.dpi_unavailable.clear();
        self.dpi_index = 0;
        let (tx, rx) = std::sync::mpsc::channel();
        self.dpi_reply = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(dpi_hid::scan()); });
    }

    fn update_dpi_measure(&mut self, chars: &[char], escape: bool) {
        if self.measuring {
            let counts = self.mouse_counts();
            self.measure_counts += counts;
            if !is_mouse_button_down(MouseButton::Left) {
                self.measuring = false;
                self.grab(false);
                let counts = self.measure_counts.length();
                if counts < 50.0 {
                    self.measure_error = Some("Mouvement trop court : glissez sur toute la longueur.".to_owned());
                } else {
                    let cm = MEASURE_REFS[self.measure_ref].1;
                    self.measures.push(counts / (cm / 2.54));
                    if self.measures.len() > 3 {
                        self.measures.remove(0);
                    }
                    self.measure_error = None;
                }
            }
            return;
        }

        if escape {
            self.screen = Screen::Setup;
        } else if is_key_pressed(KeyCode::Left) {
            self.measure_ref = (self.measure_ref + MEASURE_REFS.len() - 1) % MEASURE_REFS.len();
        } else if is_key_pressed(KeyCode::Right) {
            self.measure_ref = (self.measure_ref + 1) % MEASURE_REFS.len();
        } else if chars.contains(&'r') {
            self.measures.clear();
        } else if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            if let Some(dpi) = self.measured_dpi() {
                self.dpi_text = format!("{:.0}", games::likely_dpi(dpi));
                self.dpi_source = "DPI mesuré sur le tapis (estimation)".to_owned();
                self.field = 1;
                self.screen = Screen::Setup;
            }
        } else if is_mouse_button_pressed(MouseButton::Left) {
            self.measuring = true;
            self.measure_counts = Vec2::ZERO;
            self.grab(true);
        }
    }

    fn draw(&self) {
        let fov = self.view_fov();
        match (&self.test, self.screen) {
            (Some(test), Screen::Playing | Screen::Paused) => {
                set_camera(&aim::camera(test.yaw, test.pitch, fov));
                aim::draw_world();
                aim::draw_target(test);
            }
            _ => {
                let yaw = (get_time() * 4.0 % 360.0) as f32;
                set_camera(&aim::camera(yaw, 4.0, self.fov.clamp(60.0, 130.0)));
                aim::draw_world();
            }
        }
        set_default_camera();

        match self.screen {
            Screen::Playing => self.draw_hud(),
            Screen::Paused => {
                dim(0.6);
                self.ui.center("PAUSE", 460.0, 80.0, WHITE_SOFT);
                let resume = if self.test.as_ref().is_some_and(|t| t.kind == TestKind::Confirm) {
                    "Clic : recommencer cette manche chronométrée   ·   Q : abandonner"
                } else { "Clic : reprendre   ·   Q : abandonner" };
                self.ui.center(resume, 540.0, 30.0, GREY);
            }
            Screen::MainMenu => {
                self.draw_menu("AIM CALIBRATION", "Sensibilité et entraînement pour vos jeux FPS", MENU, self.menu_sel);
                let rect = home_quit_rect();
                let color = if rect.contains(mouse_position().into()) { ACCENT } else { GREY };
                draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, Ui::scale(), color);
                self.ui.center_at("Quitter", rect.x + rect.w * 0.5, 720.0, 25.0, color);
                self.draw_week_bar();
            }
            Screen::CalibrationMenu => self.draw_menu("CALIBRAGE", "Quel est votre point de départ ?", CALIBRATION_MENU, self.calibration_sel),
            Screen::SettingsMenu => self.draw_menu("RÉGLAGES ET AIDE", "", SETTINGS_MENU, self.settings_sel),
            Screen::TrainMenu => {
                let subtitle = self.calibrated_training_cm.map_or_else(
                    || "Choisissez un exercice".to_owned(),
                    |cm| format!("Choisissez un exercice avec votre réglage de {cm:.1} cm/360°"),
                );
                self.draw_menu("ENTRAÎNEMENT", &subtitle, TRAIN_MENU, self.train_sel);
            }
            Screen::Setup => self.draw_setup(),
            Screen::Crosshair => self.draw_crosshair_screen(),
            Screen::Options => self.draw_options(),
            Screen::History => self.draw_history(),
            Screen::RoutineBrief => self.draw_routine_brief(),
            Screen::RoutineRest => self.draw_routine_rest(),
            Screen::RoutineSummary => self.draw_routine_summary(),
            Screen::TrainingIntro => self.draw_training_intro(),
            Screen::TrainingResult => self.draw_training_result(),
            Screen::ConfirmIntro => self.draw_confirm_intro(),
            Screen::PhysicalDpi | Screen::RestoreDpi => {
                dim(0.85);
                if self.screen == Screen::RestoreDpi {
                    self.ui.center(&self.sensor_result, 350.0, 38.0, GOLD);
                    self.ui.center(&format!("Remettez votre souris à {:.0} DPI puis validez avec Entrée.", self.original_dpi), 480.0, 36.0, WHITE_SOFT);
                } else {
                    self.ui.center("Vérification du DPI physique", 245.0, 56.0, ACCENT);
                    self.ui.center(&format!("DPI de référence : {:.0}. Utilisez un autre palier disponible sur votre souris.", self.original_dpi), 375.0, 32.0, WHITE_SOFT);
                    self.ui.center("Changez le DPI sur la souris. L pour le lire, ou saisissez la valeur activée.", 445.0, 30.0, GREY);
                    self.ui.center(&format!("DPI activé : {}_", self.sensor_text), 540.0, 42.0, ACCENT);
                    self.ui.center("Entrée pour rejouer le même parcours à distance de rotation identique.", 660.0, 28.0, WHITE_SOFT);
                    self.ui.center("Échap pour passer en gardant le DPI initial.", 730.0, 26.0, GREY);
                    if let Some(error) = &self.error { self.ui.center(error, 815.0, 26.0, GOLD); }
                }
            }
            Screen::Final => self.draw_final(),
            Screen::FollowAdvice => {
                dim(0.85);
                self.ui.center("Analyse du suivi", 260.0, 66.0, ACCENT);
                if let Some(stats) = &self.session_stats {
                    self.draw_follow_advice(stats, self.base_cm, true, 400.0);
                    let mean = |v: &[f32]| if v.is_empty() { "—".to_owned() } else { format!("{:.0} ms", v.iter().sum::<f32>() / v.len() as f32) };
                    self.ui.center(&format!("Réaction en suivi : {}   ·   Premier geste : {}   ·   Correction avant clic : {}",
                        mean(&stats.reaction_ms), mean(&stats.first_stroke_ms), mean(&stats.adjustment_ms)), 635.0, 27.0, WHITE_SOFT);
                    self.ui.center(&format!("Cibles touchées : réaction {}   ·   Du premier mouvement au clic réussi : {}",
                        mean(&stats.click_reaction_ms), mean(&stats.movement_to_hit_ms)), 685.0, 26.0, WHITE_SOFT);
                    self.ui.center(&self.reliability, 760.0, 26.0, GREY);
                    self.ui.center(&self.decision_note, 805.0, 26.0, GOLD);
                    if stats.pursuit_duration.iter().all(|&t| t > 0.0) {
                        let error = |i: usize| stats.pursuit_error_time[i] / stats.pursuit_duration[i];
                        self.ui.center(&format!("Écart moyen en suivi : latéral {:.1}° · avant/arrière {:.1}° · courbe {:.1}° · zigzag {:.1}°",
                            error(0), error(1), error(2), error(3)), 854.0, 24.0, GREY);
                    }
                    if stats.traces > 0 {
                        self.ui.center(&format!("Flicks : détours {:.0} % · retours en arrière {:.0} % de la distance à la cible",
                            100.0 * stats.path_excess / stats.traces as f32, 100.0 * stats.path_backwards / stats.traces as f32), 897.0, 24.0, GREY);
                    }
                }
                self.ui.center("Échap pour revenir au résultat", 970.0, 28.0, GREY);
            }
            Screen::Transfer => self.draw_transfer(),
            Screen::Help => self.draw_help(),
            Screen::DpiMeasure => self.draw_dpi_measure(),
            Screen::HardwareDpi => {
                dim(0.85);
                self.ui.center("Lire le DPI actif", 240.0, 60.0, ACCENT);
                if self.dpi_reply.is_some() {
                    self.ui.center("Interrogation des interfaces de souris…", 490.0, 34.0, WHITE_SOFT);
                    self.ui.center("ROCCAT Kone, Kova[+] ou Pyra : passez au palier DPI voulu dans les 8 secondes.", 550.0, 25.0, GREY);
                } else if let Some(r) = self.dpi_readings.get(self.dpi_index) {
                    self.ui.center(&format!("{}   ({}/{})", r.device, self.dpi_index + 1, self.dpi_readings.len()), 380.0, 30.0, GREY);
                    let axes = match r.y {
                        Some(y) if y != r.x => format!("X : {} DPI   ·   Y : {y} DPI", r.x),
                        _ => format!("{} DPI", r.x),
                    };
                    self.ui.center(&axes, 500.0, 54.0, ACCENT);
                    self.ui.center("← → : périphérique   ·   Entrée : utiliser le DPI horizontal", 650.0, 28.0, WHITE_SOFT);
                } else {
                    self.ui.center("Aucune lecture de DPI actif disponible.", 420.0, 36.0, WHITE_SOFT);
                    if let Some(reason) = self.dpi_unavailable.first() {
                        self.ui.center(reason, 490.0, 28.0, GOLD);
                    }
                    self.ui.center("Vérifiez le palier dans le logiciel de la souris ou mesurez-le avec M depuis le calibrage.", 550.0, 26.0, GREY);
                }
                self.ui.center("R pour relire après un changement de palier   ·   Échap pour revenir", 910.0, 28.0, GREY);
            }
        }
        if matches!(self.screen, Screen::Playing | Screen::Paused)
            && let Some(test) = &self.test
        {
            test.draw_miss_path(fov);
        }
    }

    fn draw_hud(&self) {
        aim::draw_crosshair(&self.crosshair);
        let Some(test) = &self.test else { return };
        let label = match test.kind {
            TestKind::Live => "Réglage en direct  ·  visez normalement, sans regarder les chiffres".to_owned(),
            TestKind::Confirm => self.trial_label(),
            kind => format!("{}  ·  {}", mode_name(kind), settings_summary(&self.train)),
        };
        self.ui.text(&label, 30.0, 50.0, 28.0, GREY);
        self.ui.center(&test.status(), 70.0, 34.0, WHITE_SOFT);
        let live = match test.kind {
            TestKind::Flick | TestKind::Micro | TestKind::Switching if test.stats.shots > 0 => {
                format!("Précision {:.0} %", test.stats.accuracy() * 100.0)
            }
            TestKind::Reflex if !test.stats.flick_ms.is_empty() => format!("Réaction {:.0} ms", test.stats.avg_flick_ms()),
            TestKind::Warmup => {
                let elapsed = test.elapsed().max(0.1);
                let rate = test.stats.click_score() / elapsed;
                if self.warmup_rate > 0.0 {
                    format!("Niveau {:.0} %", (rate / self.warmup_rate * 100.0).min(150.0))
                } else {
                    format!("Référence dans {:.0} s", (45.0 - elapsed).max(0.0))
                }
            }
            TestKind::Live if test.phase == Phase::Flick => {
                format!("Gestes mesurés  {}/{}", test.stats.calibration_flicks.min(aim::MIN_CALIBRATION_FLICKS), aim::MIN_CALIBRATION_FLICKS)
            }
            TestKind::Tracking if test.stats.track_total > 0.0 => {
                format!("Sur la cible {:.0} %", test.stats.tracking_pct())
            }
            _ => String::new(),
        };
        let x = screen_width() - self.ui.width(&live, 28.0) - 30.0;
        self.ui.text(&live, x, 50.0, 28.0, GREY);
        let zoom = if test.zoomed { "Visée  ·  " } else { "" };
        self.ui.text(&format!("{zoom}Clic droit : zoomer  ·  Échap : pause"), 30.0, 1050.0, 22.0, GREY);
    }

    fn draw_setup(&self) {
        dim(0.75);
        let ui = &self.ui;
        if self.from_zero {
            ui.center("Trouver ma sensibilité en partant de zéro", 210.0, 60.0, ACCENT);
            ui.center("Vérifiez le DPI indiqué sur votre souris ou dans son logiciel.", 350.0, 32.0, WHITE_SOFT);
            ui.center(&format!("DPI de la souris     {}_", self.dpi_text), 440.0, 46.0, ACCENT);
            ui.center("Retour arrière : effacer   ·   L : lire le DPI actif   ·   M : mesurer", 510.0, 28.0, GREY);
            ui.center(&self.dpi_source, 565.0, 24.0, GREY);
            ui.center("Essayez trois sensibilités très différentes sur le même parcours.", 640.0, 30.0, WHITE_SOFT);
            ui.center("Deux séries de trois manches affinent ensuite le meilleur score. Gardez le même DPI.", 695.0, 28.0, GREY);
            if let Some(error) = &self.error {
                ui.center(error, 780.0, 28.0, RED);
            }
            ui.center("Entrée pour commencer   ·   Échap pour revenir au choix du calibrage", 950.0, 30.0, WHITE_SOFT);
            return;
        }
        ui.center(mode_name(self.mode), 200.0, 80.0, ACCENT);
        let subtitle = if self.in_routine {
            "La routine de 10 minutes utilise la sensibilité indiquée ici"
        } else if self.mode == TestKind::Calibration {
            "Indiquez vos réglages actuels : le test partira de là"
        } else {
            "Avec quelle sensibilité voulez-vous vous entraîner ?"
        };
        ui.center(subtitle, 260.0, 32.0, GREY);

        let game = GAMES.get(self.game);
        let cursor = if (get_time() * 2.0) as i64 % 2 == 0 { "_" } else { " " };
        let fields = [
            ("DPI de la souris", self.dpi_text.clone()),
            (
                "Jeu de référence",
                format!("<  {}  >", game.map_or("Je ne sais pas", |g| g.name)),
            ),
            (
                "Sensibilité actuelle dans ce jeu",
                if game.is_some() { self.sens_text.clone() } else { "—".to_owned() },
            ),
            ("FOV horizontal (Valorant : 103)", self.fov_text.clone()),
            ("Sensibilité verticale (×)", self.v_sens_text.clone()),
            ("Sensibilité en visée (×)", self.ads_text.clone()),
        ];
        let left = screen_width() / 2.0 - 520.0 * Ui::scale();
        let right = screen_width() / 2.0 + 40.0 * Ui::scale();
        for (i, (label, value)) in fields.iter().enumerate() {
            let y = 340.0 + i as f32 * 58.0;
            let selected = i == self.field;
            let color = if selected { WHITE_SOFT } else { GREY };
            if selected {
                draw_rectangle(
                    left - 20.0 * Ui::scale(),
                    (y - 45.0) * Ui::scale(),
                    1080.0 * Ui::scale(),
                    62.0 * Ui::scale(),
                    Color::new(0.0, 1.0, 0.78, 0.08),
                );
            }
            ui.text(label, left, y, 32.0, color);
            let editable = i == 0 || i >= 3 || (i == 2 && game.is_some());
            let value = if selected && editable { format!("{value}{cursor}") } else { value.clone() };
            ui.text(&value, right, y, 32.0, if selected { ACCENT } else { color });
        }

        let hint = match (self.field, game) {
            (0, _) => "La précision de votre souris (souvent 400, 800 ou 1600). Vous ne la connaissez pas ? Appuyez sur M pour la détecter et la mesurer.".to_owned(),
            (1, _) => "Le jeu dont vous connaissez la sensibilité. Aucune idée ? Choisissez « Je ne sais pas » (← →).".to_owned(),
            (2, Some(g)) => format!("Dans {} : {}", g.name, g.settings),
            (2, None) => "Pas besoin : le test partira d'une valeur moyenne, puis s'adaptera à vous.".to_owned(),
            (3, _) => "L'angle de vue du jeu. Dans le doute, laissez 103 (valeur fixe de Valorant).".to_owned(),
            (4, _) => "Multiplicateur vertical, comme dans Valorant. 1 = même vitesse que l'horizontale.".to_owned(),
            _ => "Multiplicateur quand vous visez. En jeu, maintenez le clic droit : le zoom est de ×1,5.".to_owned(),
        };
        ui.center(&hint, 670.0, 26.0, WHITE_SOFT);

        let preview = match (self.dpi_text.parse::<f32>(), self.sens_text.parse::<f32>(), game) {
            (Ok(dpi), _, None) if dpi > 0.0 => format!(
                "Départ à {:.0} cm pour un tour complet (360°), une valeur moyenne chez les joueurs FPS",
                games::DEFAULT_CM_PER_360
            ),
            (Ok(dpi), Ok(sens), Some(g)) if dpi > 0.0 && sens > 0.0 => {
                let cm = games::cm_per_360(g.yaw, sens, dpi);
                format!("= {cm:.1} cm pour un tour complet (360°)  ·  eDPI {:.0}", dpi * sens)
            }
            _ => String::new(),
        };
        ui.center(&format!("{}   ·   L : lecture matérielle", self.dpi_source), 940.0, 24.0, GREY);
        ui.center(&preview, 720.0, 30.0, GOLD);
        if let Some(err) = &self.error {
            ui.center(err, 765.0, 28.0, RED);
        } else if self.pointer_accel {
            ui.center(
                "Accélération Windows activée : décochez « Améliorer la précision du pointeur », sinon le résultat sera faux.",
                765.0,
                24.0,
                RED,
            );
        }

        let help = match self.mode {
            TestKind::Calibration => [
                "Entrée : 40 s de flick puis 24 s de tracking. La sensibilité change toute seule selon vos dépassements et votre suivi.".to_owned(),
                "C : mesurer directement trois réglages autour de votre sensibilité actuelle.".to_owned(),
            ],
            _ => [
                "L'entraînement utilise exactement la sensibilité indiquée ci-dessus.".to_owned(),
                "Après un calibrage (« Trouver ma sensibilité »), votre sensibilité idéale est pré-remplie.".to_owned(),
            ],
        };
        ui.center(&help[0], 820.0, 26.0, GREY);
        ui.center(&help[1], 856.0, 26.0, GREY);
        let footer = if self.mode == TestKind::Calibration {
            "↑ ↓ : champ  ·  ← → : jeu  ·  Entrée : réglage en direct  ·  C : comparaison en manches  ·  H : aide  ·  M : DPI  ·  Échap : retour"
        } else {
            "↑ ↓ : champ  ·  ← → : jeu  ·  Entrée : continuer  ·  H / F1 : aide  ·  M : mesurer le DPI  ·  Échap : exercices"
        };
        ui.center(footer, 1020.0, 24.0, GREY);
    }

    fn trial_label(&self) -> String {
        let label = match self.stage {
            TrialStage::Explore => "Exploration (série 1/3)",
            TrialStage::Narrow => "Affinage (série 2/3)",
            TrialStage::Initial if self.from_zero => "Confirmation (série 3/3)",
            TrialStage::Initial => "Mesure",
            TrialStage::Replay => "Départage sur un second parcours",
            TrialStage::Sensor => "Vérification du DPI",
        };
        format!("{label}  {}/{}", self.confirm_slot + 1, self.confirm_order.len())
    }

    fn draw_confirm_intro(&self) {
        dim(0.7);
        let ui = &self.ui;
        ui.center("Mesure automatique", 310.0, 70.0, ACCENT);
        ui.center(&self.trial_label(), 420.0, 48.0, WHITE_SOFT);
        ui.center("Touchez les cibles puis accompagnez la boule jusqu’au bilan de la manche.", 515.0, 30.0, WHITE_SOFT);
        ui.center("Les manches s'enchaînent. Gardez le même DPI jusqu'au bilan.", 580.0, 28.0, GREY);
        if matches!(self.stage, TrialStage::Initial | TrialStage::Explore) {
            let toggle = if self.request_dpi_test { "P : essai matériel demandé, même sans signal de granularité" }
                else { "P : demander aussi un essai avec un autre DPI physique" };
            ui.center(toggle, 735.0, 24.0, GREY);
        }
        if let Some(error) = &self.error {
            ui.center(error, 660.0, 26.0, GOLD);
        }
        ui.center("Entrée ou clic pour commencer   ·   Échap pour revenir aux réglages", 810.0, 28.0, GREY);
    }

    fn draw_routine_rest(&self) {
        dim(0.72);
        let ui = &self.ui;
        let left = (self.rest_until - miniquad::date::now()).max(0.0).ceil();
        ui.center("Repos", 380.0, 80.0, ACCENT);
        ui.center(&format!("{left:.0} s"), 500.0, 100.0, WHITE_SOFT);
        ui.center("La suite arrive. La fatigue du dernier exercice ne doit pas fausser le suivant.", 640.0, 28.0, GREY);
        ui.center(mode_name(self.mode), 720.0, 36.0, GOLD);
        ui.center("Clic ou Entrée : passer  ·  Échap : abandonner la routine", 1020.0, 24.0, GREY);
    }

    fn draw_final(&self) {
        dim(0.8);
        let ui = &self.ui;
        let cm = self.base_cm;
        let dpi = self.dpi;
        let game = &GAMES[self.game];
        ui.center("Réglage recommandé", 150.0, 44.0, GREY);
        ui.center(&format!("{cm:.1} cm / 360°"), 250.0, 100.0, ACCENT);
        ui.center(
            &format!(
                "{}   ·   {dpi:.0} DPI   ·   sensibilité {:.4}",
                game.name, games::sens_for(game.yaw, cm, dpi)
            ),
            310.0,
            30.0,
            WHITE_SOFT,
        );
        if let Some(note) = &self.live_note {
            ui.center(note, 352.0, 24.0, GOLD);
        }
        self.draw_live_path();
        let mut games_top = 400.0;
        if self.sens_history.len() >= 2 {
            let prev = &self.sens_history[self.sens_history.len() - 2];
            ui.center(
                &format!("Précédente : {:.1} cm/360° · {}", prev.cm, ago(prev.time)),
                games_top,
                22.0,
                GREY,
            );
            games_top += 28.0;
        }
        if let Some(stats) = &self.session_stats {
            if let Some(line) = stats.direction_note() {
                ui.center(&line, games_top, 24.0, WHITE_SOFT);
                games_top += 30.0;
            }
            if let Some(line) = stats.distance_note() {
                ui.center(&line, games_top, 24.0, WHITE_SOFT);
                games_top += 30.0;
            }
            games_top += 16.0;
        }

        let left = screen_width() / 2.0 - 400.0 * Ui::scale();
        let right = screen_width() / 2.0 + 180.0 * Ui::scale();
        for (i, game) in GAMES.iter().enumerate() {
            let y = games_top + i as f32 * 46.0;
            let sens = games::sens_for(game.yaw, cm, dpi);
            let color = if i == self.game { GOLD } else { WHITE_SOFT };
            ui.text(game.name, left, y, 32.0, color);
            ui.text(&format!("{sens:.3}"), right, y, 32.0, color);
            ui.text(&format!("eDPI {:.0}", sens * dpi), right + 140.0 * Ui::scale(), y, 24.0, GREY);
        }

        ui.center(&self.sensor_result, 865.0, 26.0, GOLD);
        if let Some(notice) = &self.notice {
            ui.center(notice, 920.0, 26.0, ACCENT);
        }
        ui.center(
            "D pour analyser le suivi et les DPI   ·   E pour vous entraîner avec ce réglage.",
            970.0,
            24.0,
            GREY,
        );
        ui.center(
            "S : sauvegarder  ·  C : copier  ·  T : transfert dans le jeu  ·  R : affiner  ·  Échap : menu",
            1020.0,
            28.0,
            GOLD,
        );
    }
}

impl App {
    fn draw_menu(&self, title: &str, subtitle: &str, items: &[(&str, &str)], sel: usize) {
        dim(0.6);
        let ui = &self.ui;
        let s = Ui::scale();
        ui.center(title, 120.0, 84.0, ACCENT);
        ui.center(subtitle, 175.0, 28.0, GREY);

        for (i, (label, desc)) in items.iter().enumerate() {
            let rect = menu_rect(i, items.len());
            let selected = i == sel;
            let (fill, border) = if selected {
                (Color::new(0.0, 1.0, 0.78, 0.16), ACCENT)
            } else {
                (Color::new(0.08, 0.09, 0.13, 0.85), Color::new(1.0, 1.0, 1.0, 0.12))
            };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, border);
            let cx = rect.x + rect.w / 2.0;
            let top = rect.y / s;
            let title_size = if items.len() > 6 { 30.0 } else { 34.0 };
            ui.center_at(label, cx, top + rect.h / s * 0.42, title_size, if selected { WHITE_SOFT } else { GREY });
            ui.center_at(desc, cx, top + rect.h / s * 0.78, 20.0, GREY);
        }

        let footer = if self.screen == Screen::MainMenu {
            "↑ ↓ ou souris pour choisir   ·   Entrée ou clic pour ouvrir   ·   F1 pour l'aide   ·   Échap pour quitter"
        } else {
            "↑ ↓ ou souris pour choisir   ·   Entrée ou clic pour ouvrir   ·   Échap pour revenir"
        };
        ui.center(
            footer,
            1030.0,
            24.0,
            GREY,
        );
    }

    fn draw_week_bar(&self) {
        let scale = Ui::scale();
        let width = 460.0 * scale;
        let height = 14.0 * scale;
        let x = (screen_width() - width) / 2.0;
        let y = 972.0 * scale;
        let ratio = (self.week_done as f32 / self.week_goal.max(1) as f32).min(1.0);
        draw_rectangle(x, y, width, height, Color::new(1.0, 1.0, 1.0, 0.08));
        draw_rectangle(x, y, width * ratio, height, ACCENT);
        self.ui.center(
            &format!("Objectif de la semaine  {}/{}    ·    - / + pour le modifier", self.week_done, self.week_goal),
            960.0,
            22.0,
            GREY,
        );
    }

    fn draw_crosshair_screen(&self) {
        dim(0.72);
        let ui = &self.ui;
        ui.center("VISEUR", 110.0, 60.0, ACCENT);
        let preview_y = 250.0 * Ui::scale();
        aim::draw_crosshair_at(&self.crosshair, screen_width() / 2.0, preview_y);
        draw_circle_lines(screen_width() / 2.0, preview_y, 64.0 * Ui::scale(), 1.0, GREY);

        let rows = [
            ("Couleur", XHAIR_COLORS[self.crosshair.color].0),
            ("Écart", XHAIR_GAPS[self.crosshair.gap].0),
            ("Longueur", XHAIR_LENGTHS[self.crosshair.length].0),
            ("Épaisseur", XHAIR_THICK[self.crosshair.thick].0),
            ("Point central", if self.crosshair.dot { "Oui" } else { "Non" }),
        ];
        let left = screen_width() / 2.0 - 360.0 * Ui::scale();
        let right = screen_width() / 2.0 + 80.0 * Ui::scale();
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = 560.0 + i as f32 * 58.0;
            let selected = i == self.xhair_row;
            let color = if selected { WHITE_SOFT } else { GREY };
            ui.text(label, left, y, 30.0, color);
            ui.text(&format!("<  {value}  >"), right, y, 30.0, if selected { ACCENT } else { color });
        }
        ui.center("↑ ↓ : réglage  ·  ← → : modifier  ·  Entrée ou Échap : retour", 1020.0, 26.0, GOLD);
    }

    fn draw_live_path(&self) {
        let scale = Ui::scale();
        if self.live_path_cm.len() >= 2 {
            let left = 56.0 * scale;
            let base = 360.0 * scale;
            self.ui.text("Pendant le test", 56.0, 220.0, 22.0, GREY);
            draw_samples(&self.live_path_cm, left, base, 240.0 * scale, 90.0 * scale);
            let first = self.live_path_cm[0];
            let last = *self.live_path_cm.last().unwrap();
            self.ui.text(&format!("{first:.0} → {last:.0} cm"), 56.0, 390.0, 20.0, GREY);
        }
        if let Some(stats) = &self.session_stats {
            if stats.impacts.len() >= 3 {
                let cx = 170.0 * scale;
                let cy = 680.0 * scale;
                aim::AimTest::draw_cloud(&stats.impacts, cx, cy, 70.0 * scale);
                self.ui.center_at("Tirs", cx, 560.0, 22.0, GOLD);
            }
        }
    }

    fn draw_sens_history(&self) {
        let ui = &self.ui;
        let scale = Ui::scale();
        if self.sens_history.is_empty() {
            ui.center("Pas encore de calibrage enregistré.", 420.0, 32.0, WHITE_SOFT);
            return;
        }
        let shown: Vec<f32> = self.sens_history.iter().rev().take(16).map(|entry| entry.cm).collect::<Vec<_>>().into_iter().rev().collect();
        if shown.len() == 1 {
            ui.center(&format!("{:.1} cm / 360°", shown[0]), 460.0, 64.0, ACCENT);
        } else {
            let left = screen_width() * 0.18;
            let width = screen_width() * 0.64;
            let base = 620.0 * scale;
            draw_line(left, base, left + width, base, 1.0, GREY);
            draw_samples(&shown, left, base, width, 250.0 * scale);
            let min = shown.iter().copied().fold(f32::MAX, f32::min);
            let max = shown.iter().copied().fold(f32::MIN, f32::max);
            ui.center(&format!("De {min:.1} à {max:.1} cm/360°"), 680.0, 26.0, GREY);
        }
        for (i, entry) in self.sens_history.iter().rev().take(5).enumerate() {
            ui.center(
                &format!("{}   ·   {:.1} cm/360°", ago(entry.time), entry.cm),
                760.0 + i as f32 * 36.0,
                24.0,
                WHITE_SOFT,
            );
        }
    }

    fn draw_history(&self) {
        dim(0.82);
        let ui = &self.ui;
        let s = Ui::scale();
        let names = [
            "Flick",
            "Tracking",
            "Micro-ajustements",
            "Switching",
            "Réflexes",
            "Peeks",
            "Échauffement",
            "Flick en mouvement",
            "Contre-strafe",
            "Défi du jour",
            "Sensibilité",
        ];
        ui.center("HISTORIQUE", 120.0, 64.0, ACCENT);
        ui.center(&format!("<  {}  >", names[self.history_mode.min(names.len() - 1)]), 190.0, 36.0, GOLD);

        if self.history_mode == names.len() - 1 {
            self.draw_sens_history();
            ui.center("← → : exercice  ·  Échap ou clic : retour", 1020.0, 26.0, GOLD);
            return;
        }

        let scores: Vec<&Entry> = self.history.iter().filter(|entry| entry.mode == self.history_mode).collect();
        if scores.is_empty() {
            ui.center("Pas encore de session pour cet exercice.", 420.0, 32.0, WHITE_SOFT);
        } else {
            let shown: Vec<&Entry> = scores.iter().rev().take(16).copied().collect::<Vec<_>>().into_iter().rev().collect();
            let max = shown.iter().map(|entry| entry.score).fold(1.0f32, f32::max);
            let left = screen_width() * 0.18;
            let width = screen_width() * 0.64;
            let base = 620.0 * s;
            let height = 250.0 * s;
            draw_line(left, base, left + width, base, 1.0, GREY);
            if shown.len() == 1 {
                let y = base - (shown[0].score / max) * height;
                draw_circle(left + width / 2.0, y, 5.0, ACCENT);
            }
            for pair in shown.windows(2) {
                let x = |i: usize| left + width * i as f32 / (shown.len() - 1) as f32;
                let y = |entry: &Entry| base - (entry.score / max) * height;
                let i = shown.iter().position(|entry| std::ptr::eq(*entry, pair[0])).unwrap_or(0);
                draw_line(x(i), y(pair[0]), x(i + 1), y(pair[1]), 3.0, ACCENT);
                draw_circle(x(i), y(pair[0]), 4.0, WHITE_SOFT);
                draw_circle(x(i + 1), y(pair[1]), 4.0, WHITE_SOFT);
            }
            ui.center(&format!("Meilleur score affiché : {max:.0}"), 680.0, 26.0, GREY);
            for (i, entry) in scores.iter().rev().take(5).enumerate() {
                ui.center(
                    &format!("{}   ·   {:.0}   ·   {}", ago(entry.time), entry.score, entry.note),
                    760.0 + i as f32 * 36.0,
                    24.0,
                    WHITE_SOFT,
                );
            }
        }
        ui.center("← → : exercice  ·  Échap ou clic : retour", 1020.0, 26.0, GOLD);
    }

    fn draw_routine_brief(&self) {
        dim(0.7);
        let ui = &self.ui;
        ui.center(&format!("Routine  ·  étape {} / {}", self.routine_i + 1, self.routine_plan.len().max(1)), 340.0, 36.0, GREY);
        ui.center(mode_name(self.mode), 450.0, 80.0, ACCENT);
        ui.center("2 minutes  ·  difficulté Normale", 540.0, 32.0, WHITE_SOFT);
        if self.routine_focus.get(self.routine_i).copied().unwrap_or(false) {
            ui.center("Point faible : vous êtes loin de votre meilleur score sur cet exercice.", 590.0, 26.0, GOLD);
        }
        let desc = match self.mode {
            TestKind::Tracking => "Gardez le viseur sur la cible le plus longtemps possible.",
            TestKind::Micro => "De petites cibles apparaissent près du viseur.",
            TestKind::Switching => "Touchez la cible rouge, puis l'autre, et ainsi de suite.",
            TestKind::Reflex => "Attendez l'apparition, puis tirez le plus vite possible.",
            _ => "Éliminez un maximum de cibles, en visant la tête quand elle est visible.",
        };
        ui.center(desc, 620.0, 28.0, GREY);
        ui.center("Cliquez pour commencer", 740.0, 36.0, GOLD);
        ui.center("Échap : abandonner la routine", 1020.0, 24.0, GREY);
    }

    fn draw_routine_summary(&self) {
        dim(0.8);
        let ui = &self.ui;
        ui.center("Routine terminée", 180.0, 64.0, ACCENT);
        let mut total = 0.0;
        for (i, (kind, score)) in self.routine_scores.iter().enumerate() {
            total += score;
            ui.center(&format!("{}    {score:.0}", mode_name(*kind)), 340.0 + i as f32 * 64.0, 36.0, WHITE_SOFT);
        }
        let average = if self.routine_scores.is_empty() { 0.0 } else { total / self.routine_scores.len() as f32 };
        ui.center(&format!("Moyenne  {average:.0}"), 720.0, 48.0, GOLD);
        ui.center("Refaites-la demain : la régularité compte plus qu'une grosse session.", 820.0, 26.0, GREY);
        ui.center("Entrée, clic ou Échap : menu principal", 1020.0, 28.0, GOLD);
    }

    fn draw_training_intro(&self) {
        dim(0.7);
        let ui = &self.ui;
        let s = Ui::scale();
        ui.center(mode_name(self.mode), 150.0, 70.0, ACCENT);
        let desc = match self.mode {
            TestKind::Tracking => "Gardez le viseur sur la cible : elle devient verte quand vous êtes dessus.",
            TestKind::Micro => "Les cibles naissent près du viseur. Travaillez les petites corrections.",
            TestKind::Switching => "Seule la cible rouge vif compte : alternez entre les deux.",
            TestKind::Reflex => "Ne tirez pas trop tôt. La cible apparaît après un délai aléatoire.",
            TestKind::Peek => "La cible dépasse du mur quelques instants. Tirez pendant qu'elle est à découvert.",
            TestKind::Duel => "Le viseur dérive tout seul, puis une cible apparaît devant le mouvement.",
            TestKind::Counter => "Tirez seulement quand la cible devient verte : elle est alors immobile.",
            TestKind::Warmup => "L'exercice s'arrête dès que votre rythme retrouve vos dernières sessions de flick.",
            _ => "Éliminez un maximum de cibles rouges. Chaque tir manqué fait baisser la précision.",
        };
        ui.center(desc, 215.0, 28.0, WHITE_SOFT);

        let left = screen_width() / 2.0 - 440.0 * s;
        let right = screen_width() / 2.0 + 60.0 * s;
        for (i, row) in training_rows(self.mode).iter().enumerate() {
            let y = 280.0 + i as f32 * 52.0;
            let selected = i == self.train_row;
            if selected {
                draw_rectangle(left - 20.0 * s, (y - 42.0) * s, 880.0 * s, 58.0 * s, Color::new(0.0, 1.0, 0.78, 0.08));
            }
            let color = if selected { WHITE_SOFT } else { GREY };
            ui.text(row_label(*row), left, y, 30.0, color);
            let value = format!("<  {}  >", row_value(*row, &self.train));
            ui.text(&value, right, y, 30.0, if selected { ACCENT } else { color });
        }

        let record = match self.record(&self.train) {
            Some(r) if r > 0.0 => format!("Record ({}) : {r:.0}", settings_summary(&self.train)),
            Some(_) => "Pas encore de record pour cette difficulté et cette durée".to_owned(),
            None => "Mode personnalisé : les records ne comptent que pour les difficultés prédéfinies".to_owned(),
        };
        ui.center(&record, 720.0, 26.0, GOLD);
        ui.center(
            &format!("Sensibilité : {:.1} cm/360° à {:.0} DPI", self.train_cm, self.dpi),
            765.0,
            24.0,
            GREY,
        );
        ui.center("Cliquez ou appuyez sur Entrée pour commencer", 860.0, 36.0, GOLD);
        ui.center(
            "↑ ↓ : réglage  ·  ← → : modifier  ·  Échap : retour aux réglages de sensibilité",
            1020.0,
            24.0,
            GREY,
        );
    }

    fn draw_follow_advice(&self, stats: &Stats, cm: f32, calibrated: bool, top: f32) {
        let ui = &self.ui;
        ui.center(&format!("{} segments mesurés   ·   {} en retard   ·   {} en dépassement",
            stats.follow_samples, stats.slow_samples, stats.fast_samples), top, 26.0, WHITE_SOFT);
        let Some(factor) = stats.tracking_sensitivity_factor().or(calibrated.then_some(1.0)) else {
            ui.center("Suivez activement la boule sur au moins 8 segments pour obtenir un conseil.", top + 44.0, 26.0, GREY);
            return;
        };
        let suggested_cm = if calibrated { cm } else { cm / factor };
        let message = if calibrated {
            format!("Réglage issu du calibrage : {cm:.1} cm/360°.")
        } else if factor > 1.0 {
            format!("Retards répétés : essayez +5 % de sensibilité, soit {suggested_cm:.1} cm/360°.")
        } else if factor < 1.0 {
            format!("Dépassements répétés : essayez −5 % de sensibilité, soit {suggested_cm:.1} cm/360°.")
        } else {
            format!("Pas de biais dominant : conservez {cm:.1} cm/360°.")
        };
        ui.center(&message, top + 44.0, 28.0, GOLD);
        let finer = !calibrated && stats.try_finer_dpi() && self.dpi <= 32000.0;
        let dpi = if finer { self.dpi * 2.0 } else { self.dpi };
        let dpi_note = if calibrated { self.sensor_result.clone() } else if finer {
            format!("Petites corrections souvent limitées à un pas du capteur : essayez {dpi:.0} DPI.")
        } else if stats.fine_windows < 30 {
            format!("Peu de corrections fines observées : gardez {dpi:.0} DPI pour le prochain essai.")
        } else {
            format!("Les corrections observées ne justifient pas de changer vos {dpi:.0} DPI.")
        };
        ui.center(&dpi_note, top + 88.0, 26.0, WHITE_SOFT);
        let game = GAMES.get(self.game).unwrap_or(&GAMES[0]);
        let sens = games::sens_for(game.yaw, suggested_cm, dpi);
        ui.center(&format!("{}   ·   {dpi:.0} DPI   ·   sensibilité {sens:.4}   ·   {suggested_cm:.1} cm/360°", game.name),
            top + 132.0, 28.0, ACCENT);
    }

    fn draw_training_result(&self) {
        dim(0.8);
        let ui = &self.ui;
        let Some(stats) = &self.training_result else { return };
        ui.center(
            &format!("{}  ·  {}", mode_name(self.mode), settings_summary(&self.result_settings)),
            200.0,
            44.0,
            GREY,
        );
        ui.center(&format!("{:.0}", stats.training_score(self.mode)), 330.0, 120.0, ACCENT);
        let formula = match self.mode {
            TestKind::Tracking => "score = pourcentage du temps sur la cible × 100",
            TestKind::Reflex => "score = tirs réussis × (400 / temps de réaction) × précision × 100",
            _ => "score = tirs réussis × précision × 100, + 25 par headshot",
        };
        ui.center(formula, 375.0, 22.0, GREY);

        match (self.new_record, self.record(&self.result_settings)) {
            (true, _) => ui.center("Nouveau record !", 440.0, 40.0, GOLD),
            (false, Some(record)) => ui.center(&format!("Record : {record:.0}"), 440.0, 30.0, GREY),
            (false, None) => ui.center("Mode personnalisé : pas de record", 440.0, 26.0, GREY),
        }

        let (lines, tip) = match self.mode {
            TestKind::Tracking => (
                vec![format!("Temps sur la cible : {:.0} %", stats.tracking_pct())],
                if stats.tracking_pct() < 50.0 {
                    "Conseil : gardez un mouvement fluide et réagissez aux changements de direction sans sur-corriger."
                } else {
                    "Conseil : très bon suivi ! Passez à la difficulté supérieure pour progresser."
                },
            ),
            TestKind::Reflex => (
                vec![
                    format!("Cibles touchées : {}", stats.hits),
                    format!("Temps de réaction moyen : {:.0} ms", stats.avg_flick_ms()),
                    format!("Départs trop tôt : {}", stats.false_starts),
                    format!("Cibles manquées : {}", stats.expired),
                ],
                if stats.avg_flick_ms() > 350.0 {
                    "Conseil : restez détendu et commencez le mouvement dès que la cible apparaît, sans la vérifier."
                } else {
                    "Conseil : excellent temps de réaction. Réduisez la taille des cibles pour aller plus loin."
                },
            ),
            _ => (
                vec![
                    format!("Cibles touchées : {}", stats.hits),
                    format!("Dont headshots : {}", stats.headshots),
                    format!("Précision : {:.0} %", stats.accuracy() * 100.0),
                    format!("Temps moyen par cible : {:.0} ms", stats.avg_flick_ms()),
                    format!("Cibles disparues sans être touchées : {}", stats.expired),
                ],
                if stats.accuracy() < 0.8 {
                    "Conseil : visez la précision avant la vitesse, la rapidité viendra avec la régularité."
                } else {
                    "Conseil : bonne précision ! Essayez d'enchaîner plus vite, ou passez à la difficulté supérieure."
                },
            ),
        };
        let mut lines = lines;
        if let Some(spread) = stats.spread_ms() {
            let label = if spread < 80.0 {
                "très régulier"
            } else if spread < 180.0 {
                "correct"
            } else {
                "irrégulier"
            };
            lines.push(format!("Régularité : {label}  ·  {spread:.0} ms entre les flicks rapides et les lents"));
        }
        if stats.traces > 0 {
            let tremor = if stats.avg_tremor() < 0.15 {
                "faible"
            } else if stats.avg_tremor() < 0.45 {
                "présent"
            } else {
                "fort"
            };
            lines.push(format!("Dépassement de la cible : {:.1}°", stats.avg_overshoot()));
            lines.push(format!("Tremblement en fin de geste : {tremor}"));
            lines.push(format!("Temps d'ajustement avant le clic : {:.0} ms", stats.avg_correction()));
        }
        if let Some(line) = stats.direction_note() {
            lines.push(line);
        }
        if let Some(line) = stats.distance_note() {
            lines.push(line);
        }
        if self.mode == TestKind::Warmup {
            let message = if self.warmup_reached {
                "Niveau récent retrouvé : vous pouvez lancer une partie."
            } else if self.warmup_rate == 0.0 {
                "Pas encore de sessions de flick : celle-ci servira de référence."
            } else {
                "Temps maximum atteint, le niveau récent n'est pas encore là."
            };
            lines.push(message.to_owned());
        }
        if self.in_daily {
            let (yesterday, best) = self.daily_scores();
            lines.push(match yesterday {
                Some(score) => format!("Hier, sur les mêmes cibles : {score:.0}"),
                None => "Pas encore de défi hier sur ce scénario.".to_owned(),
            });
            if let Some(score) = best {
                lines.push(format!("Record du scénario : {score:.0}"));
            }
        }
        for (i, line) in lines.iter().enumerate() {
            ui.center(line, 500.0 + i as f32 * 32.0, 26.0, WHITE_SOFT);
        }
        if self.mode == TestKind::Tracking {
            self.draw_follow_advice(stats, self.train_cm, false, 590.0);
        } else {
            ui.center(tip, 860.0, 24.0, GREY);
        }
        ui.center("Entrée ou R : rejouer  ·  Échap : menu principal", 1020.0, 28.0, GOLD);
        if let Some(replay) = &self.worst_miss {
            let scale = Ui::scale();
            let cx = screen_width() - 150.0 * scale;
            let cy = 430.0 * scale;
            aim::AimTest::draw_replay(replay, cx, cy, 78.0 * scale);
            self.ui.center_at("Pire raté", cx, 430.0 - 115.0, 22.0, GOLD);
            self.ui.center_at(&format!("{:.1}° à côté", replay.error), cx, 430.0 + 115.0, 20.0, GREY);
        }
        if stats.impacts.len() >= 3 {
            let scale = Ui::scale();
            let cx = 150.0 * scale;
            let cy = 430.0 * scale;
            aim::AimTest::draw_cloud(&stats.impacts, cx, cy, 78.0 * scale);
            self.ui.center_at("Nuage des tirs", cx, 430.0 - 115.0, 22.0, GOLD);
        }
    }

    fn draw_options(&self) {
        dim(0.78);
        let ui = &self.ui;
        ui.center("OPTIONS", 220.0, 70.0, ACCENT);
        let volume = format!("{} %", self.volume);
        let rows = [("Axe vertical", if self.invert_y { "Inversé" } else { "Normal" }), ("Volume des sons", volume.as_str())];
        let left = screen_width() / 2.0 - 360.0 * Ui::scale();
        let right = screen_width() / 2.0 + 40.0 * Ui::scale();
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = 420.0 + i as f32 * 80.0;
            let selected = i == self.options_row;
            if selected {
                draw_rectangle(left - 24.0 * Ui::scale(), (y - 48.0) * Ui::scale(), 820.0 * Ui::scale(), 64.0 * Ui::scale(), Color::new(0.0, 1.0, 0.78, 0.08));
            }
            let color = if selected { WHITE_SOFT } else { GREY };
            ui.text(label, left, y, 32.0, color);
            ui.text(&format!("<  {value}  >"), right, y, 32.0, if selected { ACCENT } else { color });
        }
        ui.center(
            "Inversé : pousser la souris vers l'avant regarde vers le bas. Le volume se fait entendre tout de suite.",
            620.0,
            26.0,
            GREY,
        );
        ui.center("↑ ↓ : réglage  ·  ← → : modifier  ·  Entrée ou Échap : retour", 1020.0, 26.0, GOLD);
    }

    fn daily_scores(&self) -> (Option<f32>, Option<f32>) {
        let offset = win::local_offset_secs();
        let day = |time: f64| (time as i64 + offset).div_euclid(86400);
        let today = day(miniquad::date::now());
        let mut yesterday = None;
        let mut best = None;
        for entry in self.history.iter().filter(|entry| entry.mode == 9) {
            best = Some(best.map_or(entry.score, |score: f32| score.max(entry.score)));
            if day(entry.time) == today - 1 {
                yesterday = Some(yesterday.map_or(entry.score, |score: f32| score.max(entry.score)));
            }
        }
        (yesterday, best)
    }

    fn draw_transfer(&self) {
        dim(0.82);
        let ui = &self.ui;
        ui.center("TRANSFERT DANS LE JEU", 140.0, 56.0, ACCENT);
        ui.center(
            &format!("Vitesse du pointeur Windows : {}/20", self.pointer_speed),
            210.0,
            28.0,
            if (9..=11).contains(&self.pointer_speed) { ACCENT } else { GOLD },
        );
        let accel = if self.pointer_accel {
            "Accélération Windows encore activée : décochez « Améliorer la précision du pointeur »."
        } else {
            "Accélération Windows désactivée."
        };
        ui.center(accel, 250.0, 24.0, if self.pointer_accel { RED } else { GREY });

        let left = screen_width() / 2.0 - 520.0 * Ui::scale();
        for (i, step) in TRANSFER_STEPS.iter().enumerate() {
            let y = 360.0 + i as f32 * 80.0;
            let on = (self.transfer & (1 << i)) != 0;
            let selected = i == self.transfer_row;
            if selected {
                draw_rectangle(left - 24.0 * Ui::scale(), (y - 48.0) * Ui::scale(), 1080.0 * Ui::scale(), 64.0 * Ui::scale(), Color::new(0.0, 1.0, 0.78, 0.08));
            }
            let mark = if on { "[x]" } else { "[ ]" };
            let color = if on { ACCENT } else if selected { WHITE_SOFT } else { GREY };
            ui.text(&format!("{}  {}", i + 1, mark), left, y, 32.0, color);
            ui.text(step, left + 140.0 * Ui::scale(), y, 30.0, color);
        }
        ui.center("1 à 4, ou espace : cocher  ·  ↑ ↓ : choisir  ·  Entrée : retour au résultat", 980.0, 26.0, GOLD);
    }

    fn draw_help(&self) {
        dim(0.88);
        let ui = &self.ui;
        ui.center("Aide — les bases", 120.0, 60.0, ACCENT);

        let sections: &[(&str, &[&str])] = &[
            (
                "La sensibilité en cm/360°",
                &[
                    "C'est la distance que parcourt votre souris sur le tapis pour faire un tour complet dans le jeu.",
                    "Elle se transpose d'un jeu à l'autre : seul le chiffre affiché dans les options change.",
                    "Repères : 25 à 35 cm pour Apex ou Overwatch, 40 à 55 cm pour Valorant ou CS2.",
                ],
            ),
            (
                "Le DPI",
                &[
                    "La précision de la souris : le nombre de points détectés par pouce (2,54 cm) de déplacement.",
                    "Il se règle dans le logiciel de la souris (Logitech G HUB, Razer Synapse, SteelSeries GG…)",
                    "ou avec un bouton sous la souris. Inconnu ? Mesurez-le dans le menu avec la touche M.",
                ],
            ),
            (
                "La sensibilité en jeu et l'eDPI",
                &[
                    "La sensibilité est le réglage dans les options du jeu. L'eDPI = DPI × sensibilité :",
                    "deux joueurs à 400 DPI / 0,8 et 800 DPI / 0,4 ont exactement la même vitesse.",
                ],
            ),
            (
                "Avant de commencer",
                &[
                    "Windows : Paramètres > Bluetooth et appareils > Souris > Paramètres de souris supplémentaires",
                    "> Options du pointeur : décochez « Améliorer la précision du pointeur » (c'est une accélération).",
                    "Jouez comme en vrai : même posture, même tapis. Refaites le test un autre jour pour confirmer.",
                ],
            ),
        ];

        let left = screen_width() / 2.0 - 680.0 * Ui::scale();
        let mut y = 220.0;
        for (title, lines) in sections {
            ui.text(title, left, y, 34.0, GOLD);
            y += 44.0;
            for line in *lines {
                ui.text(line, left + 20.0 * Ui::scale(), y, 26.0, WHITE_SOFT);
                y += 36.0;
            }
            y += 26.0;
        }
        ui.center("Échap, Entrée ou clic : retour", 1030.0, 26.0, GREY);
    }

    fn draw_dpi_measure(&self) {
        dim(0.88);
        let ui = &self.ui;
        let (ref_name, _) = MEASURE_REFS[self.measure_ref];
        ui.center("Mesurer le DPI de votre souris", 140.0, 60.0, ACCENT);
        ui.center("L : tenter une lecture directe du DPI actif", 190.0, 26.0, GREY);

        let left = screen_width() / 2.0 - 640.0 * Ui::scale();
        ui.text("1.  Objet de longueur connue :", left, 250.0, 30.0, WHITE_SOFT);
        ui.text(&format!("<  {ref_name}  >   (← → pour changer)"), left + 470.0 * Ui::scale(), 250.0, 30.0, GOLD);
        let steps = [
            "2.  Posez-le à plat sur le tapis, et alignez le bord gauche de la souris avec l'extrémité gauche de l'objet.",
            "3.  Maintenez le clic gauche, glissez la souris en ligne droite jusqu'à ce que son bord gauche",
            "      atteigne l'autre extrémité de l'objet, puis relâchez.",
            "4.  Recommencez 2 ou 3 fois : la moyenne est plus fiable.",
        ];
        for (i, step) in steps.iter().enumerate() {
            ui.text(step, left, 310.0 + i as f32 * 50.0, 28.0, WHITE_SOFT);
        }

        if self.measuring {
            ui.center(&format!("Mesure en cours…  {:.0} points", self.measure_counts.length()), 620.0, 44.0, ACCENT);
        } else {
            ui.center("Maintenez le clic gauche pour mesurer", 620.0, 36.0, GOLD);
        }
        if let Some(err) = &self.measure_error {
            ui.center(err, 670.0, 28.0, RED);
        }

        if let Some(avg) = self.measured_dpi() {
            let list: Vec<String> = self.measures.iter().map(|m| format!("{m:.0}")).collect();
            ui.center(&format!("Mesures : {}", list.join("  ·  ")), 740.0, 28.0, GREY);
            ui.center(
                &format!("Moyenne {avg:.0} DPI  →  votre souris est très probablement à {:.0} DPI", games::likely_dpi(avg)),
                800.0,
                34.0,
                WHITE_SOFT,
            );
        }

        let main_mouse = self.mice.iter().find(|m| m.brand.is_some()).or(self.mice.first());
        match main_mouse {
            Some(mouse) => {
                let others = match self.mice.len() - 1 {
                    0 => String::new(),
                    n => format!("   (+{n} autre{} détectée{})", if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }),
                };
                ui.center(&format!("Souris détectée : {}{others}", mouse.name), 880.0, 30.0, ACCENT);
                let advice = mouse.brand.map_or(
                    "Marque sans logiciel connu : le DPI change souvent avec un bouton près de la molette. Fiez-vous à la mesure.",
                    |b| b.advice,
                );
                ui.center(advice, 925.0, 26.0, WHITE_SOFT);
            }
            None => ui.center(
                "Le DPI est aussi indiqué dans le logiciel de la souris ou sur sa fiche produit.",
                920.0,
                24.0,
                GREY,
            ),
        }
        ui.center("Entrée : utiliser cette valeur  ·  R : effacer les mesures  ·  Échap : retour", 1020.0, 28.0, GOLD);
    }
}

fn draw_samples(samples: &[f32], left: f32, base: f32, width: f32, height: f32) {
    if samples.len() < 2 {
        return;
    }
    let min = samples.iter().copied().fold(f32::MAX, f32::min);
    let max = samples.iter().copied().fold(f32::MIN, f32::max);
    let span = (max - min).max(0.5);
    let x = |i: usize| left + width * i as f32 / (samples.len() - 1) as f32;
    let y = |value: f32| base - ((value - min) / span) * height;
    for i in 0..samples.len() - 1 {
        draw_line(x(i), y(samples[i]), x(i + 1), y(samples[i + 1]), 3.0, ACCENT);
        draw_circle(x(i), y(samples[i]), 4.0, WHITE_SOFT);
    }
    let last = samples.len() - 1;
    draw_circle(x(last), y(samples[last]), 4.0, WHITE_SOFT);
}

fn home_quit_rect() -> Rect {
    let scale = Ui::scale();
    Rect::new(screen_width() * 0.5 - 90.0 * scale, 681.0 * scale, 180.0 * scale, 58.0 * scale)
}

fn menu_rect(item: usize, count: usize) -> Rect {
    let s = Ui::scale();
    let h = if count > 9 { 58.0 } else if count > 6 { 72.0 } else { 92.0 };
    let step = h + if count > 9 { 6.0 } else { 10.0 };
    let start = if count > 9 { 188.0 } else { 230.0 };
    let w = 820.0 * s;
    Rect::new((screen_width() - w) / 2.0, (start + item as f32 * step) * s, w, h * s)
}

fn ago(time: f64) -> String {
    let secs = (miniquad::date::now() - time).max(0.0);
    if secs < 90.0 {
        "à l'instant".to_owned()
    } else if secs < 3600.0 {
        format!("il y a {:.0} min", secs / 60.0)
    } else if secs < 86400.0 {
        format!("il y a {:.0} h", secs / 3600.0)
    } else {
        format!("il y a {:.0} j", secs / 86400.0)
    }
}

fn explain_selection(chosen: [f32; 6], rival: [f32; 6]) -> String {
    let labels = ["précision des clics", "suivi actif", "vitesse du geste", "contrôle du geste", "placement des clics", "régularité"];
    let score: f32 = chosen.iter().sum();
    let other: f32 = rival.iter().sum();
    let comparison = format!("Sensibilité retenue {score:.1}/100 · concurrente {other:.1}/100");
    if (score - other).abs() <= 3.0 {
        return format!("{comparison} · écart trop faible pour conclure à un avantage net.");
    }
    let i = (0..labels.len()).max_by(|&a, &b| (chosen[a] - rival[a]).total_cmp(&(chosen[b] - rival[b]))).unwrap();
    format!("{comparison} · principal avantage : {} (+{:.1} pts).", labels[i], chosen[i] - rival[i])
}

fn replay_winner(pair: [usize; 2], initial: [f32; 3], replay: [f32; 3]) -> (usize, bool, f32) {
    let [a, b] = pair;
    let first = initial[a] - initial[b];
    let second = replay[a] - replay[b];
    let delta = (first + second) * 0.5;
    let best = if delta.abs() <= 3.0 && pair.contains(&0) { 0 } else if delta >= 0.0 { a } else { b };
    (best, delta.abs() > 3.0 && first * second > 0.0, delta.abs())
}

fn trial_settings(found: f32, starting_cm: Option<f32>) -> [f32; 3] {
    let center = found.clamp(5.0, 200.0);
    let faster = (center / 1.12).max(5.0);
    let slower = (center * 1.12).min(200.0);
    if let Some(start) = starting_cm {
        // Index zero is the reference kept when scores are close.
        if (start - center).abs() > 0.001 {
            let other = if start < center && slower > center || faster == center { slower } else { faster };
            return [start, center, other];
        }
    }
    if center == faster {
        [center, slower, slower * 1.12]
    } else if center == slower {
        [center, faster, faster / 1.12]
    } else {
        [center, faster, slower]
    }
}

fn winning_trial(scores: [f32; 3]) -> usize {
    let best_variant = if scores[1] >= scores[2] { 1 } else { 2 };
    if scores[best_variant] > scores[0] + 3.0 { best_variant } else { 0 }
}

#[cfg(test)]
mod trial_tests {
    use super::*;

    #[test]
    fn discovery_finalists_are_distinct_even_at_the_limits() {
        for center in [5.0, 8.0, 24.0, 72.0, 200.0] {
            let [a, b, c] = trial_settings(center, None);
            assert!(a != b && b != c && a != c);
            assert!([a, b, c].iter().all(|v| (5.0..=200.0).contains(v)));
        }
    }

    #[test]
    fn valorant_at_4000_dpi_keeps_entered_sensitivity_in_the_comparison() {
        let yaw = GAMES[0].yaw;
        let start = games::cm_per_360(yaw, 0.48, 4000.0);
        assert!((start - 6.804).abs() < 0.001);
        assert!((games::sens_for(yaw, games::DEFAULT_CM_PER_360, 4000.0) - 0.0933).abs() < 0.0001);
        let settings = trial_settings(start * 1.3, Some(start));
        assert_eq!(settings[0], start);
        assert_eq!(settings[1], start * 1.3);
        assert!(settings[2] > settings[1]);
        assert_eq!(winning_trial([80.0, 81.0, 82.0]), 0);
    }

    #[test]
    fn small_differences_keep_the_adaptive_setting() {
        assert_eq!(winning_trial([70.0, 73.0, 68.0]), 0);
        assert_eq!(winning_trial([70.0, 75.0, 80.0]), 2);
    }

    #[test]
    fn ranking_rewards_more_precise_clicks_and_better_tracking() {
        let mut stats = Stats {
            hits: 8, shots: 8, traces: 8, follow_samples: 10,
            flick_ms: vec![550.0; 8], movement_to_hit_ms: vec![300.0; 8], track_total: 8.0, track_on: 6.0,
            impacts: vec![(0.2, 0.1); 8], ..Stats::default()
        };
        let precise = stats.trial_score().unwrap();
        stats.flick_ms = vec![900.0; 8];
        stats.click_reaction_ms = vec![600.0; 8];
        assert_eq!(stats.trial_score().unwrap(), precise);
        stats.shots = 15;
        stats.track_on = 3.0;
        stats.impacts.push((8.0, -6.0));
        assert!(stats.trial_score().unwrap() < precise);
    }

    #[test]
    fn replay_excludes_the_eliminated_candidate_and_marks_disagreement() {
        let (best, stable, _) = replay_winner([1, 2], [60.0, 77.0, 76.0], [99.0, 72.0, 79.0]);
        assert_eq!(best, 2);
        assert!(!stable);
        assert_eq!(replay_winner([0, 2], [77.0, 55.0, 79.0], [76.0, 55.0, 78.0]).0, 0);
        assert!(replay_winner([1, 2], [60.0, 77.0, 75.0], [60.0, 82.0, 76.0]).1);
    }

    #[test]
    fn changing_physical_dpi_preserves_rotation_for_equal_hand_travel() {
        let cm = 35.0;
        let turn = |dpi| games::deg_per_count(cm, dpi) * (10.0 * dpi / 2.54);
        assert!((turn(800.0) - turn(1600.0)).abs() < 0.001);
    }

    #[test]
    fn report_identifies_the_actual_score_advantage() {
        let baseline = [25.0, 20.0, 8.0, 7.0, 3.0, 3.0];
        let mut winner = baseline;
        winner[1] += 5.0;
        assert!(explain_selection(winner, baseline).contains("suivi actif (+5.0 pts)"));
        assert!(explain_selection(baseline, baseline).contains("écart trop faible"));
    }

    #[test]
    fn inactive_trials_cannot_win() {
        assert!(Stats::default().trial_score().is_none());
    }
}

fn dim(alpha: f32) {
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.03, 0.04, 0.06, alpha));
}

#[macroquad::main(window_conf)]
async fn main() {
    srand((miniquad::date::now() * 1000.0) as u64);
    let mut app = App::new(Sfx::load().await);
    app.sfx.set_volume(app.volume);
    let mut fullscreen = true;
    loop {
        if is_key_pressed(KeyCode::F11) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        if app.update() {
            break;
        }
        app.draw();
        next_frame().await;
    }
}
