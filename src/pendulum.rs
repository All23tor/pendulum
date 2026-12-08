use raylib::color::Color;
use raylib::drawing::RaylibDraw;
use raylib::math::Vector2;
use std::f32::consts::PI;

const GRAVITY: f32 = 9.8;

pub struct Pendulum {
    pub radius: f32,
    pub angle: f32,
    pub angular_velocity: f32,
    pub damping: f32,
}

impl Pendulum {
    pub fn update_euler(&mut self, dt: f32) {
        let angular_acceleration =
            -GRAVITY / self.radius * self.angle.sin() - self.damping * self.angular_velocity;

        self.angle += self.angular_velocity * dt;
        self.angular_velocity += angular_acceleration * dt;
    }

    pub fn update_euler_cromer(&mut self, dt: f32) {
        let angular_acceleration =
            -GRAVITY / self.radius * self.angle.sin() - self.damping * self.angular_velocity;

        self.angular_velocity += angular_acceleration * dt;
        self.angle += self.angular_velocity * dt;
    }

    pub fn update_rk4(&mut self, dt: f32) {
        let acceleration = |angle: f32, angular_velocity: f32| {
            -GRAVITY / self.radius * angle.sin() - self.damping * angular_velocity
        };

        let k1_angle = self.angular_velocity;
        let k1_velocity = acceleration(self.angle, self.angular_velocity);

        let k2_angle = self.angular_velocity + 0.5 * dt * k1_velocity;
        let k2_velocity = acceleration(
            self.angle + 0.5 * dt * k1_angle,
            self.angular_velocity + 0.5 * dt * k1_velocity,
        );

        let k3_angle = self.angular_velocity + 0.5 * dt * k2_velocity;
        let k3_velocity = acceleration(
            self.angle + 0.5 * dt * k2_angle,
            self.angular_velocity + 0.5 * dt * k2_velocity,
        );

        let k4_angle = self.angular_velocity + dt * k3_velocity;
        let k4_velocity = acceleration(
            self.angle + dt * k3_angle,
            self.angular_velocity + dt * k3_velocity,
        );

        self.angle += dt / 6.0 * (k1_angle + 2.0 * k2_angle + 2.0 * k3_angle + k4_angle);
        self.angular_velocity +=
            dt / 6.0 * (k1_velocity + 2.0 * k2_velocity + 2.0 * k3_velocity + k4_velocity);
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
            d.draw_circle_v(point, 0.15, Color::BLUE);
        }
    }
}
