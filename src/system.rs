use crate::pendulum::{Pendulum, phase_diagram::PhaseDiagram};
use raylib::{
    camera::Camera2D,
    consts::KeyboardKey,
    drawing::{RaylibDraw, RaylibMode2DExt},
    math::Vector2,
};

pub struct PendulumSystem {
    initial_radius: f32,
    initial_angle: f32,
    initial_angular_velocity: f32,
    initial_damping: f32,
    pendulum: Pendulum,
    camera: Camera2D,
}

impl PendulumSystem {
    pub fn new(initial_radius: f32, width: f32, height: f32) -> Self {
        let initial_angle = 0.0;
        let initial_angular_velocity = 0.0;
        let initial_damping = 0.0;
        let pendulum = Pendulum::new(
            initial_radius,
            initial_angle,
            initial_angular_velocity,
            initial_damping,
        );
        let camera = Camera2D {
            offset: Vector2::new(width, height) * 0.5,
            target: Vector2::zero(),
            rotation: 0.0,
            zoom: 10.0,
        };

        Self {
            initial_radius,
            initial_angle,
            initial_angular_velocity,
            initial_damping,
            pendulum,
            camera,
        }
    }

    pub fn update(&mut self, dt: f32, key: Option<KeyboardKey>) {
        self.pendulum.update(dt);

        if let Some(key) = key {
            match key {
                KeyboardKey::KEY_S => self.initial_angle -= 0.1,
                KeyboardKey::KEY_W => self.initial_angle += 0.1,
                KeyboardKey::KEY_A => self.initial_angular_velocity -= 0.1,
                KeyboardKey::KEY_D => self.initial_angular_velocity += 0.1,
                KeyboardKey::KEY_Q => self.initial_damping -= 0.1,
                KeyboardKey::KEY_E => self.initial_damping += 0.1,
                KeyboardKey::KEY_R => {
                    self.pendulum = Pendulum::new(
                        self.initial_radius,
                        self.initial_angle,
                        self.initial_angular_velocity,
                        self.initial_damping,
                    )
                }
                _ => {}
            };
        }
    }

    pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
        d.draw_mode2D(self.camera, |mut mode2d| {
            self.pendulum.draw(&mut mode2d);
        });
    }
}

pub struct PhaseDiagramSystem {
    phase_diagram: PhaseDiagram,
    camera: Camera2D,
}

impl PhaseDiagramSystem {
    pub fn new(width: f32, height: f32) -> Self {
        let phase_diagram = PhaseDiagram::new();
        let camera = Camera2D {
            offset: Vector2::new(width, height) * Vector2::new(0.1, 0.9),
            target: Vector2::zero(),
            rotation: 0.0,
            zoom: 10.0,
        };

        Self {
            phase_diagram,
            camera,
        }
    }

    pub fn update(&mut self, pendulum_system: &PendulumSystem, key: Option<KeyboardKey>) {
        self.phase_diagram.update(&pendulum_system.pendulum);
        if key == Some(KeyboardKey::KEY_R) {
            self.phase_diagram = PhaseDiagram::new();
        }
    }

    pub fn draw<D: RaylibDraw>(&self, d: &mut D) {
        d.draw_mode2D(self.camera, |mut mode2d| {
            self.phase_diagram.draw(&mut mode2d);
        });
    }
}
