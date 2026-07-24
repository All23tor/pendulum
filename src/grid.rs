use raylib::{
    camera::Camera2D,
    color::Color,
    drawing::{RaylibDraw, RaylibMode2DExt, RaylibScissorModeExt},
    math::Vector2,
};

pub struct Grid {
    center: Vector2,
    width: f32,
    height: f32,
}

impl Grid {
    pub fn new(width: f32, height: f32, center: Vector2) -> Grid {
        Grid {
            center,
            width,
            height,
        }
    }

    pub fn draw<D: RaylibDraw>(&self, d: &mut D, func: impl FnOnce(&mut D)) {
        let x_len = 100;
        let y_len = 100;
        let (x, y, width, height) = (
            (self.center.x - self.width / 2.0) as i32,
            (self.center.y - self.height / 2.0) as i32,
            self.width as i32,
            self.height as i32,
        );

        let camera = Camera2D {
            offset: self.center,
            target: Vector2::zero(),
            rotation: 0.0,
            zoom: 10.0,
        };

        d.draw_scissor_mode(x, y, width, height, |mut d| {
            d.draw_mode2D(camera, |mut d| {
                for sx in (1..x_len).map(|x| (x as f32 / x_len as f32) - 0.5) {
                    let p0 = Vector2::new(sx * self.width, -self.height / 2.0);
                    let p1 = Vector2::new(sx * self.width, self.height / 2.0);
                    d.draw_line_v(p0, p1, Color::GRAY);
                }
                for sy in (1..y_len).map(|y| (y as f32 / y_len as f32) - 0.5) {
                    let p0 = Vector2::new(-self.width / 2.0, sy * self.height);
                    let p1 = Vector2::new(self.width / 2.0, sy * self.height);
                    d.draw_line_v(p0, p1, Color::GRAY);
                }

                func(&mut d);
            });
        });
    }
}
