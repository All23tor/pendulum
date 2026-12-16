use crate::{
    clock::{Clock, FIXED_STEP},
    double_pendulum::DoublePendulum,
    grid::Grid,
};
use raylib::{RaylibHandle, color::Color, consts::KeyboardKey, drawing::RaylibDraw, math::Vector2};

pub struct ComparisonSystem {
    left: [DoublePendulum; 5],
    right: [DoublePendulum; 5],
    clock: Clock,
    paused: bool,
    zoom: f32,
}

impl ComparisonSystem {
    pub fn new() -> Self {
        let left = std::array::from_fn(|index| DoublePendulum {
            mass1: 1.0,
            length1: 1.0,
            mass2: 0.65,
            length2: 0.3,
            angle1: 1.0 + index as f32 * 0.01,
            angular_velocity1: 0.0,
            angle2: 1.7,
            angular_velocity2: 0.0,
        });

        Self {
            left,
            right: left,
            clock: Clock::default(),
            paused: false,
            zoom: 1.0,
        }
    }

    pub fn handle_input(&mut self, rl: &RaylibHandle, dt: f32) {
        if rl.is_key_pressed(KeyboardKey::KEY_SPACE) {
            self.paused = !self.paused;
        }
        if rl.is_key_down(KeyboardKey::KEY_EQUAL) || rl.is_key_down(KeyboardKey::KEY_KP_ADD) {
            self.zoom = (self.zoom - dt).max(0.35);
        }
        if rl.is_key_down(KeyboardKey::KEY_MINUS) || rl.is_key_down(KeyboardKey::KEY_KP_SUBTRACT) {
            self.zoom = (self.zoom + dt).min(3.0);
        }
    }

    pub fn update(&mut self, dt: f32) {
        if self.paused {
            return;
        }

        for _ in 0..self.clock.advance(f64::from(dt)) {
            for pendulum in &mut self.left {
                pendulum.update_rk4(FIXED_STEP as f32);
            }
            for pendulum in &mut self.right {
                pendulum.update_euler_cromer(FIXED_STEP as f32);
            }
        }
    }

    pub fn draw<D: RaylibDraw>(&self, d: &mut D, width: i32, height: i32, fps: u32) {
        let panel_width = width / 2;
        for (index, pendulums) in [&self.left, &self.right].into_iter().enumerate() {
            let x = index as i32 * panel_width;
            let width = if index == 0 {
                panel_width
            } else {
                width - panel_width
            };
            let grid = Grid {
                center: Vector2::new(x as f32 + width as f32 * 0.5, height as f32 * 0.5),
                width: width as f32,
                height: height as f32,
                x_separation: 0.5,
                y_separation: 0.5,
            };
            let zoom = width.min(height) as f32 / (3.0 * self.zoom);
            grid.draw_with_zoom(d, zoom, |d| {
                for pendulum in pendulums {
                    pendulum.draw(d);
                }
            });
        }

        d.draw_line(panel_width, 0, panel_width, height, Color::DARKGRAY);
        for (index, title) in ["Runge Kutta (RK4)", "Euler-Cromer"]
            .into_iter()
            .enumerate()
        {
            let x = index as i32 * panel_width + 18;
            d.draw_rectangle(x, 18, 335, 78, Color::RAYWHITE.alpha(0.9));
            d.draw_rectangle_lines(x, 18, 335, 78, Color::GRAY);
            d.draw_text(title, x + 14, 32, 20, Color::BLACK);
            d.draw_text(
                &format!("Time: {:.2}s   FPS: {fps}", self.clock.time()),
                x + 14,
                60,
                18,
                Color::DARKGRAY,
            );
        }
        d.draw_text(
            "Space pause  +/- zoom  Tab single pendulum",
            18,
            height - 34,
            18,
            Color::DARKGRAY,
        );
        if self.paused {
            d.draw_text("PAUSED", width - 120, 132, 24, Color::MAROON);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison_starts_with_matching_initial_conditions() {
        let system = ComparisonSystem::new();
        assert_eq!(system.left, system.right);
        for (index, pendulum) in system.left.iter().enumerate() {
            assert_eq!(pendulum.angle1, 1.0 + index as f32 * 0.01);
            assert_eq!(pendulum.angle2, 1.7);
        }
    }

    #[test]
    fn comparison_advances_both_methods_at_the_same_fixed_step() {
        let mut system = ComparisonSystem::new();
        let mut left = system.left;
        let mut right = system.right;
        system.update(0.011);
        for pendulum in &mut left {
            pendulum.update_rk4(0.005);
            pendulum.update_rk4(0.005);
        }
        for pendulum in &mut right {
            pendulum.update_euler_cromer(0.005);
            pendulum.update_euler_cromer(0.005);
        }
        assert_eq!(system.left, left);
        assert_eq!(system.right, right);
        assert_eq!(system.clock.time(), 0.01);
    }

    #[test]
    fn pause_does_not_accumulate_time() {
        let mut system = ComparisonSystem::new();
        let original = system.left;
        system.update(0.003);
        system.paused = true;
        system.update(10.0);
        assert_eq!(system.left, original);
        assert_eq!(system.right, original);
        assert_eq!(system.clock.time(), 0.0);
        system.paused = false;
        system.update(0.003);
        assert_eq!(system.clock.time(), FIXED_STEP);
    }
}
