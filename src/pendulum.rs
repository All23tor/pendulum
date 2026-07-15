pub mod phase_diagram;

use raylib::color::Color;
use raylib::consts::KeyboardKey;
use raylib::drawing::RaylibDraw;
use raylib::math::Vector2;
use std::f32::consts::PI;

const GRAVITY: f32 = 9.8;

pub struct Pendulum {
  radius: f32,
  angle: f32,
  angular_velocity: f32,
  damping: f32,
}

impl Pendulum {
  pub fn new(radius: f32) -> Self {
    Self {
      radius,
      angle: 0.0,
      angular_velocity: 0.0,
      damping: 0.0,
    }
  }

  pub fn handle_input(&mut self, key: KeyboardKey) {
    match key {
      KeyboardKey::KEY_S => self.angle -= 0.1,
      KeyboardKey::KEY_W => self.angle += 0.1,
      KeyboardKey::KEY_A => self.angular_velocity -= 0.1,
      KeyboardKey::KEY_D => self.angular_velocity += 0.1,
      KeyboardKey::KEY_Q => self.damping -= 0.1,
      KeyboardKey::KEY_E => self.damping += 0.1,
      KeyboardKey::KEY_R => *self = Self::new(self.radius),
      _ => {}
    };
  }

  pub fn update(&mut self, dt: f32) {
    let angular_acceleration =
      -GRAVITY / self.radius * self.angle.sin() - self.damping * self.angular_velocity;

    self.angular_velocity += angular_acceleration * dt;
    self.angle += self.angular_velocity * dt;
  }

  pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
    let origin = Vector2::zero();
    let position = Vector2::new(1.0, 0.0).rotate(PI / 2.0 - self.angle) * self.radius;
    d.draw_line_v(origin, position, Color::BLACK);
    d.draw_circle_v(position, 0.5, Color::BLACK);
  }
}
