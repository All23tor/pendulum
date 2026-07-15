mod pendulum;
mod phase_diagram;
use pendulum::Pendulum;
use phase_diagram::PhaseDiagram;
use raylib::prelude::*;

const WIDTH: i32 = 800;
const HEIGHT: i32 = 600;

fn main() {
  let (mut rl, th) = raylib::init().size(WIDTH, HEIGHT).build();

  let mut pendulum = Pendulum::new(15.0);
  let pendulum_camera = Camera2D {
    offset: Vector2::new(WIDTH as f32, HEIGHT as f32) * 0.5,
    target: Vector2::zero(),
    rotation: 0.0,
    zoom: 10.0,
  };

  let mut phase_diagram = PhaseDiagram::new();
  let phase_diagram_camera = Camera2D {
    offset: Vector2::new(WIDTH as f32, HEIGHT as f32) * Vector2::new(0.1, 0.9),
    target: Vector2::zero(),
    rotation: 0.0,
    zoom: 10.0,
  };

  while !rl.window_should_close() {
    let dt = rl.get_frame_time();
    pendulum.update(dt);
    phase_diagram.update(&pendulum);

    if let Some(key) = rl.get_key_pressed() {
      pendulum.handle_input(key);
      phase_diagram.handle_input(key);
    }

    rl.draw(&th, |mut d| {
      d.clear_background(Color::RAYWHITE);

      d.draw_mode2D(pendulum_camera, |mut mode2d| {
        pendulum.draw(&mut mode2d);
      });

      d.draw_mode2D(phase_diagram_camera, |mut mode2d| {
        phase_diagram.draw(&mut mode2d);
      });
    });
  }
}
