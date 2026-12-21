//! Polished 2D renderer and responsive layout math for Two Cars.

use macroquad::prelude::*;

use crate::game::{
    Car, Game, GameState, ItemKind, LossReason, RoadItem, Side, CAR_H, CAR_W, CIRCLE_RADIUS,
    LANE_W, ROAD_H, ROAD_W, SQUARE_HALF,
};

// Palette — high-contrast midnight asphalt + coral red vs electric cyan.
const BG_OUTER_TOP: Color = Color::new(0.043, 0.055, 0.110, 1.0);
const BG_OUTER_BOT: Color = Color::new(0.067, 0.086, 0.165, 1.0);

const ROAD_LEFT_BG: Color = Color::new(0.082, 0.090, 0.155, 1.0);
const ROAD_RIGHT_BG: Color = Color::new(0.067, 0.098, 0.168, 1.0);

const RED_MAIN: Color = Color::new(1.00, 0.29, 0.42, 1.0); // #FF4A6B
const RED_DARK: Color = Color::new(0.76, 0.10, 0.27, 1.0);
const RED_GLOW: Color = Color::new(1.00, 0.35, 0.48, 1.0);

const BLUE_MAIN: Color = Color::new(0.08, 0.76, 1.00, 1.0); // #14C2FF
const BLUE_DARK: Color = Color::new(0.02, 0.44, 0.74, 1.0);
const BLUE_GLOW: Color = Color::new(0.20, 0.85, 1.00, 1.0);

const GOLD: Color = Color::new(1.00, 0.80, 0.22, 1.0);
const WHITE_SOFT: Color = Color::new(0.95, 0.97, 1.00, 1.0);
const MUTED_TEXT: Color = Color::new(0.68, 0.74, 0.86, 1.0);
const CARD_BG: Color = Color::new(0.075, 0.095, 0.175, 0.94);

#[derive(Clone, Copy, Debug)]
pub struct HitRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl HitRect {
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub screen_w: f32,
    pub screen_h: f32,
    pub scale: f32,
    pub road_x: f32,
    pub road_y: f32,
    pub road_w: f32,
    pub road_h: f32,
}

impl Viewport {
    pub fn compute(screen_w: f32, screen_h: f32) -> Self {
        let scale_y = screen_h / ROAD_H;
        let scale_x = screen_w / ROAD_W;
        // Fit the full road cleanly without cropping lanes on narrow phones
        // or stretching on wide desktop monitors.
        let scale = scale_x.min(scale_y);
        let road_w = ROAD_W * scale;
        let road_h = ROAD_H * scale;
        let road_x = (screen_w - road_w) * 0.5;
        let road_y = (screen_h - road_h) * 0.5;
        Self {
            screen_w,
            screen_h,
            scale,
            road_x,
            road_y,
            road_w,
            road_h,
        }
    }

    #[inline]
    pub fn vx(&self, x: f32) -> f32 {
        self.road_x + x * self.scale
    }

    #[inline]
    pub fn vy(&self, y: f32) -> f32 {
        self.road_y + y * self.scale
    }

    #[inline]
    pub fn vs(&self, s: f32) -> f32 {
        s * self.scale
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct UiRects {
    pub play_btn: Option<HitRect>,
    pub pause_btn: Option<HitRect>,
    pub mute_btn: Option<HitRect>,
    pub resume_btn: Option<HitRect>,
    pub restart_btn: Option<HitRect>,
    pub menu_btn: Option<HitRect>,
}

fn side_colors(side: Side) -> (Color, Color, Color) {
    match side {
        Side::Left => (RED_MAIN, RED_DARK, RED_GLOW),
        Side::Right => (BLUE_MAIN, BLUE_DARK, BLUE_GLOW),
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a.clamp(0.0, 1.0))
}

pub fn render_game(game: &Game, muted: bool, run_time: f32) -> UiRects {
    let vp = Viewport::compute(screen_width(), screen_height());
    let sx = vp.vs(game.shake_offset.0);
    let sy = vp.vs(game.shake_offset.1);
    let svp = Viewport {
        road_x: vp.road_x + sx,
        road_y: vp.road_y + sy,
        ..vp
    };

    // 1. Atmospheric gradient backdrop filling the entire window/screen.
    draw_vertical_gradient(0.0, 0.0, vp.screen_w, vp.screen_h, BG_OUTER_TOP, BG_OUTER_BOT);
    draw_side_speed_streaks(&vp, game);

    // 2. Road surfaces, lane markings, curbs, and tap flashes.
    draw_road(&svp, game);

    // 3. Car trails (underneath items & cars).
    for car in &game.cars {
        draw_car_trail(&svp, car);
    }

    // 4. Expanding ripples.
    for r in &game.ripples {
        let t = (r.age / r.max_age).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let radius = svp.vs(r.start_r + (r.end_r - r.start_r) * ease);
        let color = if r.alert {
            RED_MAIN
        } else {
            r.side.map(|s| side_colors(s).2).unwrap_or(WHITE_SOFT)
        };
        let thickness = svp.vs((1.0 - t) * if r.alert { 8.0 } else { 5.5 }).max(1.2);
        draw_circle_lines(svp.vx(r.x), svp.vy(r.y), radius, thickness, with_alpha(color, 1.0 - t));
    }

    // 5. Road items (Circles to collect, Squares to dodge).
    for item in &game.items {
        draw_item(&svp, item, game.time);
    }

    // 6. Missed-circle alert spotlight on Game Over.
    if let (Some(LossReason::MissedCircle { side }), Some((fx, fy))) =
        (game.loss_reason, game.fail_pos)
    {
        let pulse = (game.time * 9.0).sin() * 0.5 + 0.5;
        let col = side_colors(side).0;
        draw_circle_lines(
            svp.vx(fx),
            svp.vy(fy),
            svp.vs(CIRCLE_RADIUS * (1.35 + pulse * 0.45)),
            svp.vs(5.0),
            with_alpha(col, 0.55 + pulse * 0.4),
        );
        draw_circle(
            svp.vx(fx),
            svp.vy(fy),
            svp.vs(CIRCLE_RADIUS * 0.85),
            with_alpha(col, 0.25 + pulse * 0.15),
        );
    }

    // 7. Cars!
    for car in &game.cars {
        draw_car(&svp, car, game.state == GameState::Playing);
    }

    // 8. Particles.
    for p in &game.particles {
        let t = (p.age / p.max_age).clamp(0.0, 1.0);
        let alpha = (1.0 - t).powf(1.4);
        let color = if p.gold {
            GOLD
        } else {
            p.side.map(|s| side_colors(s).0).unwrap_or(WHITE_SOFT)
        };
        let sz = svp.vs(p.size * (1.0 - t * 0.45));
        let px = svp.vx(p.x);
        let py = svp.vy(p.y);
        if p.square {
            draw_rotated_rect(px, py, sz * 1.6, sz * 1.6, p.angle, with_alpha(color, alpha));
        } else {
            draw_circle(px, py, sz, with_alpha(color, alpha));
        }
    }

    // 9. Floating text popups (+1, NEW BEST!, FASTER!, MISSED!).
    for f in &game.popups {
        let t = (f.age / f.max_age).clamp(0.0, 1.0);
        let alpha = if t < 0.2 { t / 0.2 } else { 1.0 - ((t - 0.2) / 0.8) };
        let col = if f.gold {
            GOLD
        } else {
            f.side.map(|s| side_colors(s).2).unwrap_or(WHITE_SOFT)
        };
        let font_size = vp.vs(if f.gold { 32.0 } else { 28.0 }).max(16.0);
        draw_centered_text(&f.text, svp.vx(f.x), svp.vy(f.y), font_size, with_alpha(col, alpha));
    }

    // 10. Subtle tap guide during first few seconds of a run.
    if game.state == GameState::Playing && run_time < 3.2 && game.score < 3 {
        let fade = (1.0 - (run_time / 3.2).powi(2)).clamp(0.0, 1.0);
        draw_tap_hints(&vp, fade * 0.6);
    }

    // 11. Subtle speed-up edge flash.
    if game.speed_flash > 0.01 {
        draw_rectangle_lines(
            vp.road_x,
            vp.road_y,
            vp.road_w,
            vp.road_h,
            vp.vs(12.0),
            with_alpha(GOLD, game.speed_flash * 0.25),
        );
    }

    // 12. HUD & Overlays (unshaken viewport).
    let mut ui = UiRects::default();
    let mute_size = vp.vs(54.0).clamp(38.0, 56.0);
    let pad = vp.vs(16.0).clamp(10.0, 20.0);
    let top_y = (vp.road_y + pad).max(12.0);
    let right_x = (vp.road_x + vp.road_w - pad).min(vp.screen_w - 12.0);

    // Mute icon button (top-right).
    let mute_rect = HitRect {
        x: right_x - mute_size,
        y: top_y,
        w: mute_size,
        h: mute_size,
    };
    draw_icon_button(mute_rect, false);
    draw_speaker_icon(
        mute_rect.x + mute_rect.w * 0.5,
        mute_rect.y + mute_rect.h * 0.5,
        mute_size * 0.26,
        muted,
    );
    ui.mute_btn = Some(mute_rect);

    match game.state {
        GameState::Title => {
            draw_title_overlay(&vp, game, &mut ui);
        }
        GameState::Playing => {
            // Pause button (left of mute button).
            let pause_rect = HitRect {
                x: mute_rect.x - mute_size - pad * 0.6,
                y: top_y,
                w: mute_size,
                h: mute_size,
            };
            draw_icon_button(pause_rect, false);
            draw_pause_icon(
                pause_rect.x + pause_rect.w * 0.5,
                pause_rect.y + pause_rect.h * 0.5,
                mute_size * 0.22,
            );
            ui.pause_btn = Some(pause_rect);

            draw_playing_hud(&vp, game);
        }
        GameState::Paused => {
            draw_playing_hud(&vp, game);
            draw_pause_overlay(&vp, &mut ui);
        }
        GameState::GameOver => {
            draw_game_over_overlay(&vp, game, &mut ui);
        }
    }

    ui
}

fn draw_side_speed_streaks(vp: &Viewport, game: &Game) {
    if vp.road_x <= 8.0 {
        return;
    }
    let speed_factor = ((game.speed - 380.0) / 500.0).clamp(0.0, 1.0);
    let alpha = 0.05 + speed_factor * 0.09;
    let streak_h = vp.vs(90.0 + speed_factor * 70.0);
    let spacing = vp.vs(175.0);
    let offset = vp.vs(game.scroll_offset * 0.72) % spacing;

    for i in -1..((vp.screen_h / spacing) as i32 + 2) {
        let y = i as f32 * spacing + offset;
        // Left margin ambient streak
        if vp.road_x > 26.0 {
            let x = vp.road_x * 0.5;
            draw_line(x, y, x, y + streak_h, 2.0, with_alpha(RED_GLOW, alpha));
        }
        // Right margin ambient streak
        let right_margin = vp.screen_w - (vp.road_x + vp.road_w);
        if right_margin > 26.0 {
            let x = vp.road_x + vp.road_w + right_margin * 0.5;
            draw_line(x, y + spacing * 0.45, x, y + spacing * 0.45 + streak_h, 2.0, with_alpha(BLUE_GLOW, alpha));
        }
    }
}

fn draw_road(vp: &Viewport, game: &Game) {
    let half_w = vp.road_w * 0.5;
    // Two subtly tinted asphalt highways.
    draw_rectangle(vp.road_x, 0.0, half_w, vp.screen_h, ROAD_LEFT_BG);
    draw_rectangle(vp.road_x + half_w, 0.0, half_w, vp.screen_h, ROAD_RIGHT_BG);

    // Subtle tap feedback wash per half.
    if game.side_flash[0] > 0.01 {
        draw_rectangle(
            vp.road_x,
            0.0,
            half_w,
            vp.screen_h,
            with_alpha(RED_MAIN, game.side_flash[0] * 0.09),
        );
    }
    if game.side_flash[1] > 0.01 {
        draw_rectangle(
            vp.road_x + half_w,
            0.0,
            half_w,
            vp.screen_h,
            with_alpha(BLUE_MAIN, game.side_flash[1] * 0.09),
        );
    }

    // Subtle lane shading strips for depth.
    draw_rectangle(
        vp.vx(LANE_W),
        0.0,
        vp.vs(LANE_W),
        vp.screen_h,
        Color::new(1.0, 1.0, 1.0, 0.018),
    );
    draw_rectangle(
        vp.vx(LANE_W * 3.0),
        0.0,
        vp.vs(LANE_W),
        vp.screen_h,
        Color::new(1.0, 1.0, 1.0, 0.018),
    );

    // Scrolling dashed inner lane dividers.
    let dash_len = 52.0;
    let dash_gap = 64.0;
    let period = dash_len + dash_gap;
    let offset = game.scroll_offset % period;
    let dash_w = vp.vs(5.0).max(2.0);
    let mut y = -period + offset;
    while y < ROAD_H + period {
        let sy = vp.vy(y);
        let sh = vp.vs(dash_len);
        draw_rectangle(
            vp.vx(LANE_W) - dash_w * 0.5,
            sy,
            dash_w,
            sh,
            with_alpha(RED_GLOW, 0.22),
        );
        draw_rectangle(
            vp.vx(LANE_W * 3.0) - dash_w * 0.5,
            sy,
            dash_w,
            sh,
            with_alpha(BLUE_GLOW, 0.22),
        );
        y += period;
    }

    // Center median divider — unmistakable split between Red & Blue roads.
    let mid_x = vp.vx(ROAD_W * 0.5);
    let curb_w = vp.vs(6.0).max(3.0);
    draw_rectangle(
        mid_x - curb_w * 1.15,
        0.0,
        curb_w * 2.3,
        vp.screen_h,
        Color::new(0.03, 0.04, 0.09, 0.85),
    );
    draw_rectangle(mid_x - curb_w, 0.0, curb_w * 0.5, vp.screen_h, with_alpha(RED_MAIN, 0.65));
    draw_rectangle(mid_x + curb_w * 0.5, 0.0, curb_w * 0.5, vp.screen_h, with_alpha(BLUE_MAIN, 0.65));

    // Subtle moving center reflectors.
    let mut ry = -period + (game.scroll_offset % period);
    while ry < ROAD_H + period {
        draw_rectangle(
            mid_x - vp.vs(1.5),
            vp.vy(ry),
            vp.vs(3.0).max(1.5),
            vp.vs(24.0),
            Color::new(1.0, 1.0, 1.0, 0.30),
        );
        ry += period;
    }

    // Outer road borders with soft side color glow.
    let edge_w = vp.vs(4.0).max(2.0);
    draw_rectangle(vp.road_x - edge_w, 0.0, edge_w, vp.screen_h, with_alpha(RED_MAIN, 0.55));
    draw_rectangle(vp.road_x + vp.road_w, 0.0, edge_w, vp.screen_h, with_alpha(BLUE_MAIN, 0.55));
}

fn draw_car_trail(vp: &Viewport, car: &Car) {
    let (_, _, glow) = side_colors(car.side);
    for p in &car.trail {
        let t = (p.age / p.max_age).clamp(0.0, 1.0);
        let alpha = (1.0 - t).powi(2) * 0.28;
        let offset = vp.vs(CAR_W * 0.30);
        let r = vp.vs(5.5 * (1.0 - t * 0.5));
        let px = vp.vx(p.x);
        let py = vp.vy(p.y);
        draw_circle(px - offset, py, r, with_alpha(glow, alpha));
        draw_circle(px + offset, py, r, with_alpha(glow, alpha));
    }
}

fn draw_item(vp: &Viewport, item: &RoadItem, time: f32) {
    let (main, dark, glow) = side_colors(item.side);
    let x = vp.vx(item.x);
    let y = vp.vy(item.y);

    if item.collected {
        let anim = item.collect_anim.clamp(0.0, 1.0);
        let r = vp.vs(CIRCLE_RADIUS * (1.0 + anim * 0.9));
        draw_circle_lines(x, y, r, vp.vs(5.0 * (1.0 - anim)).max(1.0), with_alpha(glow, 1.0 - anim));
        return;
    }

    match item.kind {
        ItemKind::Circle => {
            let pulse = (time * 5.0 + item.spin_phase).sin() * 0.06 + 1.0;
            let r = vp.vs(CIRCLE_RADIUS * pulse);

            // Soft outer aura.
            draw_circle(x, y, r * 1.48, with_alpha(glow, 0.14));
            draw_circle(x, y, r * 1.22, with_alpha(glow, 0.20));

            // Main bright glowing ring.
            draw_circle(x, y, r, main);
            draw_circle(x, y, r * 0.70, Color::new(0.06, 0.08, 0.15, 0.96));
            // Inner bright gem dot.
            draw_circle(x, y, r * 0.36, WHITE_SOFT);

            // Orbiting micro sparkles.
            let orbit_r = r * 1.24;
            for k in 0..2 {
                let a = item.spin_phase + k as f32 * std::f32::consts::PI;
                let sx = x + a.cos() * orbit_r;
                let sy = y + a.sin() * orbit_r;
                draw_circle(sx, sy, vp.vs(3.4).max(1.6), with_alpha(WHITE_SOFT, 0.85));
            }
        }
        ItemKind::Square => {
            let half = vp.vs(SQUARE_HALF);
            let corner = vp.vs(10.0);

            // Ground shadow.
            draw_rounded_rect(
                x - half,
                y - half + vp.vs(5.0),
                half * 2.0,
                half * 2.0,
                corner,
                Color::new(0.0, 0.0, 0.0, 0.38),
            );
            // Soft warning aura.
            draw_rounded_rect(
                x - half * 1.12,
                y - half * 1.12,
                half * 2.24,
                half * 2.24,
                corner * 1.15,
                with_alpha(main, 0.18),
            );
            // Solid outer colored armor block.
            draw_rounded_rect(x - half, y - half, half * 2.0, half * 2.0, corner, main);
            // Bottom bevel.
            draw_rounded_rect(
                x - half * 0.88,
                y - half * 0.82,
                half * 1.76,
                half * 1.72,
                corner * 0.8,
                dark,
            );
            // Dark recessed center plate.
            let inner = half * 0.68;
            draw_rounded_rect(
                x - inner,
                y - inner,
                inner * 2.0,
                inner * 2.0,
                corner * 0.5,
                Color::new(0.06, 0.08, 0.14, 0.96),
            );
            // Crisp inner hazard diamond (colorblind-friendly distinction).
            draw_rotated_rect(x, y, inner * 0.95, inner * 0.95, std::f32::consts::FRAC_PI_4, with_alpha(WHITE_SOFT, 0.92));
            draw_rotated_rect(x, y, inner * 0.48, inner * 0.48, std::f32::consts::FRAC_PI_4, main);
        }
    }
}

fn draw_car(vp: &Viewport, car: &Car, show_beams: bool) {
    let (main, dark, glow) = side_colors(car.side);
    let cx = vp.vx(car.x);
    let cy = vp.vy(car.y);
    let boost = 1.0 + car.pulse * 0.11;
    let w = vp.vs(CAR_W * boost);
    let h = vp.vs(CAR_H * boost);
    let a = car.angle;

    // Headlight cones cast forward onto the road.
    let beam_alpha = if show_beams { 0.16 } else { 0.09 };
    for side_sign in [-1.0f32, 1.0f32] {
        let bx = side_sign * w * 0.30;
        let p0 = rotate_pt(cx, cy, bx, -h * 0.44, a);
        let p1 = rotate_pt(cx, cy, bx - w * 0.32, -h * 1.55, a);
        let p2 = rotate_pt(cx, cy, bx + w * 0.32, -h * 1.55, a);
        draw_triangle(p0, p1, p2, with_alpha(WHITE_SOFT, beam_alpha));
    }

    // Contact shadow offset downward.
    draw_rotated_rect(
        cx + vp.vs(2.0),
        cy + vp.vs(8.0),
        w * 1.08,
        h * 1.02,
        a,
        Color::new(0.0, 0.0, 0.0, 0.42),
    );

    // Subtle body aura glow.
    draw_rotated_rect(cx, cy, w * 1.24, h * 1.12, a, with_alpha(glow, 0.14 + car.pulse * 0.25));

    // Four tires slightly protruding.
    let wheel_w = w * 0.22;
    let wheel_h = h * 0.24;
    let wheel_col = Color::new(0.05, 0.06, 0.09, 1.0);
    for (wx, wy) in [
        (-w * 0.50, -h * 0.27),
        (w * 0.50, -h * 0.27),
        (-w * 0.50, h * 0.28),
        (w * 0.50, h * 0.28),
    ] {
        let p = rotate_pt(cx, cy, wx, wy, a);
        draw_rotated_rect(p.x, p.y, wheel_w, wheel_h, a, wheel_col);
    }

    // Main outer chassis.
    draw_rotated_rect(cx, cy, w, h, a, dark);
    draw_rotated_rect(
        cx + (a.sin() * vp.vs(1.0)),
        cy - vp.vs(2.0),
        w * 0.96,
        h * 0.94,
        a,
        main,
    );

    // Aerodynamic rounded nose & tail caps.
    let nose = rotate_pt(cx, cy, 0.0, -h * 0.42, a);
    draw_circle(nose.x, nose.y, w * 0.46, main);
    let tail = rotate_pt(cx, cy, 0.0, h * 0.43, a);
    draw_circle(tail.x, tail.y, w * 0.42, dark);

    // Twin white racing stripes down the center.
    for sx_off in [-w * 0.11, w * 0.11] {
        let p = rotate_pt(cx, cy, sx_off, -h * 0.02, a);
        draw_rotated_rect(p.x, p.y, w * 0.09, h * 0.90, a, with_alpha(WHITE_SOFT, 0.92));
    }

    // Windshield (dark tinted glass with subtle bright edge).
    let ws = rotate_pt(cx, cy, 0.0, -h * 0.13, a);
    draw_rotated_rect(ws.x, ws.y, w * 0.72, h * 0.25, a, Color::new(0.08, 0.13, 0.24, 0.95));
    let glare = rotate_pt(cx, cy, -w * 0.14, -h * 0.16, a);
    draw_rotated_rect(glare.x, glare.y, w * 0.16, h * 0.15, a, Color::new(0.75, 0.90, 1.0, 0.28));

    // Roof panel.
    let roof = rotate_pt(cx, cy, 0.0, h * 0.09, a);
    draw_rotated_rect(roof.x, roof.y, w * 0.62, h * 0.24, a, main);
    for sx_off in [-w * 0.11, w * 0.11] {
        let rp = rotate_pt(cx, cy, sx_off, h * 0.09, a);
        draw_rotated_rect(rp.x, rp.y, w * 0.09, h * 0.24, a, with_alpha(WHITE_SOFT, 0.9));
    }

    // Rear window.
    let rw = rotate_pt(cx, cy, 0.0, h * 0.28, a);
    draw_rotated_rect(rw.x, rw.y, w * 0.58, h * 0.13, a, Color::new(0.08, 0.13, 0.24, 0.92));

    // Headlight lenses.
    for side_sign in [-1.0f32, 1.0f32] {
        let hl = rotate_pt(cx, cy, side_sign * w * 0.29, -h * 0.45, a);
        draw_circle(hl.x, hl.y, w * 0.10, WHITE_SOFT);
    }

    // Bright rear brake/tail lights.
    for side_sign in [-1.0f32, 1.0f32] {
        let tl = rotate_pt(cx, cy, side_sign * w * 0.29, h * 0.46, a);
        draw_circle(tl.x, tl.y, w * 0.085, Color::new(1.0, 0.25, 0.30, 1.0));
        draw_circle(tl.x, tl.y, w * 0.15, Color::new(1.0, 0.25, 0.30, 0.35));
    }
}

fn draw_playing_hud(vp: &Viewport, game: &Game) {
    // Giant crisp score centered at top.
    let score_text = game.score.to_string();
    let score_pop = if game.cars[0].pulse > game.cars[1].pulse {
        game.cars[0].pulse
    } else {
        game.cars[1].pulse
    };
    let font_size = vp.vs(84.0 + score_pop * 12.0).max(40.0);
    let y = vp.vy(96.0);
    draw_centered_text(&score_text, vp.vx(ROAD_W * 0.5), y + vp.vs(4.0), font_size, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_centered_text(&score_text, vp.vx(ROAD_W * 0.5), y, font_size, WHITE_SOFT);

    if game.best_score > 0 {
        let best_label = format!("BEST {}", game.best_score);
        let col = if game.new_best_this_run { GOLD } else { MUTED_TEXT };
        draw_centered_text(
            &best_label,
            vp.vx(ROAD_W * 0.5),
            vp.vy(136.0),
            vp.vs(21.0).max(12.0),
            col,
        );
    }

    // Minimal speed bar on top-left corner of road.
    let speed_norm = ((game.speed - 430.0) / (880.0 - 430.0)).clamp(0.0, 1.0);
    let bar_w = vp.vs(96.0);
    let bar_h = vp.vs(8.0);
    let bx = vp.road_x + vp.vs(18.0);
    let by = (vp.road_y + vp.vs(26.0)).max(22.0);
    draw_rounded_rect(bx, by, bar_w, bar_h, bar_h * 0.5, Color::new(1.0, 1.0, 1.0, 0.14));
    draw_rounded_rect(
        bx,
        by,
        bar_w * (0.12 + 0.88 * speed_norm),
        bar_h,
        bar_h * 0.5,
        if speed_norm > 0.72 { GOLD } else { BLUE_MAIN },
    );
    draw_text(
        "SPD",
        bx,
        by + bar_h + vp.vs(18.0),
        vp.vs(16.0).max(11.0),
        with_alpha(MUTED_TEXT, 0.8),
    );
}

fn draw_tap_hints(vp: &Viewport, alpha: f32) {
    let y = vp.vy(925.0);
    let font_size = vp.vs(22.0).max(13.0);
    draw_centered_text("TAP LEFT", vp.vx(ROAD_W * 0.25), y, font_size, with_alpha(RED_GLOW, alpha));
    draw_centered_text("TAP RIGHT", vp.vx(ROAD_W * 0.75), y, font_size, with_alpha(BLUE_GLOW, alpha));
}

fn draw_title_overlay(vp: &Viewport, game: &Game, ui: &mut UiRects) {
    // Soft scrim so title typography pops over the live road.
    draw_rectangle(0.0, 0.0, vp.screen_w, vp.screen_h, Color::new(0.03, 0.04, 0.09, 0.42));

    let cx = vp.vx(ROAD_W * 0.5);

    // Dual-color bold title.
    let title_sz = vp.vs(96.0).max(46.0);
    draw_centered_text("TWO", cx, vp.vy(245.0) + vp.vs(5.0), title_sz, Color::new(0.0, 0.0, 0.0, 0.45));
    draw_centered_text("TWO", cx, vp.vy(245.0), title_sz, RED_MAIN);

    draw_centered_text("CARS", cx, vp.vy(332.0) + vp.vs(5.0), title_sz, Color::new(0.0, 0.0, 0.0, 0.45));
    draw_centered_text("CARS", cx, vp.vy(332.0), title_sz, BLUE_MAIN);

    // Best score badge (if player has a score).
    if game.best_score > 0 {
        let badge_w = vp.vs(190.0);
        let badge_h = vp.vs(44.0);
        draw_rounded_rect(
            cx - badge_w * 0.5,
            vp.vy(382.0),
            badge_w,
            badge_h,
            badge_h * 0.5,
            Color::new(0.10, 0.13, 0.24, 0.90),
        );
        draw_centered_text(
            &format!("BEST  {}", game.best_score),
            cx,
            vp.vy(411.0),
            vp.vs(24.0).max(14.0),
            GOLD,
        );
    }

    // Visual legend card: Circle = Collect, Square = Dodge.
    let legend_y = vp.vy(482.0);
    let card_w = vp.vs(350.0);
    let card_h = vp.vs(76.0);
    draw_rounded_rect(cx - card_w * 0.5, legend_y - card_h * 0.5, card_w, card_h, vp.vs(20.0), CARD_BG);

    // Circle icon + label.
    let lx = cx - vp.vs(84.0);
    draw_circle(lx - vp.vs(48.0), legend_y, vp.vs(13.0), RED_MAIN);
    draw_circle(lx - vp.vs(48.0), legend_y, vp.vs(8.0), CARD_BG);
    draw_circle(lx - vp.vs(48.0), legend_y, vp.vs(4.0), WHITE_SOFT);
    draw_centered_text("COLLECT", lx + vp.vs(16.0), legend_y + vp.vs(7.0), vp.vs(20.0).max(12.0), WHITE_SOFT);

    // Square icon + label.
    let rx = cx + vp.vs(88.0);
    let sq = vp.vs(12.0);
    draw_rounded_rect(rx - vp.vs(54.0) - sq, legend_y - sq, sq * 2.0, sq * 2.0, vp.vs(5.0), BLUE_MAIN);
    draw_rounded_rect(rx - vp.vs(54.0) - sq * 0.58, legend_y - sq * 0.58, sq * 1.16, sq * 1.16, vp.vs(3.0), CARD_BG);
    draw_centered_text("DODGE", rx + vp.vs(6.0), legend_y + vp.vs(7.0), vp.vs(20.0).max(12.0), WHITE_SOFT);

    // Big vibrant Play button with gentle breathing pulse.
    let pulse = (game.time * 3.4).sin() * 0.03 + 1.0;
    let bw = vp.vs(260.0) * pulse;
    let bh = vp.vs(82.0) * pulse;
    let play_rect = HitRect {
        x: cx - bw * 0.5,
        y: vp.vy(592.0) - bh * 0.5,
        w: bw,
        h: bh,
    };
    draw_rounded_rect(
        play_rect.x,
        play_rect.y + vp.vs(6.0),
        play_rect.w,
        play_rect.h,
        play_rect.h * 0.5,
        Color::new(0.0, 0.0, 0.0, 0.40),
    );
    draw_rounded_rect(play_rect.x, play_rect.y, play_rect.w, play_rect.h, play_rect.h * 0.5, RED_MAIN);
    // Subtle glossy top highlight.
    draw_rounded_rect(
        play_rect.x + vp.vs(16.0),
        play_rect.y + vp.vs(6.0),
        play_rect.w - vp.vs(32.0),
        play_rect.h * 0.34,
        play_rect.h * 0.25,
        Color::new(1.0, 1.0, 1.0, 0.22),
    );
    draw_centered_text(
        "PLAY",
        cx,
        play_rect.y + play_rect.h * 0.62,
        vp.vs(38.0).max(20.0),
        WHITE_SOFT,
    );
    ui.play_btn = Some(play_rect);

    // Controls hint at bottom.
    draw_centered_text(
        "TAP LEFT / RIGHT   •   KEYS A / D",
        cx,
        vp.vy(938.0),
        vp.vs(18.0).max(11.0),
        with_alpha(MUTED_TEXT, 0.82),
    );
}

fn draw_pause_overlay(vp: &Viewport, ui: &mut UiRects) {
    draw_rectangle(0.0, 0.0, vp.screen_w, vp.screen_h, Color::new(0.02, 0.03, 0.08, 0.68));
    let cx = vp.vx(ROAD_W * 0.5);
    let card_w = vp.vs(360.0);
    let card_h = vp.vs(360.0);
    let card_y = vp.vy(ROAD_H * 0.5) - card_h * 0.5;

    draw_rounded_rect(cx - card_w * 0.5, card_y, card_w, card_h, vp.vs(28.0), CARD_BG);
    draw_centered_text("PAUSED", cx, card_y + vp.vs(68.0), vp.vs(44.0).max(24.0), WHITE_SOFT);

    let bw = vp.vs(250.0);
    let bh = vp.vs(64.0);

    let resume = HitRect { x: cx - bw * 0.5, y: card_y + vp.vs(108.0), w: bw, h: bh };
    draw_pill_button(resume, BLUE_MAIN, "RESUME", vp.vs(28.0).max(16.0));
    ui.resume_btn = Some(resume);

    let restart = HitRect { x: cx - bw * 0.5, y: card_y + vp.vs(188.0), w: bw, h: bh };
    draw_pill_button(restart, RED_MAIN, "RESTART", vp.vs(28.0).max(16.0));
    ui.restart_btn = Some(restart);

    let menu = HitRect { x: cx - bw * 0.5, y: card_y + vp.vs(268.0), w: bw, h: bh };
    draw_pill_button(menu, Color::new(0.18, 0.22, 0.36, 1.0), "MENU", vp.vs(26.0).max(15.0));
    ui.menu_btn = Some(menu);
}

fn draw_game_over_overlay(vp: &Viewport, game: &Game, ui: &mut UiRects) {
    let enter = (game.game_over_timer / 0.24).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - enter).powi(3);
    draw_rectangle(0.0, 0.0, vp.screen_w, vp.screen_h, Color::new(0.02, 0.03, 0.08, 0.65 * ease));

    let cx = vp.vx(ROAD_W * 0.5);
    let card_w = vp.vs(390.0);
    let card_h = vp.vs(440.0);
    let card_y = vp.vy(ROAD_H * 0.47) - card_h * 0.5 + vp.vs((1.0 - ease) * 40.0);

    draw_rounded_rect(cx - card_w * 0.5, card_y + vp.vs(10.0), card_w, card_h, vp.vs(30.0), Color::new(0.0, 0.0, 0.0, 0.45));
    draw_rounded_rect(cx - card_w * 0.5, card_y, card_w, card_h, vp.vs(30.0), CARD_BG);

    // Reason pill.
    let (reason_text, reason_col) = match game.loss_reason {
        Some(LossReason::HitSquare { side }) => ("CRASHED!", side_colors(side).0),
        Some(LossReason::MissedCircle { side }) => ("MISSED!", side_colors(side).0),
        None => ("GAME OVER", RED_MAIN),
    };
    let pill_w = vp.vs(178.0);
    let pill_h = vp.vs(38.0);
    draw_rounded_rect(
        cx - pill_w * 0.5,
        card_y + vp.vs(32.0),
        pill_w,
        pill_h,
        pill_h * 0.5,
        with_alpha(reason_col, 0.22),
    );
    draw_centered_text(reason_text, cx, card_y + vp.vs(59.0), vp.vs(22.0).max(13.0), reason_col);

    // Score section.
    draw_centered_text("SCORE", cx, card_y + vp.vs(106.0), vp.vs(20.0).max(12.0), MUTED_TEXT);
    draw_centered_text(
        &game.score.to_string(),
        cx,
        card_y + vp.vs(178.0),
        vp.vs(86.0).max(44.0),
        WHITE_SOFT,
    );

    // Best score badge.
    let best_text = if game.new_best_this_run {
        format!("NEW BEST  {}", game.best_score)
    } else {
        format!("BEST  {}", game.best_score)
    };
    let best_col = if game.new_best_this_run { GOLD } else { MUTED_TEXT };
    draw_centered_text(&best_text, cx, card_y + vp.vs(226.0), vp.vs(24.0).max(14.0), best_col);

    // Play again button.
    let bw = vp.vs(270.0);
    let bh = vp.vs(72.0);
    let restart = HitRect {
        x: cx - bw * 0.5,
        y: card_y + vp.vs(268.0),
        w: bw,
        h: bh,
    };
    draw_pill_button(restart, BLUE_MAIN, "PLAY AGAIN", vp.vs(30.0).max(17.0));
    ui.restart_btn = Some(restart);

    let menu = HitRect {
        x: cx - bw * 0.38,
        y: card_y + vp.vs(356.0),
        w: bw * 0.76,
        h: vp.vs(52.0),
    };
    draw_pill_button(menu, Color::new(0.18, 0.22, 0.36, 1.0), "MENU", vp.vs(23.0).max(13.0));
    ui.menu_btn = Some(menu);
}

fn draw_pill_button(rect: HitRect, color: Color, label: &str, font_size: f32) {
    draw_rounded_rect(rect.x, rect.y + 4.0, rect.w, rect.h, rect.h * 0.5, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_rounded_rect(rect.x, rect.y, rect.w, rect.h, rect.h * 0.5, color);
    draw_rounded_rect(
        rect.x + rect.h * 0.25,
        rect.y + rect.h * 0.09,
        rect.w - rect.h * 0.5,
        rect.h * 0.28,
        rect.h * 0.18,
        Color::new(1.0, 1.0, 1.0, 0.18),
    );
    draw_centered_text(label, rect.x + rect.w * 0.5, rect.y + rect.h * 0.62, font_size, WHITE_SOFT);
}

fn draw_icon_button(rect: HitRect, active: bool) {
    let bg = if active {
        Color::new(0.24, 0.29, 0.48, 0.90)
    } else {
        Color::new(0.08, 0.10, 0.19, 0.78)
    };
    draw_rounded_rect(rect.x, rect.y, rect.w, rect.h, rect.w * 0.30, bg);
}

fn draw_pause_icon(cx: f32, cy: f32, r: f32) {
    let bw = r * 0.48;
    let bh = r * 1.45;
    let gap = r * 0.42;
    draw_rounded_rect(cx - gap - bw * 0.5, cy - bh * 0.5, bw, bh, bw * 0.3, WHITE_SOFT);
    draw_rounded_rect(cx + gap - bw * 0.5, cy - bh * 0.5, bw, bh, bw * 0.3, WHITE_SOFT);
}

fn draw_speaker_icon(cx: f32, cy: f32, r: f32, muted: bool) {
    let col = if muted { MUTED_TEXT } else { WHITE_SOFT };
    // Speaker body.
    draw_rectangle(cx - r * 0.85, cy - r * 0.42, r * 0.55, r * 0.84, col);
    draw_triangle(
        vec2(cx - r * 0.35, cy - r * 0.42),
        vec2(cx + r * 0.25, cy - r * 0.90),
        vec2(cx + r * 0.25, cy + r * 0.90),
        col,
    );
    draw_triangle(
        vec2(cx - r * 0.35, cy - r * 0.42),
        vec2(cx + r * 0.25, cy + r * 0.90),
        vec2(cx - r * 0.35, cy + r * 0.42),
        col,
    );

    if muted {
        let s = r * 0.52;
        draw_line(cx + r * 0.42, cy - s, cx + r * 1.15, cy + s, 2.6, RED_MAIN);
        draw_line(cx + r * 1.15, cy - s, cx + r * 0.42, cy + s, 2.6, RED_MAIN);
    } else {
        draw_line(cx + r * 0.58, cy - r * 0.46, cx + r * 0.72, cy, 2.2, col);
        draw_line(cx + r * 0.72, cy, cx + r * 0.58, cy + r * 0.46, 2.2, col);
        draw_line(cx + r * 0.95, cy - r * 0.78, cx + r * 1.16, cy, 2.2, with_alpha(col, 0.75));
        draw_line(cx + r * 1.16, cy, cx + r * 0.95, cy + r * 0.78, 2.2, with_alpha(col, 0.75));
    }
}

fn draw_centered_text(text: &str, cx: f32, baseline_y: f32, font_size: f32, color: Color) {
    let dims = measure_text(text, None, font_size.round() as u16, 1.0);
    draw_text(
        text,
        cx - dims.width * 0.5,
        baseline_y,
        font_size,
        color,
    );
}

fn draw_vertical_gradient(x: f32, y: f32, w: f32, h: f32, top: Color, bot: Color) {
    let steps = 20;
    let sh = h / steps as f32 + 1.0;
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let c = Color::new(
            top.r + (bot.r - top.r) * t,
            top.g + (bot.g - top.g) * t,
            top.b + (bot.b - top.b) * t,
            1.0,
        );
        draw_rectangle(x, y + i as f32 * (h / steps as f32), w, sh, c);
    }
}

fn draw_rounded_rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    if r <= 0.5 {
        draw_rectangle(x, y, w, h, color);
        return;
    }
    draw_rectangle(x + r, y, w - 2.0 * r, h, color);
    draw_rectangle(x, y + r, w, h - 2.0 * r, color);
    draw_circle(x + r, y + r, r, color);
    draw_circle(x + w - r, y + r, r, color);
    draw_circle(x + r, y + h - r, r, color);
    draw_circle(x + w - r, y + h - r, r, color);
}

fn rotate_pt(cx: f32, cy: f32, lx: f32, ly: f32, angle: f32) -> Vec2 {
    let s = angle.sin();
    let c = angle.cos();
    vec2(cx + lx * c - ly * s, cy + lx * s + ly * c)
}

fn draw_rotated_rect(cx: f32, cy: f32, w: f32, h: f32, angle: f32, color: Color) {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let p0 = rotate_pt(cx, cy, -hw, -hh, angle);
    let p1 = rotate_pt(cx, cy, hw, -hh, angle);
    let p2 = rotate_pt(cx, cy, hw, hh, angle);
    let p3 = rotate_pt(cx, cy, -hw, hh, angle);
    draw_triangle(p0, p1, p2, color);
    draw_triangle(p0, p2, p3, color);
}
