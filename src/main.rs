#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod scores;

use eframe::egui;
use scores::Player;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REFRESH_SECS: u64 = 60;
// The THRU column is cut off in anything much narrower.
const MIN_WIDTH: f32 = 320.0;

// Masters green palette
const MASTERS_GREEN: egui::Color32 = egui::Color32::from_rgb(0, 98, 65);
const DARK_GREEN: egui::Color32 = egui::Color32::from_rgb(0, 70, 46);
const GOLD: egui::Color32 = egui::Color32::from_rgb(198, 163, 68);
const TEXT_WHITE: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const TEXT_DIM: egui::Color32 = egui::Color32::from_rgb(180, 200, 180);
const GREEN: egui::Color32 = egui::Color32::from_rgb(130, 200, 130);
const RED: egui::Color32 = egui::Color32::from_rgb(220, 80, 80);
const ROW_ALT: egui::Color32 = egui::Color32::from_rgb(0, 82, 54);

fn score_color(s: &str) -> egui::Color32 {
    let trimmed = s.trim();
    if trimmed.starts_with('-') {
        RED // under par, as on the Masters scoreboards
    } else if trimmed == "E" || trimmed == "0" {
        TEXT_DIM
    } else if trimmed.starts_with('+') || trimmed.parse::<i32>().is_ok_and(|n| n > 0) {
        GREEN // over par
    } else {
        TEXT_WHITE
    }
}

#[derive(Clone, Default)]
struct FetchState {
    players: Vec<Player>,
    error: Option<String>,
    last_refresh: Option<Instant>,
}

impl FetchState {
    /// A failed download keeps the scores on screen, and their age.
    fn apply(&mut self, result: Result<Vec<Player>, String>) {
        match result {
            Ok(players) => {
                self.players = players;
                self.error = None;
                self.last_refresh = Some(Instant::now());
            }
            Err(e) => self.error = Some(e),
        }
    }
}

fn fetch_scores(state: &Arc<Mutex<FetchState>>, year: u64) {
    let state = Arc::clone(state);
    std::thread::spawn(move || {
        let result = scores::fetch(year);
        state.lock().unwrap().apply(result);
    });
}

struct MastersApp {
    year: u64,
    state: Arc<Mutex<FetchState>>,
    last_fetch: Instant,
}

impl MastersApp {
    fn new(cc: &eframe::CreationContext<'_>, year: u64) -> Self {
        // Style setup
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals.window_fill = DARK_GREEN;
        style.visuals.panel_fill = DARK_GREEN;
        style.visuals.override_text_color = Some(TEXT_WHITE);
        cc.egui_ctx.set_style(style);

        let state = Arc::new(Mutex::new(FetchState::default()));
        fetch_scores(&state, year);

        Self {
            year,
            state,
            last_fetch: Instant::now(),
        }
    }
}

impl eframe::App for MastersApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Auto-refresh every 60 seconds
        if self.last_fetch.elapsed() >= Duration::from_secs(REFRESH_SECS) {
            fetch_scores(&self.state, self.year);
            self.last_fetch = Instant::now();
        }

        // Request repaint every second to keep UI responsive
        ctx.request_repaint_after(Duration::from_secs(1));

        self.draw(ctx);
    }
}

impl MastersApp {
    fn draw(&self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(DARK_GREEN).inner_margin(0.0))
            .show(ctx, |ui| {
                // Title bar area
                let full_w = ui.available_width();
                let title_rect = ui.allocate_space(egui::vec2(full_w, 36.0)).1;
                ui.painter().rect_filled(title_rect, 0.0, MASTERS_GREEN);
                ui.painter().text(
                    title_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "THE MASTERS",
                    egui::FontId::proportional(18.0),
                    GOLD,
                );

                // Last refresh indicator in left side of title bar
                {
                    let st = self.state.lock().unwrap();
                    if let Some(last) = st.last_refresh {
                        let elapsed = last.elapsed().as_secs();
                        ui.painter().text(
                            egui::pos2(title_rect.left() + 6.0, title_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("{}s ago", elapsed),
                            egui::FontId::proportional(10.0),
                            TEXT_DIM,
                        );
                    }
                }

                // Split title bar into drag zone (left) and close button (right)
                let close_size = 36.0;
                let close_rect = egui::Rect::from_min_size(
                    egui::pos2(title_rect.right() - close_size, title_rect.top()),
                    egui::vec2(close_size, 36.0),
                );
                let drag_rect = egui::Rect::from_min_max(
                    title_rect.left_top(),
                    egui::pos2(title_rect.right() - close_size, title_rect.bottom()),
                );

                // Close button — painted as "X" lines
                let close_resp = ui.allocate_rect(close_rect, egui::Sense::click());
                let close_color = if close_resp.hovered() { RED } else { TEXT_DIM };
                let cc = close_rect.center();
                let s = 6.0; // half-size of X
                let stroke = egui::Stroke::new(2.0_f32, close_color);
                ui.painter().line_segment(
                    [
                        egui::pos2(cc.x - s, cc.y - s),
                        egui::pos2(cc.x + s, cc.y + s),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        egui::pos2(cc.x + s, cc.y - s),
                        egui::pos2(cc.x - s, cc.y + s),
                    ],
                    stroke,
                );
                if close_resp.clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }

                // Drag zone — delegate to OS
                let title_resp = ui.allocate_rect(drag_rect, egui::Sense::drag());
                if title_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                // Column positions (shared between header and rows)
                let w = ui.available_width();
                let left = ui.cursor().left() + 4.0;
                let col_pos_x = left;
                let col_name_x = col_pos_x + 34.0;
                let col_par_x = col_name_x + (w * 0.38);
                let col_today_x = col_par_x + 52.0;
                let col_thru_x = col_today_x + 52.0;

                // Leaderboard header
                ui.add_space(2.0);
                {
                    let (_, rect) = ui.allocate_space(egui::vec2(w, 20.0));
                    let y = rect.center().y;
                    let hfont = egui::FontId::proportional(14.0);
                    ui.painter().text(
                        egui::pos2(col_pos_x, y),
                        egui::Align2::LEFT_CENTER,
                        "POS",
                        hfont.clone(),
                        GOLD,
                    );
                    ui.painter().text(
                        egui::pos2(col_name_x, y),
                        egui::Align2::LEFT_CENTER,
                        "PLAYER",
                        hfont.clone(),
                        GOLD,
                    );
                    ui.painter().text(
                        egui::pos2(col_par_x + 26.0, y),
                        egui::Align2::CENTER_CENTER,
                        "PAR",
                        hfont.clone(),
                        GOLD,
                    );
                    ui.painter().text(
                        egui::pos2(col_today_x + 26.0, y),
                        egui::Align2::CENTER_CENTER,
                        "TODAY",
                        hfont.clone(),
                        GOLD,
                    );
                    ui.painter().text(
                        egui::pos2(col_thru_x + 26.0, y),
                        egui::Align2::CENTER_CENTER,
                        "THRU",
                        hfont.clone(),
                        GOLD,
                    );
                }

                ui.painter().hline(
                    ui.cursor().x_range(),
                    ui.cursor().top(),
                    egui::Stroke::new(1.0_f32, GOLD),
                );
                ui.add_space(2.0);

                // Player rows
                let state = self.state.lock().unwrap().clone();

                let message = match &state.error {
                    None if state.last_refresh.is_none() => Some("Loading scores..."),
                    error => error.as_deref(),
                };
                if let Some(message) = message {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(message).size(14.0));
                    });
                    ui.add_space(10.0);
                }

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let font = egui::FontId::proportional(15.0);
                    let row_h = 26.0;

                    for (i, player) in state.players.iter().enumerate() {
                        let bg = if i % 2 == 0 { DARK_GREEN } else { ROW_ALT };
                        let (_, rect) = ui.allocate_space(egui::vec2(w, row_h));
                        ui.painter().rect_filled(rect, 0.0, bg);
                        let y = rect.center().y;

                        // Position
                        ui.painter().text(
                            egui::pos2(col_pos_x, y),
                            egui::Align2::LEFT_CENTER,
                            player.pos(),
                            font.clone(),
                            TEXT_WHITE,
                        );

                        // Name (truncate to fit)
                        let mut name = egui::text::LayoutJob::simple_singleline(
                            player.name(),
                            font.clone(),
                            TEXT_WHITE,
                        );
                        name.wrap = egui::text::TextWrapping::truncate_at_width(
                            col_par_x - col_name_x - 4.0,
                        );
                        let name = ui.fonts(|f| f.layout_job(name));
                        ui.painter().galley(
                            egui::pos2(col_name_x, y - name.size().y / 2.0),
                            name,
                            TEXT_WHITE,
                        );

                        // To par
                        let par_str = player.to_par();
                        ui.painter().text(
                            egui::pos2(col_par_x + 26.0, y),
                            egui::Align2::CENTER_CENTER,
                            &par_str,
                            font.clone(),
                            score_color(&par_str),
                        );

                        // Today
                        let today_str = player.today();
                        ui.painter().text(
                            egui::pos2(col_today_x + 26.0, y),
                            egui::Align2::CENTER_CENTER,
                            &today_str,
                            font.clone(),
                            score_color(&today_str),
                        );

                        // Thru
                        ui.painter().text(
                            egui::pos2(col_thru_x + 26.0, y),
                            egui::Align2::CENTER_CENTER,
                            player.thru(),
                            font.clone(),
                            TEXT_DIM,
                        );
                    }
                });

                // Bottom resize handle
                let max = ui.max_rect();
                let handle_rect = egui::Rect::from_min_max(
                    egui::pos2(max.left(), max.bottom() - 6.0),
                    max.right_bottom(),
                );
                let handle_resp = ui.allocate_rect(handle_rect, egui::Sense::drag());

                // Draw grip dots
                let grip_color = if handle_resp.hovered() || handle_resp.dragged() {
                    GOLD
                } else {
                    TEXT_DIM
                };
                let cy = handle_rect.center().y;
                let cx = handle_rect.center().x;
                for dx in [-8.0, 0.0, 8.0] {
                    ui.painter()
                        .circle_filled(egui::pos2(cx + dx, cy), 1.5, grip_color);
                }

                // Change cursor on hover
                if handle_resp.hovered() || handle_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }

                if handle_resp.dragged() {
                    let delta_y = handle_resp.drag_delta().y;
                    if let Some(inner) = ctx.input(|i| i.viewport().inner_rect) {
                        let new_h = (inner.height() + delta_y).max(200.0);
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                            inner.width(),
                            new_h,
                        )));
                    }
                }
            });
    }
}

fn make_golf_flag_icon() -> egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];

    let set = |rgba: &mut Vec<u8>, x: usize, y: usize, r: u8, g: u8, b: u8, a: u8| {
        if x < S && y < S {
            let i = (y * S + x) * 4;
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = a;
        }
    };

    // Fill with Masters green background (rounded circle)
    let center = S as f32 / 2.0;
    let radius = center - 1.0;
    for y in 0..S {
        for x in 0..S {
            let dx = x as f32 - center + 0.5;
            let dy = y as f32 - center + 0.5;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= radius {
                // Slight edge softening
                let alpha = if dist > radius - 1.5 {
                    ((radius - dist) / 1.5 * 255.0) as u8
                } else {
                    255
                };
                set(&mut rgba, x, y, 0, 98, 65, alpha);
            }
        }
    }

    // Flagpole — white vertical line, x=22, from y=10 to y=54
    let pole_x = 22;
    for y in 10..55 {
        for dx in 0..2 {
            set(&mut rgba, pole_x + dx, y, 240, 240, 240, 255);
        }
    }

    // Flag — red triangle, from pole top-right, pointing right
    // Top of flag at y=10, bottom at y=28, tip extends to x=48
    let flag_top = 10.0f32;
    let flag_bottom = 28.0f32;
    let flag_left = (pole_x + 2) as f32;
    let flag_tip_x = 48.0f32;
    let flag_mid_y = (flag_top + flag_bottom) / 2.0;

    for y in (flag_top as usize)..=(flag_bottom as usize) {
        let dy = (y as f32 - flag_mid_y).abs();
        let half_h = (flag_bottom - flag_top) / 2.0;
        let frac = 1.0 - dy / half_h; // 0 at edges, 1 at middle
        let row_right = flag_left + (flag_tip_x - flag_left) * frac;
        for x in (flag_left as usize)..=(row_right as usize) {
            // Gradient: deeper red at pole, brighter at tip
            let t = (x as f32 - flag_left) / (flag_tip_x - flag_left);
            let r = (200.0 + 40.0 * t) as u8;
            let g = (40.0 + 20.0 * t) as u8;
            let b = (40.0 + 15.0 * t) as u8;
            set(&mut rgba, x, y, r, g, b, 255);
        }
    }

    // Ball — small white circle at base of pole
    let ball_cx = 30.0f32;
    let ball_cy = 50.0f32;
    let ball_r = 5.0f32;
    for y in 0..S {
        for x in 0..S {
            let dx = x as f32 - ball_cx + 0.5;
            let dy = y as f32 - ball_cy + 0.5;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= ball_r {
                let alpha = if dist > ball_r - 1.0 {
                    ((ball_r - dist) / 1.0 * 255.0) as u8
                } else {
                    255
                };
                // Slight shading for depth
                let shade = (240.0 - 20.0 * (dist / ball_r)) as u8;
                set(&mut rgba, x, y, shade, shade, shade, alpha);
            }
        }
    }

    egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}

fn main() -> eframe::Result<()> {
    let year = match std::env::args().nth(1).map(|arg| arg.parse()) {
        None => scores::current_year(),
        Some(Ok(year)) => year,
        Some(Err(_)) => {
            eprintln!("usage: masters-overlay [year]");
            std::process::exit(2);
        }
    };

    let (screen_w, screen_h) = get_screen_size().unwrap_or((1920.0, 1080.0));
    let width_divisor = if cfg!(target_os = "macos") { 4.0 } else { 8.0 };
    let win_width = (screen_w / width_divisor).max(MIN_WIDTH);
    let win_height = screen_h * 0.85;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([win_width, win_height])
            .with_position([screen_w - win_width - 8.0, 40.0])
            .with_always_on_top()
            .with_decorations(false)
            .with_transparent(false)
            .with_resizable(true)
            .with_icon(make_golf_flag_icon()),
        ..Default::default()
    };

    eframe::run_native(
        &format!("Masters {year}"),
        options,
        Box::new(|cc| Ok(Box::new(MastersApp::new(cc, year)))),
    )
}

#[cfg(target_os = "windows")]
fn get_screen_size() -> Option<(f32, f32)> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; \"$($s.Width) $($s.Height)\"",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.len() == 2 {
        Some((parts[0].parse().ok()?, parts[1].parse().ok()?))
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
fn get_screen_size() -> Option<(f32, f32)> {
    let size = core_graphics::display::CGDisplay::main().bounds().size;
    Some((size.width as f32, size.height as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws one frame without a window and returns each piece of text with where it landed.
    fn draw(state: FetchState, width: f32) -> Vec<(String, egui::Rect)> {
        let app = MastersApp {
            year: 2026,
            state: Arc::new(Mutex::new(state)),
            last_fetch: Instant::now(),
        };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 400.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let output = egui::Context::default().run(input, |ctx| app.draw(ctx));
        let shapes = output.shapes.into_iter().map(|clipped| clipped.shape);
        shapes
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_owned(), t.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect()
    }

    fn players(json: &str) -> FetchState {
        FetchState {
            players: serde_json::from_str(json).unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn a_failed_refresh_keeps_the_old_scores_and_their_age() {
        let mut state = FetchState::default();
        state.apply(Ok(players(r#"[{"display_name2": "Lind"}]"#).players));
        let refreshed = state.last_refresh;
        assert!(refreshed.is_some());

        state.apply(Err("No connection".into()));
        assert_eq!(state.players.len(), 1);
        assert_eq!(state.last_refresh, refreshed);
        assert_eq!(state.error.as_deref(), Some("No connection"));

        state.apply(Ok(Vec::new()));
        assert_eq!(state.error, None);
    }

    #[test]
    fn the_window_is_never_blank() {
        let shows = |state, wanted: &str| {
            let texts = draw(state, MIN_WIDTH);
            assert!(texts.iter().any(|(text, _)| text == wanted), "{wanted}");
        };
        shows(FetchState::default(), "Loading scores...");

        let failed = || Some("No scores".to_string());
        shows(
            FetchState {
                error: failed(),
                ..Default::default()
            },
            "No scores",
        );
        // Scores that were already on screen stay there.
        let stale = || FetchState {
            error: failed(),
            ..players(r#"[{"display_name2": "Lind"}]"#)
        };
        shows(stale(), "No scores");
        shows(stale(), "Lind");
    }

    #[test]
    fn every_column_fits_in_the_narrowest_window() {
        let row = r#"[{"display_name2": "Lind", "topar": "-9", "today": "-4", "thru": "12"}]"#;
        let texts = draw(players(row), MIN_WIDTH);
        for (text, area) in &texts {
            assert!(area.right() <= MIN_WIDTH, "{text} is cut off");
        }
        assert!(texts.iter().any(|(text, _)| text == "THRU"));
    }

    #[test]
    fn long_names_stop_before_the_next_column() {
        let long = r#"[{"display_name2": "Fernández-Ibáñez-Åkesson, Ø.", "topar": "-9"}]"#;
        for width in 200..400 {
            let texts = draw(players(long), width as f32);
            let find = |s: &str| texts.iter().find(|(t, _)| t.starts_with(s)).unwrap().1;
            let (name, score) = (find("Fern"), find("-9"));
            assert!(name.right() < score.left(), "overlap at width {width}");
        }
    }

    #[test]
    fn scores_are_green_under_par_and_red_over_par() {
        assert_eq!(score_color("-5"), RED);
        assert_eq!(score_color("+3"), GREEN);
        assert_eq!(score_color("3"), GREEN);
        assert_eq!(score_color("E"), TEXT_DIM);
        assert_eq!(score_color("0"), TEXT_DIM);
        assert_eq!(score_color(""), TEXT_WHITE);
    }
}
