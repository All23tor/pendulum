mod pendulum;
use pendulum::Pendulum;
use raylib::prelude::*;

const WIDTH: i32 = 800;
const HEIGHT: i32 = 600;

fn main() {
  let (mut rl, th) = raylib::init().size(WIDTH, HEIGHT).build();
  let mut pendulum = Pendulum::new(10.0);
  pendulum.angle = 1.0;

  let camera = Camera2D {
    offset: Vector2::new(WIDTH as f32, HEIGHT as f32) * 0.5,
    target: Vector2::zero(),
    rotation: 0.0,
    zoom: 10.0,
  };

  while !rl.window_should_close() {
    let dt = rl.get_frame_time();
    pendulum.update(dt);

    rl.draw(&th, |mut d| {
      d.clear_background(Color::RAYWHITE);
      d.draw_mode2D(camera, |mut mode2d| {
        pendulum.draw(&mut mode2d);
      });
    });
  }
}
