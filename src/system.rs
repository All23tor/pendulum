use core::f32;

use crate::grid::Grid;
use pendulum::pendulum::{Pendulum, PhaseDiagram};
use raylib::{consts::KeyboardKey, drawing::RaylibDraw, math::Vector2};

pub struct PendulumSystem {
    initial_radius: f64,
    initial_angle: f64,
    initial_angular_velocity: f64,
    initial_damping: f64,
    pendulum: Pendulum,
    grid: Grid,
}

impl PendulumSystem {
    pub fn new(initial_radius: f64, width: f32, height: f32) -> Self {
        let initial_angle = 0.0;
        let initial_angular_velocity = 0.0;
        let initial_damping = 0.0;
        let pendulum = Pendulum {
            radius: initial_radius,
            angle: initial_angle,
            angular_velocity: initial_angular_velocity,
            damping: initial_damping,
        };
        let center = Vector2::new(width, height) * 0.5;
        let x_separation = initial_radius as f32;
        let y_separation = initial_radius as f32;
        let grid = Grid {
            width,
            height,
            center,
            x_separation,
            y_separation,
        };

        Self {
            initial_radius,
            initial_angle,
            initial_angular_velocity,
            initial_damping,
            pendulum,
            grid,
        }
    }

    pub fn update(&mut self, dt: f32, key: Option<KeyboardKey>) {
        self.pendulum.update_rk4(f64::from(dt));

        if let Some(key) = key {
            match key {
                KeyboardKey::KEY_S => self.initial_angle -= 0.1,
                KeyboardKey::KEY_W => self.initial_angle += 0.1,
                KeyboardKey::KEY_A => self.initial_angular_velocity -= 0.1,
                KeyboardKey::KEY_D => self.initial_angular_velocity += 0.1,
                KeyboardKey::KEY_Q => self.initial_damping -= 0.1,
                KeyboardKey::KEY_E => self.initial_damping += 0.1,
                KeyboardKey::KEY_R => {
                    self.pendulum = Pendulum {
                        radius: self.initial_radius,
                        angle: self.initial_angle,
                        angular_velocity: self.initial_angular_velocity,
                        damping: self.initial_damping,
                    }
                }
                _ => {}
            };
        }
    }

    pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
        self.grid.draw(d, |d| {
            self.pendulum.draw(d);
        });
    }
}

pub struct PhaseDiagramSystem {
    phase_diagram: PhaseDiagram,
    grid: Grid,
}

impl PhaseDiagramSystem {
    pub fn new(width: f32, height: f32) -> Self {
        let phase_diagram = PhaseDiagram::new();
        let center = Vector2::new(width, height) * Vector2::new(0.1, 0.9);
        let x_separation = f32::consts::PI;
        let y_separation = 3.0;

        let grid = Grid {
            width: width * 0.2,
            height: height * 0.2,
            center,
            x_separation,
            y_separation,
        };

        Self {
            phase_diagram,
            grid,
        }
    }

    pub fn update(&mut self, pendulum_system: &PendulumSystem, key: Option<KeyboardKey>) {
        self.phase_diagram.update(&pendulum_system.pendulum);
        if key == Some(KeyboardKey::KEY_R) {
            self.phase_diagram = PhaseDiagram::new();
        }
    }

    pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
        self.grid.draw(d, |d| {
            self.phase_diagram.draw(d);
        })
    }
}
