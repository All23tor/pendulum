use raylib::prelude::*;

const WIDTH: i32 = 800;
const HEIGHT: i32 = 600;

fn main() {
  let (mut rl, th) = raylib::init().size(WIDTH, HEIGHT).build();
  while !rl.window_should_close() {
    rl.draw(&th, |mut d| {
      d.clear_background(Color::RAYWHITE);
      let text = "Hello, World!";
      let font_size = 20;
      let x = (WIDTH - d.measure_text(text, font_size)) / 2;
      let y = HEIGHT / 2;
      d.draw_text(text, x, y, font_size, Color::BLACK);
    });
  }
}
