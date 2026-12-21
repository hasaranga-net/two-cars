mod audio;
mod game;
mod render;
mod storage;

use macroquad::prelude::*;

use crate::audio::SoundBank;
use crate::game::{Game, GameEvent, GameState, Side};
use crate::render::{render_game, UiRects};
use crate::storage::{load_save, persist_save, SaveData};

fn window_conf() -> Conf {
    Conf {
        window_title: "Two Cars".to_owned(),
        window_width: 450,
        window_height: 800,
        high_dpi: true,
        sample_count: 4,
        fullscreen: cfg!(target_os = "android"),
        ..Default::default()
    }
}

#[derive(Clone, Copy, Debug)]
struct PointerTap {
    x: f32,
    y: f32,
}

/// Entry point shared by Desktop (`main.rs`) and Android (`quad_main`).
pub fn run() {
    macroquad::Window::from_config(window_conf(), run_game());
}

/// Called by `miniquad`'s Android `QuadNative.activityOnCreate`.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn quad_main() {
    run();
}

async fn run_game() {
    let save = load_save();
    let seed = (get_time() * 1_000_000.0) as u64 ^ 0xA5A5_5A5A_1234_5678;
    let mut game = Game::new(save.best_score, seed);
    let mut sound = SoundBank::generate(save.muted).await;
    let mut events: Vec<GameEvent> = Vec::with_capacity(16);
    let mut ui = UiRects::default();
    let mut run_time = 0.0f32;
    let mut last_best_saved = save.best_score;

    loop {
        let dt = get_frame_time();
        let taps = collect_new_taps();
        events.clear();

        // Handle UI buttons first so tapping Mute/Pause doesn't also swerve a car.
        let mut consumed_taps = Vec::new();
        for (i, tap) in taps.iter().enumerate() {
            if let Some(r) = ui.mute_btn {
                if r.contains(tap.x, tap.y) {
                    sound.muted = !sound.muted;
                    persist_save(SaveData {
                        best_score: game.best_score,
                        muted: sound.muted,
                    });
                    if !sound.muted {
                        sound.play_click();
                    }
                    consumed_taps.push(i);
                    continue;
                }
            }

            match game.state {
                GameState::Title => {
                    if ui.play_btn.map_or(false, |r| r.contains(tap.x, tap.y)) {
                        sound.play_click();
                        game.start_run();
                        run_time = 0.0;
                        consumed_taps.push(i);
                    }
                }
                GameState::Playing => {
                    if ui.pause_btn.map_or(false, |r| r.contains(tap.x, tap.y)) {
                        sound.play_click();
                        game.toggle_pause();
                        consumed_taps.push(i);
                    }
                }
                GameState::Paused => {
                    if ui.resume_btn.map_or(false, |r| r.contains(tap.x, tap.y)) {
                        sound.play_click();
                        game.toggle_pause();
                        consumed_taps.push(i);
                    } else if ui.restart_btn.map_or(false, |r| r.contains(tap.x, tap.y)) {
                        sound.play_click();
                        game.start_run();
                        run_time = 0.0;
                        consumed_taps.push(i);
                    } else if ui.menu_btn.map_or(false, |r| r.contains(tap.x, tap.y)) {
                        sound.play_click();
                        game = Game::new(game.best_score, (get_time() * 999_983.0) as u64);
                        run_time = 0.0;
                        consumed_taps.push(i);
                    }
                }
                GameState::GameOver => {
                    if ui.restart_btn.map_or(false, |r| r.contains(tap.x, tap.y)) {
                        sound.play_click();
                        game.start_run();
                        run_time = 0.0;
                        consumed_taps.push(i);
                    } else if ui.menu_btn.map_or(false, |r| r.contains(tap.x, tap.y)) {
                        sound.play_click();
                        game = Game::new(game.best_score, (get_time() * 999_983.0) as u64);
                        run_time = 0.0;
                        consumed_taps.push(i);
                    } else if game.can_quick_restart() {
                        // Convenient instant retry when tapping outside the card too.
                        sound.play_click();
                        game.start_run();
                        run_time = 0.0;
                        consumed_taps.push(i);
                    }
                }
            }
        }

        // Gameplay touch/click controls (supports simultaneous two-thumb multi-touch!).
        let mid_x = screen_width() * 0.5;
        if game.state == GameState::Playing {
            for (i, tap) in taps.iter().enumerate() {
                if consumed_taps.contains(&i) {
                    continue;
                }
                if tap.x < mid_x {
                    game.switch_side(Side::Left, &mut events);
                } else {
                    game.switch_side(Side::Right, &mut events);
                }
            }
        }

        // Desktop keyboard controls.
        if is_key_pressed(KeyCode::M) {
            sound.muted = !sound.muted;
            persist_save(SaveData {
                best_score: game.best_score,
                muted: sound.muted,
            });
            if !sound.muted {
                sound.play_click();
            }
        }

        match game.state {
            GameState::Title => {
                if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter) {
                    sound.play_click();
                    game.start_run();
                    run_time = 0.0;
                }
            }
            GameState::Playing => {
                if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Escape) {
                    sound.play_click();
                    game.toggle_pause();
                } else {
                    let left = is_key_pressed(KeyCode::A)
                        || is_key_pressed(KeyCode::Left)
                        || is_key_pressed(KeyCode::F)
                        || is_key_pressed(KeyCode::Z);
                    let right = is_key_pressed(KeyCode::D)
                        || is_key_pressed(KeyCode::Right)
                        || is_key_pressed(KeyCode::J)
                        || is_key_pressed(KeyCode::Slash);

                    if left {
                        game.switch_side(Side::Left, &mut events);
                    }
                    if right {
                        game.switch_side(Side::Right, &mut events);
                    }
                }
            }
            GameState::Paused => {
                if is_key_pressed(KeyCode::P)
                    || is_key_pressed(KeyCode::Escape)
                    || is_key_pressed(KeyCode::Space)
                {
                    sound.play_click();
                    game.toggle_pause();
                }
            }
            GameState::GameOver => {
                if game.can_quick_restart()
                    && (is_key_pressed(KeyCode::Space)
                        || is_key_pressed(KeyCode::Enter)
                        || is_key_pressed(KeyCode::R))
                {
                    sound.play_click();
                    game.start_run();
                    run_time = 0.0;
                }
            }
        }

        // Advance simulation.
        game.update(dt, &mut events);
        if game.state == GameState::Playing {
            run_time += dt;
        }

        // Trigger procedural audio & save high score.
        for ev in &events {
            match *ev {
                GameEvent::SwitchedLane(side) => sound.play_switch(side == Side::Left),
                GameEvent::Collected { combo } => sound.play_collect(combo),
                GameEvent::Crashed => sound.play_crash(),
                GameEvent::Missed => sound.play_miss(),
                GameEvent::NewBest => sound.play_new_best(),
                GameEvent::SpeedMilestone(_) => {}
            }
        }

        if game.best_score > last_best_saved
            && matches!(game.state, GameState::GameOver | GameState::Paused)
        {
            last_best_saved = game.best_score;
            persist_save(SaveData {
                best_score: game.best_score,
                muted: sound.muted,
            });
        }

        // Render frame and record updated UI button rects.
        ui = render_game(&game, sound.muted, run_time);

        next_frame().await;
    }
}

/// Collects fresh taps using multi-touch on Android/mobile, falling back to
/// left mouse button clicks on desktop so touches never double-fire.
fn collect_new_taps() -> Vec<PointerTap> {
    let mut taps = Vec::new();
    let touch_list = touches();
    if !touch_list.is_empty() {
        for touch in touch_list {
            if touch.phase == TouchPhase::Started {
                taps.push(PointerTap {
                    x: touch.position.x,
                    y: touch.position.y,
                });
            }
        }
    } else if is_mouse_button_pressed(MouseButton::Left) {
        let (x, y) = mouse_position();
        taps.push(PointerTap { x, y });
    }
    taps
}
