#[cfg(feature = "gui")]
use raylib::color::Color;
#[cfg(feature = "gui")]
use raylib::drawing::RaylibDraw;
#[cfg(feature = "gui")]
use raylib::math::Vector2;

use crate::GRAVITY;

#[derive(Clone, Copy, Debug)]
pub struct Pendulum {
    pub radius: f64,
    pub angle: f64,
    pub angular_velocity: f64,
    pub damping: f64,
}

impl Pendulum {
    /// Mechanical energy in joules, with zero potential at the downward equilibrium.
    pub fn energy(&self, mass: f64) -> f64 {
        0.5 * mass * self.radius.powi(2) * self.angular_velocity.powi(2)
            + mass * GRAVITY * self.radius * (1.0 - self.angle.cos())
    }

    pub fn update_euler(&mut self, dt: f64) {
        let angular_acceleration =
            -GRAVITY / self.radius * self.angle.sin() - self.damping * self.angular_velocity;

        self.angle += self.angular_velocity * dt;
        self.angular_velocity += angular_acceleration * dt;
    }

    pub fn update_euler_cromer(&mut self, dt: f64) {
        let angular_acceleration =
            -GRAVITY / self.radius * self.angle.sin() - self.damping * self.angular_velocity;

        self.angular_velocity += angular_acceleration * dt;
        self.angle += self.angular_velocity * dt;
    }

    /// Velocity-Verlet for the undamped pendulum.
    ///
    /// # Panics
    /// Panics if damping is nonzero.
    pub fn update_verlet(&mut self, dt: f64) {
        assert!(self.damping == 0.0, "Verlet requires zero damping");
        let half_velocity =
            self.angular_velocity - 0.5 * dt * GRAVITY / self.radius * self.angle.sin();
        self.angle += dt * half_velocity;
        self.angular_velocity = half_velocity - 0.5 * dt * GRAVITY / self.radius * self.angle.sin();
    }

    pub fn update_rk4(&mut self, dt: f64) {
        let acceleration = |angle: f64, angular_velocity: f64| {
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

    #[cfg(feature = "gui")]
    pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
        let origin = Vector2::zero();
        let position = Vector2::new(
            (self.radius * self.angle.sin()) as f32,
            (self.radius * self.angle.cos()) as f32,
        );
        d.draw_line_v(origin, position, Color::BLACK);
        d.draw_circle_v(position, 0.5, Color::BLACK);
    }
}

#[cfg(feature = "gui")]
pub struct PhaseDiagram {
    points: Vec<Vector2>,
}

#[cfg(feature = "gui")]
impl PhaseDiagram {
    pub fn new() -> Self {
        Self { points: Vec::new() }
    }

    pub fn update(&mut self, pendulum: &Pendulum) {
        let point = Vector2::new(pendulum.angle as f32, -pendulum.angular_velocity as f32);
        self.points.push(point);
    }

    pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
        for &point in &self.points {
            d.draw_circle_v(point, 0.15, Color::BLUE);
        }
    }
}
