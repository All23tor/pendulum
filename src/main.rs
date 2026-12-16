mod clock;
mod double_pendulum;
mod grid;
mod pendulum;
mod system;

use raylib::prelude::*;
use system::{PendulumSystem, PhaseDiagramSystem};

const WIDTH: i32 = 800;
const HEIGHT: i32 = 600;

fn main() {
    let (mut rl, th) = raylib::init().size(WIDTH, HEIGHT).build();

    let mut pendulum_system = PendulumSystem::new(15.0, WIDTH as f32, HEIGHT as f32);
    let mut phase_diagram_system = PhaseDiagramSystem::new(WIDTH as f32, HEIGHT as f32);

    while !rl.window_should_close() {
        let dt = rl.get_frame_time();
        let key = rl.get_key_pressed();
        pendulum_system.update(dt, key);
        phase_diagram_system.update(&pendulum_system, key);

        rl.draw(&th, |mut d| {
            d.clear_background(Color::RAYWHITE);
            pendulum_system.draw(&mut d);
            phase_diagram_system.draw(&mut d);
        });
    }
}
