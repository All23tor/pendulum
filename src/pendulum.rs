use raylib::color::Color;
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
    pub fn new(radius: f32, angle: f32, angular_velocity: f32, damping: f32) -> Self {
        Self {
            radius,
            angle,
            angular_velocity,
            damping,
        }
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

pub struct PhaseDiagram {
    points: Vec<Vector2>,
}

impl PhaseDiagram {
    pub fn new() -> Self {
        Self { points: Vec::new() }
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
