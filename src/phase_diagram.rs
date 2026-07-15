use crate::pendulum::Pendulum;
use raylib::color::Color;
use raylib::consts::KeyboardKey;
use raylib::drawing::RaylibDraw;
use raylib::math::Vector2;

pub struct PhaseDiagram {
  points: Vec<Vector2>,
}

impl PhaseDiagram {
  pub fn new() -> Self {
    Self { points: Vec::new() }
  }

  pub fn handle_input(&mut self, key: KeyboardKey) {
    if key == KeyboardKey::KEY_R {
      self.points.clear();
    }
  }

  pub fn update(&mut self, pendulum: &Pendulum) {
    let point = Vector2::new(pendulum.angle, -pendulum.angular_velocity);
    self.points.push(point);
  }

  pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
    for &point in &self.points {
      d.draw_circle_v(point, 0.25, Color::BLUE);
    }
  }
}
