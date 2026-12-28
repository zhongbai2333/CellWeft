use super::canvas::{Brush, Canvas, points};
use std::collections::BTreeMap;

/// A two-by-four dot grid in every cell. No bitmap or font dependency.
#[derive(Clone, Debug)]
pub struct BrailleCanvas {
    width: u16,
    height: u16,
    dots: BTreeMap<(u16, u16), u8>,
}
impl BrailleCanvas {
    pub fn new(columns: u16, rows: u16) -> Self {
        Self {
            width: columns,
            height: rows,
            dots: BTreeMap::new(),
        }
    }
    pub fn pixel_width(&self) -> i32 {
        i32::from(self.width) * 2
    }
    pub fn pixel_height(&self) -> i32 {
        i32::from(self.height) * 4
    }
    pub fn pixel(&mut self, x: i32, y: i32, on: bool) -> &mut Self {
        if x >= 0 && y >= 0 && x < self.pixel_width() && y < self.pixel_height() {
            let key = ((x / 2) as u16, (y / 4) as u16);
            let bit = [[1, 2, 4, 64], [8, 16, 32, 128]][x as usize % 2][y as usize % 4];
            if on {
                *self.dots.entry(key).or_default() |= bit;
            } else if let Some(dot) = self.dots.get_mut(&key) {
                *dot &= !bit;
                if *dot == 0 {
                    self.dots.remove(&key);
                }
            }
        }
        self
    }
    pub fn line(&mut self, a: (i32, i32), b: (i32, i32)) -> &mut Self {
        points(self.pixel_width(), self.pixel_height(), a, b, |x, y| {
            self.pixel(x, y, true);
        });
        self
    }
    pub fn circle(&mut self, center: (i32, i32), radius: u16) -> &mut Self {
        let mut x = i32::from(radius);
        let mut y = 0;
        let mut err = 1 - x;
        while y <= x {
            for (dx, dy) in [
                (x, y),
                (y, x),
                (-y, x),
                (-x, y),
                (-x, -y),
                (-y, -x),
                (y, -x),
                (x, -y),
            ] {
                self.pixel(
                    center.0.saturating_add(dx),
                    center.1.saturating_add(dy),
                    true,
                );
            }
            y += 1;
            if err < 0 {
                err += 2 * y + 1;
            } else {
                x -= 1;
                err += 2 * (y - x) + 1;
            }
        }
        self
    }
    pub fn canvas(&self, brush: impl Into<Brush>) -> Canvas {
        let brush = brush.into();
        let mut c = Canvas::new(self.width, self.height);
        for (&(x, y), &bits) in &self.dots {
            let ch = char::from_u32(0x2800 + u32::from(bits)).unwrap();
            c.text(x.into(), y.into(), ch.encode_utf8(&mut [0; 4]), brush);
        }
        c
    }
}
