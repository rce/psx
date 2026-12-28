use std::time::Duration;

const APPROACH_SPEED: f32 = 9.0;
const LONGEST_SPIN: f32 = 6.0;

pub struct Carousel {
    count: usize,
    target: i32,
    position: f32,
}

impl Carousel {
    pub fn new(count: usize) -> Self {
        assert!(count > 0, "a carousel needs at least one item");
        Self {
            count,
            target: 0,
            position: 0.0,
        }
    }

    pub fn browse(&mut self, step: i32) {
        self.target += step;
        let target = self.target as f32;
        self.position = self
            .position
            .clamp(target - LONGEST_SPIN, target + LONGEST_SPIN);
    }

    pub fn update(&mut self, elapsed: Duration) {
        let remaining = self.target as f32 - self.position;
        self.position += remaining * (1.0 - (-APPROACH_SPEED * elapsed.as_secs_f32()).exp());
        self.unwind_full_turns();
    }

    pub fn selected(&self) -> usize {
        self.target.rem_euclid(self.count as i32) as usize
    }

    pub fn offset_from_centre(&self, index: usize) -> f32 {
        let half_turn = self.count as f32 / 2.0;
        (index as f32 - self.position + half_turn).rem_euclid(self.count as f32) - half_turn
    }

    fn unwind_full_turns(&mut self) {
        let turns = self.target.div_euclid(self.count as i32);
        self.target -= turns * self.count as i32;
        self.position -= (turns * self.count as i32) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG_ENOUGH_TO_SETTLE: Duration = Duration::from_secs(5);

    #[test]
    fn browsing_left_from_the_first_item_selects_the_last() {
        let mut carousel = Carousel::new(8);
        carousel.browse(-1);
        assert_eq!(carousel.selected(), 7);
    }

    #[test]
    fn browsing_right_from_the_last_item_selects_the_first() {
        let mut carousel = Carousel::new(3);
        for _ in 0..3 {
            carousel.browse(1);
        }
        assert_eq!(carousel.selected(), 0);
    }

    #[test]
    fn selected_item_settles_in_the_centre() {
        let mut carousel = Carousel::new(8);
        carousel.browse(-3);
        carousel.update(LONG_ENOUGH_TO_SETTLE);
        assert!(carousel.offset_from_centre(5).abs() < 0.001);
    }

    #[test]
    fn wrapping_around_moves_only_one_step() {
        let mut carousel = Carousel::new(8);
        carousel.browse(-1);
        carousel.update(Duration::ZERO);
        assert!((carousel.offset_from_centre(7) + 1.0).abs() < 0.001);
    }

    #[test]
    fn a_long_jump_spins_only_a_few_cases() {
        let mut carousel = Carousel::new(1700);
        carousel.browse(400);
        assert_eq!(carousel.selected(), 400);
        assert_eq!(carousel.offset_from_centre(400), LONGEST_SPIN);
    }

    #[test]
    fn neighbours_sit_on_both_sides() {
        let carousel = Carousel::new(8);
        assert_eq!(carousel.offset_from_centre(1), 1.0);
        assert_eq!(carousel.offset_from_centre(7), -1.0);
    }
}
