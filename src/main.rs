mod clock;
mod comparison;
mod double_pendulum;
mod grid;
mod pendulum;
mod system;

use comparison::ComparisonSystem;
use raylib::prelude::*;
use system::{PendulumSystem, PhaseDiagramSystem};

const WIDTH: i32 = 800;
const HEIGHT: i32 = 600;

fn main() {
    let (mut rl, th) = raylib::init()
        .size(WIDTH, HEIGHT)
        .title("Pendulum")
        .resizable()
        .msaa_4x()
        .vsync()
        .build();
    rl.set_target_fps(120);
    rl.set_window_min_size(760, 400);

    let width = rl.get_screen_width() as f32;
    let height = rl.get_screen_height() as f32;
    let mut pendulum_system = PendulumSystem::new(15.0, width, height);
    let mut phase_diagram_system = PhaseDiagramSystem::new(width, height);
    let mut comparison_system = ComparisonSystem::new();
    let mut show_comparison = false;

    while !rl.window_should_close() {
        let dt = rl.get_frame_time();
        if rl.is_key_pressed(KeyboardKey::KEY_TAB) {
            show_comparison = !show_comparison;
        }
        let key = rl.get_key_pressed();
        if show_comparison {
            comparison_system.handle_input(&rl, dt);
            comparison_system.update(dt);
        } else {
            pendulum_system.update(dt, key);
            phase_diagram_system.update(&pendulum_system, key);
        }

        let width = rl.get_screen_width();
        let height = rl.get_screen_height();
        let fps = rl.get_fps();

        rl.draw(&th, |mut d| {
            d.clear_background(Color::RAYWHITE);
            if show_comparison {
                comparison_system.draw(&mut d, width, height, fps);
            } else {
                pendulum_system.draw(&mut d);
                phase_diagram_system.draw(&mut d);
                d.draw_text(
                    "Tab: double pendulum comparison",
                    18,
                    18,
                    18,
                    Color::DARKGRAY,
                );
            }
        });
    }
}
