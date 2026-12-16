const GRAVITY: f32 = 9.81;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoublePendulum {
    pub mass1: f32,
    pub length1: f32,
    pub mass2: f32,
    pub length2: f32,
    // Both angles are absolute, measured from the downward vertical.
    pub angle1: f32,
    pub angular_velocity1: f32,
    pub angle2: f32,
    pub angular_velocity2: f32,
}

impl DoublePendulum {
    pub fn angular_accelerations(&self) -> [f32; 2] {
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
        assert!((acceleration1 + GRAVITY * 1.0_f32.sin() / pendulum.length1).abs() < 1e-5);
        assert!(acceleration2.abs() < 1e-5);
    }

    #[test]
    fn acceleration_includes_velocity_coupling() {
        let pendulum = DoublePendulum {
            angle1: 0.0,
            angle2: std::f32::consts::FRAC_PI_2,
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
}
