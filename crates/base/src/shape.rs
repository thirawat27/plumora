//! Places on a screen, in its points.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// The same with round corners, as areas that do not overlap: Wayland knows no other shapes.
    pub fn rounded(self, radius: i32) -> Vec<Self> {
        if self.is_empty() {
            return Vec::new();
        }
        let radius = radius.clamp(0, self.width.min(self.height) / 2);
        let mut areas: Vec<Self> = Vec::new();
        for row in 0..radius {
            let up = f64::from(radius - row) - 0.5;
            let in_by = radius - (f64::from(radius).powi(2) - up * up).sqrt().round() as i32;
            // Rows that are as wide as the one before belong to it.
            match areas.last_mut() {
                Some(last) if last.x == self.x + in_by => last.height += 1,
                _ => areas.push(Self::new(self.x + in_by, self.y + row, self.width - 2 * in_by, 1)),
            }
        }
        let below: Vec<Self> = areas
            .iter()
            .rev()
            .map(|area| Self { y: 2 * self.y + self.height - area.y - area.height, ..*area })
            .collect();
        let middle = Self::new(self.x, self.y + radius, self.width, self.height - 2 * radius);
        areas.extend((!middle.is_empty()).then_some(middle));
        areas.extend(below);
        areas
    }
}

#[cfg(test)]
mod tests {
    use super::Area;

    /// How many points of a row belong to it.
    fn wide(areas: &[Area], y: i32) -> i32 {
        areas.iter().filter(|area| (area.y..area.y + area.height).contains(&y)).map(|area| area.width).sum()
    }

    #[test]
    fn corners_are_round_and_alike() {
        let area = Area::new(10, 20, 100, 60);
        let areas = area.rounded(14);
        for row in 0..60 {
            assert_eq!(wide(&areas, 20 + row), wide(&areas, 79 - row), "row {row}");
        }
        assert!(wide(&areas, 20) < 90 && wide(&areas, 20) > 72);
        assert_eq!((wide(&areas, 19), wide(&areas, 34), wide(&areas, 80)), (0, 100, 0));
        let all: i32 = areas.iter().map(|area| area.width * area.height).sum();
        let round = 6000.0 - (4.0 - std::f64::consts::PI) * 14.0 * 14.0;
        assert!((f64::from(all) - round).abs() < 12.0, "{all} is not about {round}");
    }

    #[test]
    fn strange_sizes_are_no_trouble() {
        assert_eq!(Area::new(0, 0, 0, 50).rounded(8), []);
        assert_eq!(Area::new(3, 4, 5, 6).rounded(0), [Area::new(3, 4, 5, 6)]);
        assert_eq!(Area::new(3, 4, 5, 6).rounded(-9), [Area::new(3, 4, 5, 6)]);
        // Rounder than it is large: a circle.
        let areas = Area::new(0, 0, 20, 20).rounded(900);
        assert_eq!((0..20).map(|row| wide(&areas, row)).max(), Some(20));
        assert!(areas.iter().all(|area| !area.is_empty()));
    }
}
