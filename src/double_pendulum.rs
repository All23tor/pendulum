#[cfg(feature = "gui")]
use raylib::{color::Color, drawing::RaylibDraw, math::Vector2};

use crate::GRAVITY;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoublePendulum {
    pub mass1: f64,
    pub length1: f64,
    pub mass2: f64,
    pub length2: f64,
    // Both angles are absolute, measured from the downward vertical.
    pub angle1: f64,
    pub angular_velocity1: f64,
    pub angle2: f64,
    pub angular_velocity2: f64,
}

impl DoublePendulum {
    /// Mechanical energy in joules, with zero potential at pivot height.
    pub fn energy(&self) -> f64 {
        let potential = -(self.mass1 + self.mass2) * GRAVITY * self.length1 * self.angle1.cos()
            - self.mass2 * GRAVITY * self.length2 * self.angle2.cos();
        let kinetic =
            0.5 * (self.mass1 + self.mass2) * self.length1.powi(2) * self.angular_velocity1.powi(2)
                + 0.5 * self.mass2 * self.length2.powi(2) * self.angular_velocity2.powi(2)
                + self.mass2
                    * self.length1
                    * self.length2
                    * self.angular_velocity1
                    * self.angular_velocity2
                    * (self.angle1 - self.angle2).cos();

        potential + kinetic
    }

    #[cfg(feature = "gui")]
    pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
        let origin = Vector2::zero();
        let upper_x = self.angle1.sin() * self.length1;
        let upper_y = self.angle1.cos() * self.length1;
        let upper = Vector2::new(upper_x as f32, upper_y as f32);
        let lower = Vector2::new(
            (upper_x + self.angle2.sin() * self.length2) as f32,
            (upper_y + self.angle2.cos() * self.length2) as f32,
        );

        d.draw_line_ex(origin, upper, 0.025, Color::DARKGRAY);
        d.draw_line_ex(upper, lower, 0.025, Color::DARKGRAY);
        d.draw_circle_v(origin, 0.03, Color::BLACK);
        d.draw_circle_v(upper, 0.11, Color::SKYBLUE);
        d.draw_circle_v(lower, 0.09, Color::ORANGE);
        d.draw_circle_lines_v(upper, 0.11, Color::BLACK);
        d.draw_circle_lines_v(lower, 0.09, Color::BLACK);
    }

    pub fn update_euler(&mut self, dt: f64) {
        let [acceleration1, acceleration2] = self.angular_accelerations();

        self.angle1 += self.angular_velocity1 * dt;
        self.angle2 += self.angular_velocity2 * dt;
        self.angular_velocity1 += acceleration1 * dt;
        self.angular_velocity2 += acceleration2 * dt;
    }

    pub fn update_euler_cromer(&mut self, dt: f64) {
        let [acceleration1, acceleration2] = self.angular_accelerations();

        self.angular_velocity1 += acceleration1 * dt;
        self.angular_velocity2 += acceleration2 * dt;
        self.angle1 += self.angular_velocity1 * dt;
        self.angle2 += self.angular_velocity2 * dt;
    }

    pub fn update_rk4(&mut self, dt: f64) {
        let state = [
            self.angle1,
            self.angular_velocity1,
            self.angle2,
            self.angular_velocity2,
        ];
        let derivative = |state: [f64; 4]| {
            let pendulum = Self {
                angle1: state[0],
                angular_velocity1: state[1],
                angle2: state[2],
                angular_velocity2: state[3],
                ..*self
            };
            let [acceleration1, acceleration2] = pendulum.angular_accelerations();
            [state[1], acceleration1, state[3], acceleration2]
        };

        let k1 = derivative(state);
        let k2 = derivative(std::array::from_fn(|i| state[i] + dt * 0.5 * k1[i]));
        let k3 = derivative(std::array::from_fn(|i| state[i] + dt * 0.5 * k2[i]));
        let k4 = derivative(std::array::from_fn(|i| state[i] + dt * k3[i]));
        let next: [f64; 4] = std::array::from_fn(|i| {
            state[i] + dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i])
        });

        self.angle1 = next[0];
        self.angular_velocity1 = next[1];
        self.angle2 = next[2];
        self.angular_velocity2 = next[3];
    }

    pub fn angular_accelerations(&self) -> [f64; 2] {
        let delta = self.angle2 - self.angle1;
        let mass = self.mass1 + self.mass2;
        let denominator = mass - self.mass2 * delta.cos().powi(2);
        let acceleration1 = (self.mass2
            * self.length1
            * self.angular_velocity1.powi(2)
            * delta.sin()
            * delta.cos()
            + self.mass2 * GRAVITY * self.angle2.sin() * delta.cos()
            + self.mass2 * self.length2 * self.angular_velocity2.powi(2) * delta.sin()
            - mass * GRAVITY * self.angle1.sin())
            / (self.length1 * denominator);
        let acceleration2 = (-self.mass2
            * self.length2
            * self.angular_velocity2.powi(2)
            * delta.sin()
            * delta.cos()
            + mass * GRAVITY * self.angle1.sin() * delta.cos()
            - mass * self.length1 * self.angular_velocity1.powi(2) * delta.sin()
            - mass * GRAVITY * self.angle2.sin())
            / (self.length2 * denominator);

        [acceleration1, acceleration2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_pendulum() -> DoublePendulum {
        DoublePendulum {
            mass1: 1.0,
            length1: 1.0,
            mass2: 0.65,
            length2: 0.3,
            angle1: 1.0,
            angular_velocity1: 0.0,
            angle2: 1.7,
            angular_velocity2: 0.0,
        }
    }

    #[test]
    fn downward_equilibrium_has_no_acceleration() {
        let pendulum = DoublePendulum {
            angle1: 0.0,
            angle2: 0.0,
            ..default_pendulum()
        };
        assert_eq!(pendulum.angular_accelerations(), [0.0, 0.0]);
    }

    #[test]
    fn aligned_links_have_expected_accelerations() {
        let pendulum = DoublePendulum {
            angle2: 1.0,
            ..default_pendulum()
        };
        let [acceleration1, acceleration2] = pendulum.angular_accelerations();
        assert!((acceleration1 + GRAVITY * 1.0_f64.sin() / pendulum.length1).abs() < 1e-5);
        assert!(acceleration2.abs() < 1e-5);
    }

    #[test]
    fn acceleration_includes_velocity_coupling() {
        let pendulum = DoublePendulum {
            angle1: 0.0,
            angle2: std::f64::consts::FRAC_PI_2,
            angular_velocity1: 2.0,
            angular_velocity2: 3.0,
            ..default_pendulum()
        };
        let [acceleration1, acceleration2] = pendulum.angular_accelerations();
        let expected1 = pendulum.mass2 * pendulum.length2 * 9.0
            / ((pendulum.mass1 + pendulum.mass2) * pendulum.length1);
        let expected2 = -(pendulum.length1 * 4.0 + GRAVITY) / pendulum.length2;
        assert!((acceleration1 - expected1).abs() < 1e-5);
        assert!((acceleration2 - expected2).abs() < 1e-5);
    }

    #[test]
    fn all_methods_preserve_equilibrium_and_zero_timestep() {
        let methods = [
            DoublePendulum::update_euler,
            DoublePendulum::update_euler_cromer,
            DoublePendulum::update_rk4,
        ];
        for update in methods {
            let original = default_pendulum();
            let mut pendulum = original;
            update(&mut pendulum, 0.0);
            assert_eq!(pendulum, original);

            pendulum.angle1 = 0.0;
            pendulum.angle2 = 0.0;
            let equilibrium = pendulum;
            for _ in 0..100 {
                update(&mut pendulum, 0.005);
            }
            assert_eq!(pendulum, equilibrium);
        }
    }

    #[test]
    fn euler_uses_original_velocities() {
        let original = DoublePendulum {
            angular_velocity1: 0.4,
            angular_velocity2: -0.7,
            ..default_pendulum()
        };
        let [acceleration1, acceleration2] = original.angular_accelerations();
        let mut pendulum = original;
        let dt = 0.02;
        pendulum.update_euler(dt);
        assert_eq!(
            pendulum.angle1,
            original.angle1 + original.angular_velocity1 * dt
        );
        assert_eq!(
            pendulum.angle2,
            original.angle2 + original.angular_velocity2 * dt
        );
        assert_eq!(
            pendulum.angular_velocity1,
            original.angular_velocity1 + acceleration1 * dt
        );
        assert_eq!(
            pendulum.angular_velocity2,
            original.angular_velocity2 + acceleration2 * dt
        );
    }

    #[test]
    fn euler_cromer_uses_updated_velocities() {
        let original = default_pendulum();
        let [acceleration1, acceleration2] = original.angular_accelerations();
        let mut pendulum = original;
        let dt = 0.02;
        pendulum.update_euler_cromer(dt);
        assert_eq!(
            pendulum.angular_velocity1,
            original.angular_velocity1 + acceleration1 * dt
        );
        assert_eq!(
            pendulum.angular_velocity2,
            original.angular_velocity2 + acceleration2 * dt
        );
        assert_eq!(
            pendulum.angle1,
            original.angle1 + pendulum.angular_velocity1 * dt
        );
        assert_eq!(
            pendulum.angle2,
            original.angle2 + pendulum.angular_velocity2 * dt
        );
    }

    #[test]
    fn rk4_converges_when_timestep_is_halved() {
        let integrate = |dt, steps| {
            let mut pendulum = default_pendulum();
            for _ in 0..steps {
                pendulum.update_rk4(dt);
            }
            pendulum
        };
        let reference = integrate(0.0025, 320);
        let error = |pendulum: DoublePendulum| {
            (pendulum.angle1 - reference.angle1).abs()
                + (pendulum.angular_velocity1 - reference.angular_velocity1).abs()
                + (pendulum.angle2 - reference.angle2).abs()
                + (pendulum.angular_velocity2 - reference.angular_velocity2).abs()
        };
        let coarse = error(integrate(0.04, 20));
        let fine = error(integrate(0.02, 40));
        assert!(fine < coarse / 8.0, "coarse={coarse}, fine={fine}");
    }

    #[test]
    fn energy_at_rest_is_gravitational_potential() {
        for angle in [0.0, 1.0] {
            let pendulum = DoublePendulum {
                angle1: angle,
                angle2: angle,
                ..default_pendulum()
            };
            let expected = -GRAVITY
                * ((pendulum.mass1 + pendulum.mass2) * pendulum.length1
                    + pendulum.mass2 * pendulum.length2)
                * angle.cos();
            assert!((pendulum.energy() - expected).abs() < 1e-5);
        }
    }

    #[test]
    fn energy_matches_cartesian_bob_velocities() {
        for angular_velocity2 in [-3.0, 3.0] {
            let pendulum = DoublePendulum {
                mass1: 2.0,
                mass2: 0.75,
                length1: 1.5,
                length2: 0.8,
                angle1: 0.3,
                angle2: -0.4,
                angular_velocity1: 2.0,
                angular_velocity2,
            };
            let velocity1_x = pendulum.angle1.cos() * pendulum.length1 * pendulum.angular_velocity1;
            let velocity1_y =
                -pendulum.angle1.sin() * pendulum.length1 * pendulum.angular_velocity1;
            let velocity2_x =
                velocity1_x + pendulum.angle2.cos() * pendulum.length2 * pendulum.angular_velocity2;
            let velocity2_y =
                velocity1_y - pendulum.angle2.sin() * pendulum.length2 * pendulum.angular_velocity2;
            let kinetic = 0.5 * pendulum.mass1 * (velocity1_x.powi(2) + velocity1_y.powi(2))
                + 0.5 * pendulum.mass2 * (velocity2_x.powi(2) + velocity2_y.powi(2));
            let potential = -(pendulum.mass1 + pendulum.mass2)
                * GRAVITY
                * pendulum.length1
                * pendulum.angle1.cos()
                - pendulum.mass2 * GRAVITY * pendulum.length2 * pendulum.angle2.cos();
            assert!((pendulum.energy() - potential - kinetic).abs() < 1e-5);
        }
    }

    #[test]
    fn rk4_keeps_energy_stable_over_ten_seconds() {
        let mut pendulum = default_pendulum();
        let initial_energy = pendulum.energy();
        for _ in 0..2000 {
            pendulum.update_rk4(0.005);
            let drift = (pendulum.energy() - initial_energy).abs();
            assert!(drift < 0.002, "energy drift={drift}");
        }
    }
}
