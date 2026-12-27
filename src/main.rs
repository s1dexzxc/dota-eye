#![windows_subsystem = "windows"]

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use device_query::{DeviceQuery, DeviceState, Keycode};
use macroquad::prelude::*;
use serde_json::Value;
use std::{
    collections::VecDeque,
    fs,
    io::{Read, Write},
    mem::zeroed,
    net::TcpListener,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use winapi::shared::windef::RECT;
use winapi::um::winuser::{
    GetForegroundWindow, GetMonitorInfoW, GetWindowLongW, GetWindowRect, MonitorFromWindow,
    SetWindowLongW, SetWindowPos, GWL_STYLE, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    SWP_FRAMECHANGED, SWP_NOZORDER, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

const CHARS: &[u8] = b" .'`^\",:;Il!i><~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$";

const QUOTES: &[&str] = &[
    "TARGET TERMINATED.",
    "ANOTHER SOUL FOR THE VOID.",
    "YOUR FATE WAS SEALED.",
    "PATHETIC.",
    "WITNESS OBLIVION.",
    "TOO EASY.",
    "ONE STEP CLOSER TO VICTORY.",
];

const GSI_CFG: &str = r#""Dota Eye"
{
    "uri"           "http://127.0.0.1:3005"
    "timeout"       "5.0"
    "buffer"        "0.0"
    "throttle"      "0.0"
    "heartbeat"     "1.0"
    "data"
    {
        "map"       "1"
        "player"    "1"
        "hero"      "1"
    }
}
"#;

const THEMES: &[(&str, f32, u8, u8, u8, u8, u8, u8)] = &[
    ("VOID", 56.0, 155, 55, 245, 205, 110, 255),
    ("CRIMSON", 74.0, 235, 35, 65, 255, 95, 115),
    ("MATRIX", 68.0, 35, 220, 95, 110, 255, 150),
    ("CYAN", 56.0, 35, 195, 245, 115, 235, 255),
    ("GOLD", 56.0, 235, 180, 30, 255, 225, 95),
    ("AMBER", 64.0, 245, 115, 25, 255, 165, 70),
    ("ROSE", 56.0, 240, 50, 165, 255, 125, 205),
];

struct State {
    bass: f32,
    peak: f32,
    in_match: bool,
    last_pkt: Instant,
    hero: String,
    hp: f32,
    alive: bool,
    kills: i64,
    lh: i64,
    dn: i64,
    clock: i64,
    k_flash: f32,
    k_rage: f32,
    d_flash: f32,
    quote: String,
    q_ttl: f32,
    streak: i32,
    last_kill: Instant,
}

impl Default for State {
    fn default() -> Self {
        let past = Instant::now() - Duration::from_secs(60);
        Self {
            bass: 0.0,
            peak: 0.0,
            in_match: false,
            last_pkt: past,
            hero: String::new(),
            hp: 1.0,
            alive: true,
            kills: 0,
            lh: 0,
            dn: 0,
            clock: 0,
            k_flash: 0.0,
            k_rage: 0.0,
            d_flash: 0.0,
            quote: String::new(),
            q_ttl: 0.0,
            streak: 0,
            last_kill: past,
        }
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Dota Eye".to_owned(),
        window_width: 1280,
        window_height: 720,
        window_resizable: true,
        ..Default::default()
    }
}

fn setup_gsi() -> bool {
    let subdirs = [
        "Program Files (x86)\\Steam",
        "Program Files\\Steam",
        "Steam",
        "SteamLibrary",
        "Games\\Steam",
    ];
    let mut roots: Vec<PathBuf> = ['C', 'D', 'E', 'F', 'G']
        .iter()
        .flat_map(|d| {
            subdirs
                .iter()
                .map(move |s| PathBuf::from(format!("{}:\\{}\\steamapps\\common\\dota 2 beta", d, s)))
        })
        .collect();

    if let Ok(out) = Command::new("reg")
        .args(["query", "HKCU\\Software\\Valve\\Steam", "/v", "SteamPath"])
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(val) = line.split("REG_SZ").nth(1) {
                let dir = PathBuf::from(val.trim().replace('/', "\\"));
                roots.push(dir.join("steamapps\\common\\dota 2 beta"));
                if let Ok(vdf) = fs::read_to_string(dir.join("steamapps\\libraryfolders.vdf")) {
                    for l in vdf.lines().filter(|l| l.contains("\"path\"")) {
                        let p: Vec<&str> = l.split('"').collect();
                        if p.len() >= 4 {
                            roots.push(PathBuf::from(p[3].replace("\\\\", "\\")).join("steamapps\\common\\dota 2 beta"));
                        }
                    }
                }
            }
        }
    }

    for root in roots {
        let cfg = root.join("game\\dota\\cfg");
        if cfg.exists() {
            let gsi = cfg.join("gamestate_integration");
            if fs::create_dir_all(&gsi).is_ok() && fs::write(gsi.join("gamestate_integration_eye.cfg"), GSI_CFG).is_ok() {
                return true;
            }
        }
    }
    let _ = fs::write(Path::new("gamestate_integration_eye.cfg"), GSI_CFG);
    false
}

fn toggle_fs(fs: &mut bool, saved: &mut RECT) {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return;
        }
        if !*fs {
            GetWindowRect(hwnd, saved);
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                let st = GetWindowLongW(hwnd, GWL_STYLE);
                SetWindowLongW(hwnd, GWL_STYLE, (st & !(WS_OVERLAPPEDWINDOW as i32)) | (WS_POPUP | WS_VISIBLE) as i32);
                let r = mi.rcMonitor;
                SetWindowPos(hwnd, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_FRAMECHANGED);
                *fs = true;
            }
        } else {
            let st = GetWindowLongW(hwnd, GWL_STYLE);
            SetWindowLongW(hwnd, GWL_STYLE, (st & !(WS_POPUP as i32)) | (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as i32);
            SetWindowPos(hwnd, std::ptr::null_mut(), saved.left, saved.top, saved.right - saved.left, saved.bottom - saved.top, SWP_NOZORDER | SWP_FRAMECHANGED);
            *fs = false;
        }
    }
}

fn hit(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[macroquad::main(window_conf)]
async fn main() {
    let cfg_ok = setup_gsi();    unsafe {
        use winapi::um::processthreadsapi::{GetCurrentProcess, SetPriorityClass};
        use winapi::um::winbase::ABOVE_NORMAL_PRIORITY_CLASS;
        SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
    }

    let state = Arc::new(Mutex::new(State::default()));
    spawn_audio(Arc::clone(&state));
    spawn_gsi(Arc::clone(&state));

    let dev = DeviceState::new();
    let mut prev_keys = Vec::new();
    let mut was_down = false;
    let mut fs = false;
    let mut saved: RECT = unsafe { zeroed() };
    let mut last_click = -10.0_f64;

    let mut theme_idx = 0_usize;
    let mut panels = [true; 4];
    let mut demo_ttl = 0.0_f32;
    let mut demo_step = 0_u8;
    let mut lid_pos = 0.0_f32;

    let mut actions = VecDeque::new();
    let mut apm_hist = VecDeque::from(vec![0.0; 28]);
    let mut last_sample = Instant::now();
    let mut key_glow = [0.0_f32; 6];
    let (mut max_x, mut max_y) = (1920.0_f32, 1080.0_f32);

    let (cw, ch, fsize) = (10.0_f32, 16.0_f32, 16.0_f32);
    let glyphs: Vec<String> = CHARS.iter().map(|&b| (b as char).to_string()).collect();
    let mut last_frame = Instant::now();

    loop {
        let (sw, sh) = (screen_width(), screen_height());

        if is_key_pressed(KeyCode::F11) {
            toggle_fs(&mut fs, &mut saved);
        }
        if is_key_pressed(KeyCode::T) && demo_ttl <= 0.0 {
            demo_ttl = 11.5;
            demo_step = 0;
        }

        if is_mouse_button_pressed(MouseButton::Left) {
            let (mx, my) = mouse_position();
            let mut handled = false;
            let in_h = if panels[0] { 165.0 } else { 36.0 };

            if hit(mx, my, 362.0, 22.0, 26.0, 24.0) {
                panels[0] = !panels[0];
                handled = true;
            }
            if hit(mx, my, 362.0, 34.0 + in_h, 26.0, 24.0) {
                panels[1] = !panels[1];
                handled = true;
            }
            if hit(mx, my, sw - 50.0, 22.0, 26.0, 24.0) {
                panels[2] = !panels[2];
                handled = true;
            }

            if panels[3] {
                if hit(mx, my, sw - 50.0, sh - 37.0, 26.0, 24.0) {
                    panels[3] = false;
                    handled = true;
                } else if my >= sh - 42.0 && my <= sh - 8.0 {
                    let mut bx = 245.0;
                    for (i, &(_, bw, ..)) in THEMES.iter().enumerate() {
                        if hit(mx, my, bx, sh - 37.0, bw, 24.0) {
                            theme_idx = i;
                            handled = true;
                        }
                        bx += bw + 5.0;
                    }
                    if hit(mx, my, bx + 8.0, sh - 37.0, 68.0, 24.0) && demo_ttl <= 0.0 {
                        demo_ttl = 11.5;
                        demo_step = 0;
                        handled = true;
                    }
                }
            } else if hit(mx, my, sw - 54.0, sh - 42.0, 38.0, 34.0) {
                panels[3] = true;
                handled = true;
            }

            if !handled {
                let now = get_time();
                if now - last_click < 0.35 {
                    toggle_fs(&mut fs, &mut saved);
                }
                last_click = now;
            }
        }

        if demo_ttl > 0.0 {
            demo_ttl = (demo_ttl - 0.016).max(0.0);
            let el = 11.5 - demo_ttl;
            if let Ok(mut s) = state.lock() {
                if demo_ttl <= 0.0 {
                    s.in_match = false;
                    s.alive = true;
                    s.hp = 1.0;
                    s.streak = 0;
                } else {
                    s.in_match = true;
                    s.last_pkt = Instant::now();
                    s.hero = "npc_dota_hero_nevermore".to_string();
                    s.clock = 1520 + el as i64;
                    s.lh = 248;
                    s.dn = 34;

                    let stages: &[(f32, u8, bool, f32, i64, i32, f32, &str, f32)] = &[
                        (2.2, 1, true, 0.24, 11, 0, 0.0, "", 0.0),
                        (3.4, 2, true, 0.85, 12, 2, 0.55, "DOUBLE KILL!", 2.0),
                        (4.6, 3, true, 0.85, 13, 3, 0.75, "TRIPLE KILL!", 2.0),
                        (5.8, 4, true, 0.85, 14, 4, 0.90, "ULTRA KILL!", 2.0),
                        (8.2, 5, true, 0.85, 15, 5, 1.00, "RAMPAGE!!", 2.6),
                        (10.2, 6, false, 0.0, 15, 5, 0.0, "", 0.0),
                        (12.0, 7, true, 1.0, 15, 0, 0.0, "", 0.0),
                    ];
                    for &(lim, stg, alv, hp_v, kl, strk, rg, qt, qtl) in stages {
                        if el < lim {
                            if demo_step < stg {
                                demo_step = stg;
                                s.alive = alv;
                                s.hp = hp_v;
                                s.kills = kl;
                                s.streak = strk;
                                if stg == 1 {
                                    s.d_flash = 1.0;
                                } else if stg <= 5 {
                                    s.k_flash = 1.0;
                                    s.k_rage = rg;
                                    s.quote = qt.to_string();
                                    s.q_ttl = qtl;
                                }
                            }
                            break;
                        }
                    }
                }
            }
        }

        clear_background(Color::from_rgba(5, 2, 10, 255));

        let cols = (sw / cw) as i32;
        let rows = ((sh - if panels[3] { 44.0 } else { 0.0 }) / ch) as i32;

        let (bass, peak, in_match, hero, hp, alive, kills, lh, dn, clock, k_flash, k_rage, d_flash, quote, q_ttl, streak) = {
            let mut s = state.lock().unwrap();
            s.k_flash = (s.k_flash - 0.022).max(0.0);
            s.k_rage = (s.k_rage - 0.0065).max(0.0);
            s.d_flash = (s.d_flash - 0.032).max(0.0);
            s.q_ttl = (s.q_ttl - 0.016).max(0.0);
            if s.in_match && s.last_pkt.elapsed() > Duration::from_secs(3) {
                s.in_match = false;
                s.alive = true;
                s.hp = 1.0;
            }
            (s.bass, s.peak, s.in_match, s.hero.clone(), s.hp, s.alive, s.kills, s.lh, s.dn, s.clock, s.k_flash, s.k_rage, s.d_flash, s.quote.clone(), s.q_ttl, s.streak)
        };

        let mouse = dev.get_mouse();
        let (mx, my) = (mouse.coords.0 as f32, mouse.coords.1 as f32);
        max_x = max_x.max(mx);
        max_y = max_y.max(my);

        let down = mouse.button_pressed.get(1).copied().unwrap_or(false) || mouse.button_pressed.get(2).copied().unwrap_or(false);
        let now = Instant::now();
        if down && !was_down {
            actions.push_back(now);
        }
        was_down = down;

        let keys = dev.get_keys();
        for k in &keys {
            if !prev_keys.contains(k) {
                actions.push_back(now);
                let idx = match k {
                    Keycode::Q => Some(0),
                    Keycode::W => Some(1),
                    Keycode::E => Some(2),
                    Keycode::R => Some(3),
                    Keycode::D => Some(4),
                    Keycode::F => Some(5),
                    _ => None,
                };
                if let Some(i) = idx {
                    key_glow[i] = 1.0;
                }
            }
        }
        prev_keys = keys;

        while actions.front().is_some_and(|&f| now.duration_since(f) > Duration::from_secs(60)) {
            actions.pop_front();
        }
        let apm = actions.len() as f32;
        if now.duration_since(last_sample) >= Duration::from_millis(500) {
            apm_hist.pop_front();
            apm_hist.push_back(apm);
            last_sample = now;
        }
        for g in &mut key_glow {
            *g = (*g - 0.06).max(0.0);
        }

        let low_hp = if in_match && alive && hp < 0.30 { ((0.30 - hp) / 0.30) * 0.75 } else { 0.0 };
        let rage = (d_flash + low_hp + k_rage).clamp(0.0, 1.0);
        let energy = (rage + k_flash + bass * 0.65).clamp(0.0, 1.3);

        let look_x = ((mx / max_x).clamp(0.0, 1.0) * 2.0 - 1.0) * 0.34;
        let look_y = ((my / max_y).clamp(0.0, 1.0) * 2.0 - 1.0) * 0.18;
        let t = get_time() as f32;

        let target_lid = if in_match && !alive { 0.0 } else { 1.0 };
        lid_pos = if lid_pos < target_lid { (lid_pos + 0.035).min(target_lid) } else { (lid_pos - 0.035).max(target_lid) };

        let bc = t % 7.0;
        let blink = if bc > 6.65 && rage < 0.2 && lid_pos > 0.95 {
            (1.0 - (((bc - 6.65) / 0.35) * std::f32::consts::PI).sin()).max(0.0)
        } else {
            1.0
        };

        let lid_open = (0.44 + energy * 0.05) * blink * lid_pos;
        let squeeze = (1.0 - rage * 0.74).max(0.20);
        let pupil_pulse = bass * 0.05 + (t * 2.5).sin() * 0.01;

        let streak_boost = if streak >= 2 { 1.0 + (streak as f32 * 0.18).min(0.9) } else { 1.0 };
        let shake = (k_rage * streak_boost).max(d_flash * 0.8);
        let (sx, sy) = if shake > 0.12 {
            ((t * 88.0).sin() * 0.016 * shake, (t * 74.0).cos() * 0.013 * shake)
        } else {
            (0.0, 0.0)
        };

        let (_, _, tr, tg, tb, ar, ag, ab) = THEMES[theme_idx];

        for y in 0..rows {
            let ny = (y as f32 / rows as f32) * 2.0 - 1.0 + sy;
            let glitch = if rage > 0.2 && ((y as f32 * 0.8 + t * 55.0).sin() > 0.90) {
                (t * 95.0).cos() * 0.05 * rage
            } else {
                0.0
            };

            for x in 0..cols {
                let nx = ((x as f32 / cols as f32) * 2.0 - 1.0) * (sw / sh) * 0.85 + glitch + sx;
                let (px, py) = (x as f32 * cw, (y + 1) as f32 * ch);

                let eye_w = 1.18;
                let norm_x = (nx / eye_w).clamp(-1.0, 1.0);
                let arch = (1.0 - norm_x.powi(2)).max(0.0).powf(1.15);
                let seam = norm_x * 0.025 * (1.0 - norm_x.abs());
                let top_lid = arch * lid_open + seam;
                let bot_lid = -arch * (lid_open * 0.88) + seam;

                let closed = lid_open < 0.008;
                if closed || nx.abs() >= eye_w || ny > top_lid || ny < bot_lid {
                    let dy = if closed { (ny - seam).abs() } else if ny > top_lid { ny - top_lid } else { bot_lid - ny };
                    let dx = (nx.abs() - eye_w).max(0.0);
                    let dist = (dx * dx + dy * dy).sqrt();

                    if closed && nx.abs() < eye_w && dy < 0.07 {
                        let g = (1.0 - dy / 0.07).powi(2);
                        let sym = if dy < 0.015 { "=" } else if ny < seam && ((nx * 36.0).sin() > 0.2) { "/" } else { "." };
                        draw_text(
                            sym,
                            px,
                            py,
                            fsize,
                            Color::from_rgba(
                                ((tr as f32 * 0.3) + g * (ar as f32 * 0.7)) as u8,
                                ((tg as f32 * 0.3) + g * (ag as f32 * 0.7)) as u8,
                                ((tb as f32 * 0.3) + g * (ab as f32 * 0.7)) as u8,
                                255,
                            ),
                        );
                        continue;
                    }

                    let wave = k_flash.max(d_flash).max(bass * 0.7);
                    let ring = if wave > 0.08 && !closed {
                        let rdist = (dist - (1.0 - wave) * 0.85).abs();
                        if rdist < 0.06 { (1.0 - rdist / 0.06) * wave } else { 0.0 }
                    } else {
                        0.0
                    };

                    let aura_r = 0.14 + energy * 0.14;
                    if (dist < aura_r || ring > 0.05) && !closed {
                        let lashes = if ny > top_lid && dy < 0.09 && nx.abs() < eye_w + 0.05 {
                            ((nx * 36.0 + ny * 18.0).sin() * 0.5 + 0.5).powi(3) * (1.0 - dy / 0.09)
                        } else {
                            0.0
                        };
                        let base_g = if dist < aura_r && nx.abs() < eye_w + 0.1 {
                            (1.0 - dist / aura_r).powi(2) * (0.55 + energy * 0.45) + lashes * 0.7
                        } else {
                            0.0
                        };
                        let glow = (base_g + ring * 0.9).clamp(0.0, 1.0);
                        if glow > 0.06 {
                            let sym = if ring > 0.3 { "#" } else if lashes > 0.35 { "/" } else if dist < 0.02 { "=" } else { "." };
                            draw_text(
                                sym,
                                px,
                                py,
                                fsize,
                                Color::from_rgba(
                                    (mix(ar as f32, 255.0, rage) * glow).min(255.0) as u8,
                                    (mix(ag as f32, 25.0, rage) * glow).min(255.0) as u8,
                                    (mix(ab as f32, 45.0, rage) * glow).min(255.0) as u8,
                                    255,
                                ),
                            );
                            continue;
                        }
                    }

                    let (fx, fy) = (x as f32, y as f32);
                    let spd = if closed { 0.4 } else { 1.0 + energy * 2.2 };
                    let w1 = (nx * 3.5 + t * 1.3 * spd).sin() * (ny * 4.5 - t * 1.1).cos();
                    let w2 = ((nx * 2.0 - ny * 2.0) * 3.0 + t * 2.0).sin();
                    let plasma = ((w1 + w2) * 0.25 + 0.5).powi(3);

                    let hash = ((fx * 12.9898).sin() * 43758.5453).fract().abs();
                    let stream = ((fy * 0.35 - t * (4.0 + hash * 9.0) * spd + hash * 50.0).sin() * 0.5 + 0.5).powi(6);
                    let bg = (plasma * (0.38 + bass * 0.4) + stream * 0.65).clamp(0.0, 1.0);

                    if bg > 0.12 {
                        let seed = ((fx * 7.0 + fy * 13.0 + (t * 8.0 * spd).floor()) as usize) % 10;
                        let sym = if stream > 0.5 { &glyphs[16 + seed] } else if bg > 0.35 { ":" } else { "." };
                        draw_text(
                            sym,
                            px,
                            py,
                            fsize,
                            Color::from_rgba(
                                (15.0 + bg * mix(tr as f32, 235.0, rage) * 0.85).min(255.0) as u8,
                                (5.0 + bg * mix(tg as f32, 20.0, rage) * 0.75).min(255.0) as u8,
                                (15.0 + bg * mix(tb as f32, 40.0, rage) * 0.85).min(255.0) as u8,
                                255,
                            ),
                        );
                    }
                    continue;
                }

                let (dx, dy) = (nx - look_x, ny - look_y);
                let dist = (dx * dx + dy * dy).sqrt();
                let shadow = ((top_lid - ny) * 6.5).clamp(0.18, 1.0) * ((ny - bot_lid) * 9.0).clamp(0.45, 1.0);
                let iris_r = 0.43 + bass * 0.03;
                let pupil_r = (0.155 + pupil_pulse).clamp(0.08, 0.25);

                if dist < iris_r {
                    let g1 = ((dx + 0.11).powi(2) + (dy + 0.095).powi(2)).sqrt();
                    let g2 = ((dx - 0.13).powi(2) + (dy - 0.11).powi(2)).sqrt();
                    let p_dist = ((dx / squeeze).powi(2) + dy.powi(2)).sqrt();

                    if g1 < 0.052 || g2 < 0.022 {
                        draw_text("@", px, py, fsize, Color::from_rgba(255, 240, 255, 255));
                    } else if p_dist < pupil_r {
                        if (p_dist / pupil_r).powi(8) > 0.78 {
                            draw_text(
                                ":",
                                px,
                                py,
                                fsize,
                                Color::from_rgba(
                                    (mix(tr as f32, 255.0, rage) * 0.6) as u8,
                                    (mix(tg as f32, 20.0, rage) * 0.6) as u8,
                                    (mix(tb as f32, 40.0, rage) * 0.6) as u8,
                                    255,
                                ),
                            );
                        }
                    } else {
                        let angle = dy.atan2(dx);
                        let f1 = (angle * 24.0 + (dist * 8.0).sin() * 0.5).sin() * 0.5 + 0.5;
                        let f2 = (angle * 72.0 - dist * 18.0).cos() * 0.5 + 0.5;
                        let ring = (1.0 - ((dist - (pupil_r + 0.06)).abs() * 14.0).clamp(0.0, 1.0)).powi(2);
                        let rim = (1.0 - (dist / iris_r).powi(4)).clamp(0.12, 1.0);

                        let val = ((f1 * 0.42 + f2 * 0.33 + ring * (0.55 + energy * 0.4)) * rim * shadow).clamp(0.06, 1.0);
                        let idx = (val * (CHARS.len() - 1) as f32) as usize;
                        let gain = 0.55 + val * 0.55;

                        if idx > 0 {
                            draw_text(
                                &glyphs[idx],
                                px,
                                py,
                                fsize,
                                Color::from_rgba(
                                    (mix(mix(tr as f32, ar as f32, val), 165.0 + val * 90.0, rage) * gain).min(255.0) as u8,
                                    (mix(mix(tg as f32, ag as f32, val), 15.0 + val.powi(3) * 55.0, rage) * gain).min(255.0) as u8,
                                    (mix(mix(tb as f32, ab as f32, val), 25.0 + val.powi(3) * 45.0, rage) * gain).min(255.0) as u8,
                                    255,
                                ),
                            );
                        }
                    }
                } else {
                    let vp = (ny - bot_lid) / (top_lid - bot_lid).max(0.01);
                    let vc = (vp * std::f32::consts::PI).sin().powf(0.55);
                    let hc = (1.0 - (nx.abs() / eye_w).powi(2)).max(0.04);
                    let vw = (ny * 26.0 + (nx * 12.0).sin() * 2.5).sin().abs();
                    let veins = ((1.0 - vw).powi(7) * (0.45 + energy * 0.5 + rage * 1.1)) * (1.0 - hc * 0.75);

                    let sc = ((vc * hc * shadow) - veins * 0.4).clamp(0.05, 1.0);
                    let idx = (sc * (CHARS.len() - 1) as f32) as usize;

                    let b_sr = 65.0 + sc * 155.0 + (ar as f32 * 0.12);
                    let b_sg = 55.0 + sc * 145.0 + (ag as f32 * 0.12);
                    let b_sb = 75.0 + sc * 155.0 + (ab as f32 * 0.12);

                    if idx > 0 {
                        draw_text(
                            &glyphs[idx],
                            px,
                            py,
                            fsize,
                            Color::from_rgba(
                                (mix(b_sr, b_sr + 55.0, rage) + veins * 140.0).min(255.0) as u8,
                                mix(b_sg, b_sg * 0.28, rage).max(0.0).min(255.0) as u8,
                                mix(b_sb, b_sb * 0.28, rage).max(0.0).min(255.0) as u8,
                                255,
                            ),
                        );
                    }
                }
            }
        }

        render_hud(
            sw,
            sh,
            apm,
            &apm_hist,
            &key_glow,
            bass,
            peak,
            in_match,
            &hero,
            hp,
            alive,
            kills,
            lh,
            dn,
            clock,
            k_flash,
            rage,
            theme_idx,
            &panels,
            cfg_ok,
            demo_ttl > 0.0,
        );

        if q_ttl > 0.01 && !quote.is_empty() {
            let alpha = (q_ttl.min(1.0) * 255.0) as u8;
            let text = format!("\"{}\"", quote);
            let qf = if streak >= 4 { 32.0 } else { 26.0 };
            let dims = measure_text(&text, None, qf as u16, 1.0);
            let (qx, qy) = ((sw - dims.width) * 0.5, sh * 0.78);

            draw_rectangle(qx - 18.0, qy - dims.height - 8.0, dims.width + 36.0, dims.height + 18.0, Color::from_rgba(8, 3, 16, (alpha as f32 * 0.92) as u8));
            let qc = if streak >= 5 {
                Color::from_rgba(255, 45, 75, alpha)
            } else if streak >= 2 {
                Color::from_rgba(255, 215, 50, alpha)
            } else {
                Color::from_rgba(ar, ag, ab, alpha)
            };
            draw_rectangle_lines(qx - 18.0, qy - dims.height - 8.0, dims.width + 36.0, dims.height + 18.0, 2.0, qc);
            draw_text(&text, qx, qy, qf, qc);
        }

        next_frame().await;

        let target_frame = Duration::from_millis(16);
        let elapsed = last_frame.elapsed();
        if elapsed < target_frame {
            thread::sleep(target_frame - elapsed);
        }
        last_frame = Instant::now();
    }
}

fn render_hud(
    sw: f32,
    sh: f32,
    apm: f32,
    hist: &VecDeque<f32>,
    glow: &[f32; 6],
    bass: f32,
    peak: f32,
    in_match: bool,
    hero: &str,
    hp: f32,
    alive: bool,
    kills: i64,
    lh: i64,
    dn: i64,
    clock: i64,
    k_flash: f32,
    rage: f32,
    theme_idx: usize,
    panels: &[bool; 4],
    cfg_ok: bool,
    demo: bool,
) {
    let (_, _, tr, tg, tb, ar, ag, ab) = THEMES[theme_idx];
    let panel = Color::from_rgba(8, 3, 16, 235);
    let border = if rage > 0.3 { Color::from_rgba(255, 35, 65, 255) } else { Color::from_rgba(tr, tg, tb, 255) };
    let fg = Color::from_rgba(238, 225, 250, 255);
    let accent = Color::from_rgba(ar, ag, ab, 255);

    let (lx, ly, lw) = (16.0, 16.0, 380.0);
    let in_h = if panels[0] { 165.0 } else { 36.0 };

    draw_rectangle(lx, ly, lw, in_h, panel);
    draw_rectangle_lines(lx, ly, lw, in_h, 2.0, border);
    toggle_btn(lx + lw - 34.0, ly + 6.0, panels[0], border, accent);

    if panels[0] {
        draw_text("INPUT MONITOR", lx + 14.0, ly + 26.0, 20.0, accent);
        draw_text(&format!("APM: {:03}", apm as i32), lx + 235.0, ly + 26.0, 22.0, fg);

        let bw = lw - 28.0;
        draw_rectangle(lx + 14.0, ly + 38.0, bw, 12.0, Color::from_rgba(25, 15, 35, 255));
        draw_rectangle(lx + 14.0, ly + 38.0, bw * (apm / 220.0).clamp(0.0, 1.0), 12.0, border);

        let step = bw / hist.len() as f32;
        for (i, &val) in hist.iter().enumerate() {
            let h = ((val / 220.0).clamp(0.05, 1.0)) * 38.0;
            draw_rectangle(lx + 14.0 + i as f32 * step, ly + 98.0 - h, (step - 2.0).max(2.0), h, Color::from_rgba(tr, tg, tb, 210));
        }

        for (i, k) in ["Q", "W", "E", "R", "D", "F"].iter().enumerate() {
            let bx = lx + 14.0 + i as f32 * 59.0;
            let g = glow[i];
            let bg = Color::from_rgba(
                (20.0 + g * (ar as f32 * 0.7)) as u8,
                (12.0 + g * (ag as f32 * 0.7)) as u8,
                (28.0 + g * (ab as f32 * 0.7)) as u8,
                255,
            );
            draw_rectangle(bx, ly + 114.0, 50.0, 36.0, bg);
            draw_rectangle_lines(bx, ly + 114.0, 50.0, 36.0, 2.0, border);
            draw_text(k, bx + 18.0, ly + 140.0, 24.0, fg);
        }
    } else {
        draw_text(&format!("INPUT MONITOR  [APM: {:03}]", apm as i32), lx + 14.0, ly + 25.0, 19.0, accent);
    }

    let sy = ly + in_h + 12.0;
    let tm_h = if panels[1] { 152.0 } else { 36.0 };

    draw_rectangle(lx, sy, lw, tm_h, panel);
    draw_rectangle_lines(lx, sy, lw, tm_h, 2.0, border);
    toggle_btn(lx + lw - 34.0, sy + 6.0, panels[1], border, accent);

    if panels[1] {
        draw_text("OBJECTIVE TIMERS", lx + 14.0, sy + 24.0, 19.0, accent);
        if in_match && clock >= 0 {
            let next_pwr = if clock < 360 { 360 } else { ((clock / 120) + 1) * 120 };
            let next_bnt = ((clock / 180) + 1) * 180;
            let next_wis = ((clock / 420) + 1) * 420;
            let rows = [
                ("POWER RUNE", next_pwr, next_pwr - clock),
                ("BOUNTY RUNE", next_bnt, next_bnt - clock),
                ("WISDOM RUNE", next_wis, next_wis - clock),
                ("LOTUS POOL", next_bnt, next_bnt - clock),
            ];
            for (idx, (name, target, rem)) in rows.iter().enumerate() {
                let y = sy + 52.0 + idx as f32 * 26.0;
                let soon = *rem <= 15;
                let col = if soon { Color::from_rgba(255, 215, 50, 255) } else { fg };
                draw_text(name, lx + 14.0, y, 18.0, col);
                draw_text(&format!("AT {:02}:{:02}  (IN {:02}:{:02})", target / 60, target % 60, rem / 60, rem % 60), lx + 165.0, y, 18.0, if soon { col } else { accent });
            }
        } else {
            for (i, line) in [
                "POWER RUNE   : EVERY 02:00 (6:00+)",
                "BOUNTY RUNE  : EVERY 03:00",
                "WISDOM RUNE  : EVERY 07:00",
                "LOTUS POOL   : EVERY 03:00",
            ]
            .iter()
            .enumerate()
            {
                draw_text(line, lx + 14.0, sy + 54.0 + i as f32 * 26.0, 17.0, fg);
            }
        }
    } else {
        draw_text("OBJECTIVE TIMERS", lx + 14.0, sy + 25.0, 19.0, accent);
    }

    let (rw, rx) = (380.0, sw - 396.0);
    let dt_h = if panels[2] { 165.0 } else { 36.0 };

    draw_rectangle(rx, 16.0, rw, dt_h, panel);
    draw_rectangle_lines(rx, 16.0, rw, dt_h, 2.0, border);
    toggle_btn(rx + rw - 34.0, 22.0, panels[2], border, accent);

    if panels[2] {
        if in_match {
            let sign = if clock < 0 { "-" } else { "" };
            let name = hero.replace("npc_dota_hero_", "").replace('_', " ").to_uppercase();
            draw_text(&name[..name.len().min(15)], rx + 14.0, 46.0, 24.0, fg);
            draw_text(&format!("{}{:02}:{:02}", sign, clock.abs() / 60, clock.abs() % 60), rx + 255.0, 46.0, 24.0, accent);

            let hpw = rw - 28.0;
            let hp_col = if !alive {
                Color::from_rgba(110, 110, 120, 255)
            } else if hp < 0.3 {
                Color::from_rgba(255, 45, 75, 255)
            } else if hp < 0.6 {
                Color::from_rgba(255, 190, 45, 255)
            } else {
                Color::from_rgba(70, 240, 140, 255)
            };

            draw_rectangle(rx + 14.0, 64.0, hpw, 22.0, Color::from_rgba(25, 12, 35, 255));
            if alive {
                draw_rectangle(rx + 14.0, 64.0, hpw * hp.clamp(0.0, 1.0), 22.0, hp_col);
            }
            draw_rectangle_lines(rx + 14.0, 64.0, hpw, 22.0, 1.5, border);

            let hp_txt = if !alive { "STATUS: DEAD".to_string() } else { format!("HP: {:03}%", (hp * 100.0) as i32) };
            draw_text(&hp_txt, rx + 22.0, 81.0, 19.0, Color::from_rgba(255, 255, 255, 255));

            draw_text(&format!("KILLS: {}", kills), rx + 14.0, 121.0, 23.0, fg);
            draw_text(&format!("CS: {}/{}", lh, dn), rx + 195.0, 121.0, 23.0, accent);

            let (msg, msg_col) = if demo {
                ("MODE: DEMO SIMULATION", Color::from_rgba(255, 215, 50, 255))
            } else if !alive {
                ("HERO DEFEATED // OFFLINE", Color::from_rgba(160, 140, 180, 255))
            } else if rage > 0.35 {
                ("COMBAT RAGE // HIGH ALERT", Color::from_rgba(255, 50, 75, 255))
            } else if k_flash > 0.2 {
                ("TARGET ELIMINATED!", Color::from_rgba(255, 215, 50, 255))
            } else {
                ("GSI: CONNECTED", Color::from_rgba(110, 230, 160, 255))
            };
            draw_text(msg, rx + 14.0, 158.0, 21.0, msg_col);
        } else {
            draw_text("DOTA 2 GSI", rx + 14.0, 48.0, 22.0, accent);
            draw_text("WAITING FOR MATCH...", rx + 14.0, 88.0, 20.0, fg);
            draw_text(if cfg_ok { "CFG: AUTO-INSTALLED" } else { "CFG: COPY TO DOTA FOLDER" }, rx + 14.0, 122.0, 18.0, Color::from_rgba(110, 230, 160, 255));
            draw_text("CLICK [DEMO] BELOW TO TEST", rx + 14.0, 156.0, 18.0, accent);
        }
    } else {
        let mini = if in_match { format!("DOTA 2 GSI  [K: {}  HP: {:03}%]", kills, (hp * 100.0) as i32) } else { "DOTA 2 GSI  [STANDBY]".to_string() };
        draw_text(&mini, rx + 14.0, 41.0, 19.0, accent);
    }

    if panels[3] {
        draw_rectangle(16.0, sh - 42.0, sw - 32.0, 34.0, panel);
        draw_rectangle_lines(16.0, sh - 42.0, sw - 32.0, 34.0, 1.5, border);
        draw_text("[F11] FULLSCREEN | THEME:", 28.0, sh - 19.0, 17.0, fg);

        let mut bx = 245.0;
        for (i, &(label, bw, r, g, b, ..)) in THEMES.iter().enumerate() {
            let sel = theme_idx == i;
            let col = Color::from_rgba(r, g, b, 255);
            let fill = if sel { Color::from_rgba((r as f32 * 0.35) as u8, (g as f32 * 0.35) as u8, (b as f32 * 0.35) as u8, 255) } else { Color::from_rgba(18, 12, 26, 255) };
            draw_rectangle(bx, sh - 37.0, bw, 24.0, fill);
            draw_rectangle_lines(bx, sh - 37.0, bw, 24.0, if sel { 2.0 } else { 1.0 }, col);
            draw_text(label, bx + 6.0, sh - 19.0, 15.0, col);
            bx += bw + 5.0;
        }

        let d_col = if demo { Color::from_rgba(255, 215, 50, 255) } else { accent };
        draw_rectangle(bx + 8.0, sh - 37.0, 68.0, 24.0, Color::from_rgba(25, 15, 40, 255));
        draw_rectangle_lines(bx + 8.0, sh - 37.0, 68.0, 24.0, 1.5, d_col);
        draw_text("[DEMO]", bx + 15.0, sh - 19.0, 15.0, d_col);

        let eq_x = sw - 295.0;
        if eq_x > bx + 90.0 {
            draw_text("AUDIO:", eq_x - 68.0, sh - 19.0, 17.0, accent);
            for i in 0..16 {
                let lvl = if i < 6 { bass } else { peak };
                let col = if lvl > (i as f32 / 16.0) * 0.85 { border } else { Color::from_rgba(35, 20, 50, 255) };
                draw_rectangle(eq_x + i as f32 * 13.0, sh - 34.0, 9.0, 18.0, col);
            }
        }
        toggle_btn(sw - 50.0, sh - 37.0, true, border, accent);
    } else {
        draw_rectangle(sw - 54.0, sh - 42.0, 38.0, 34.0, panel);
        draw_rectangle_lines(sw - 54.0, sh - 42.0, 38.0, 34.0, 1.5, border);
        toggle_btn(sw - 46.0, sh - 36.0, false, border, accent);
    }
}

fn toggle_btn(x: f32, y: f32, open: bool, border: Color, accent: Color) {
    draw_rectangle_lines(x, y, 22.0, 22.0, 1.5, border);
    draw_text(if open { "-" } else { "+" }, x + 6.0, y + 16.0, 18.0, accent);
}

fn spawn_audio(state: Arc<Mutex<State>>) {
    thread::spawn(move || {
        let Some(dev) = cpal::default_host().default_output_device() else { return; };
        let Ok(cfg) = dev.default_output_config() else { return; };
        let st = Arc::clone(&state);

        if let cpal::SampleFormat::F32 = cfg.sample_format() {
            if let Ok(s) = dev.build_input_stream(
                &cfg.config(),
                move |data: &[f32], _| {
                    let (mut sq, mut mv) = (0.0_f32, 0.0_f32);
                    for &v in data.iter().step_by(4) {
                        let a = v.abs();
                        sq += a * a;
                        mv = mv.max(a);
                    }
                    let rms = (sq / (data.len() as f32 / 4.0).max(1.0)).sqrt();
                    if let Ok(mut g) = st.lock() {
                        g.bass = (g.bass * 0.7 + (rms * 5.5).min(1.0) * 0.3).clamp(0.0, 1.0);
                        g.peak = (g.peak * 0.65 + (mv * 2.2).min(1.0) * 0.35).clamp(0.0, 1.0);
                    }
                },
                |_| {},
                None,
            ) {
                let _ = s.play();
                loop {
                    thread::sleep(Duration::from_secs(10));
                }
            }
        }
    });
}

fn spawn_gsi(state: Arc<Mutex<State>>) {
    thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("127.0.0.1:3005") else { return; };
        let (mut prev_k, mut prev_hp) = (None, None);

        for conn in listener.incoming().flatten() {
            let st = Arc::clone(&state);
            thread::spawn(move || {
                let mut stream = conn;
                let _ = stream.set_nodelay(true);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let (mut raw, mut buf) = (Vec::with_capacity(16384), [0_u8; 4096]);

                loop {
                    let mut total = usize::MAX;
                    while raw.len() < total {
                        match stream.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => {
                                raw.extend_from_slice(&buf[..n]);
                                if total == usize::MAX {
                                    let hdr = String::from_utf8_lossy(&raw);
                                    if let Some(pos) = hdr.find("\r\n\r\n") {
                                        let len = hdr[..pos]
                                            .lines()
                                            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()))
                                            .unwrap_or(0);
                                        total = pos + 4 + len;
                                    }
                                }
                            }
                        }
                    }

                    if total != usize::MAX && raw.len() >= total {
                        let req = String::from_utf8_lossy(&raw[..total]);
                        if let Some(pos) = req.find("\r\n\r\n") {
                            if let Ok(v) = serde_json::from_str::<Value>(&req[pos + 4..]) {
                                if let Ok(mut s) = st.lock() {
                                    if let Some(name) = v["hero"]["name"].as_str() {
                                        s.in_match = true;
                                        s.last_pkt = Instant::now();
                                        s.hero = name.to_string();

                                        if let Some(alive) = v["hero"]["alive"].as_bool() {
                                            s.alive = alive;
                                            if !alive {
                                                prev_hp = Some(0.0);
                                            }
                                        }
                                        if let Some(hp) = v["hero"]["health_percent"].as_i64() {
                                            let cur = (hp as f32 / 100.0).clamp(0.0, 1.0);
                                            if let Some(old) = prev_hp {
                                                if cur < old - 0.01 && s.alive {
                                                    s.d_flash = (s.d_flash + ((old - cur) * 4.0).max(0.45)).min(1.0);
                                                }
                                            }
                                            prev_hp = Some(cur);
                                            s.hp = cur;
                                        }
                                        if let Some(clk) = v["map"]["clock_time"].as_i64() {
                                            s.clock = clk;
                                        }
                                        if let Some(lh) = v["player"]["last_hits"].as_i64() {
                                            s.lh = lh;
                                        }
                                        if let Some(dn) = v["player"]["denies"].as_i64() {
                                            s.dn = dn;
                                        }
                                        if let Some(k) = v["player"]["kills"].as_i64() {
                                            if let Some(old) = prev_k {
                                                if k > old {
                                                    let diff = (k - old) as i32;
                                                    s.k_flash = 1.0;
                                                    s.streak = if s.last_kill.elapsed() <= Duration::from_secs(18) { s.streak + diff } else { diff };
                                                    s.last_kill = Instant::now();
                                                    s.k_rage = match s.streak { 5.. => 1.0, 4 => 0.90, 3 => 0.78, 2 => 0.65, _ => 0.50 };
                                                    s.quote = match s.streak {
                                                        5.. => "RAMPAGE!!".into(),
                                                        4 => "ULTRA KILL!".into(),
                                                        3 => "TRIPLE KILL!".into(),
                                                        2 => "DOUBLE KILL!".into(),
                                                        _ if k == 1 => "FIRST BLOOD!".into(),
                                                        _ => QUOTES[(k as usize) % QUOTES.len()].into(),
                                                    };
                                                    s.q_ttl = 4.0;
                                                }
                                            }
                                            prev_k = Some(k);
                                            s.kills = k;
                                        }
                                    } else {
                                        s.in_match = false;
                                        s.alive = true;
                                        s.hp = 1.0;
                                        s.streak = 0;
                                        prev_k = None;
                                        prev_hp = None;
                                    }
                                }
                            }
                        }
                        raw.drain(..total);
                    }

                    if stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n").is_err() {
                        break;
                    }
                    let _ = stream.flush();
                }
            });
        }
    });
}
