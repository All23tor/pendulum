use raylib::{
    camera::Camera2D,
    color::Color,
    drawing::{RaylibDraw, RaylibMode2DExt, RaylibScissorModeExt},
    math::Vector2,
};

pub struct Grid {
    pub center: Vector2,
    pub width: f32,
    pub height: f32,
    pub x_separation: f32,
    pub y_separation: f32,
}

impl Grid {
    pub fn draw<D: RaylibDraw>(&self, d: &mut D, func: impl FnOnce(&mut D)) {
        self.draw_with_zoom(d, 10.0, func);
    }

    pub fn draw_with_zoom<D: RaylibDraw>(&self, d: &mut D, zoom: f32, func: impl FnOnce(&mut D)) {
        use std::iter::successors;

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
            zoom,
        };

        let x_begin = -self.width / (2.0 * zoom);
        let x_end = self.width / (2.0 * zoom);
        let neg_x = successors(Some(0.0), |x| {
            Some(x - self.x_separation).filter(|&x| x > x_begin)
        });
        let pos_x = successors(Some(0.0), |x| {
            Some(x + self.x_separation).filter(|&x| x < x_end)
        });

        let y_begin = -self.height / (2.0 * zoom);
        let y_end = self.height / (2.0 * zoom);
        let neg_y = successors(Some(0.0), |y| {
            Some(y - self.y_separation).filter(|&y| y > y_begin)
        });
        let pos_y = successors(Some(0.0), |y| {
            Some(y + self.y_separation).filter(|&y| y < y_end)
        });

        d.draw_scissor_mode(x, y, width, height, |mut d| {
            d.draw_rectangle(x, y, width, height, Color::WHITE);
            d.draw_mode2D(camera, |mut d| {
                for x in neg_x.chain(pos_x) {
                    let p0 = Vector2::new(x, y_begin);
                    let p1 = Vector2::new(x, y_end);
                    d.draw_line_v(p0, p1, Color::GRAY);
                }
                for y in neg_y.chain(pos_y) {
                    let p0 = Vector2::new(x_begin, y);
                    let p1 = Vector2::new(x_end, y);
                    d.draw_line_v(p0, p1, Color::GRAY);
                }

                func(&mut d);
            });
        });
    }
}
