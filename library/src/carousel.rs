use std::collections::BTreeMap;
use std::time::Duration;

pub const LARGEST_CLOSED_RING: usize = 16;

const APPROACH_SPEED: f32 = 7.0;
const REACH: i32 = 6;
const LONGEST_SPIN: i32 = 2 * REACH + 1;
const FURTHEST_BEHIND: f32 = 1.5 * LONGEST_SPIN as f32;
const DISSOLVE_BEGINS: f32 = 4.0;
const DISSOLVE_ENDS: f32 = 6.5;

pub struct Carousel {
    count: usize,
    selected: usize,
    distance_travelled: f32,
    games_by_slot: BTreeMap<i32, usize>,
}

pub struct Placement {
    pub game: usize,
    pub offset: f32,
    pub visibility: f32,
}

impl Carousel {
    pub fn new(count: usize) -> Self {
        assert!(count > 0, "a carousel needs at least one item");
        let mut carousel = Self {
            count,
            selected: 0,
            distance_travelled: 0.0,
            games_by_slot: BTreeMap::new(),
        };
        carousel.fill_slots_in_reach();
        carousel
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn game_at(&self, steps: i32) -> usize {
        (self.selected as i32 + steps).rem_euclid(self.count as i32) as usize
    }

    pub fn browse_to(&mut self, game: usize) {
        let count = self.count as i32;
        let forward = (game as i32 - self.selected as i32).rem_euclid(count);
        self.browse(if forward > count / 2 {
            forward - count
        } else {
            forward
        });
    }

    pub fn browse(&mut self, steps: i32) {
        let spin = steps.clamp(-LONGEST_SPIN, LONGEST_SPIN);
        self.selected = self.game_at(steps);
        self.distance_travelled =
            (self.distance_travelled - spin as f32).clamp(-FURTHEST_BEHIND, FURTHEST_BEHIND);
        self.games_by_slot = std::mem::take(&mut self.games_by_slot)
            .into_iter()
            .map(|(slot, game)| (slot - spin, game))
            .collect();
        self.fill_slots_in_reach();
    }

    pub fn update(&mut self, elapsed: Duration) {
        self.distance_travelled *= (-APPROACH_SPEED * elapsed.as_secs_f32()).exp();
        let position = self.distance_travelled;
        self.games_by_slot.retain(|slot, _| {
            slot.abs() <= REACH || (*slot as f32 - position).abs() < DISSOLVE_ENDS
        });
    }

    pub fn placements(&self) -> Vec<Placement> {
        if self.is_closed_ring() {
            self.whole_ring()
        } else {
            self.dissolving_ring()
        }
    }

    fn is_closed_ring(&self) -> bool {
        self.count <= LARGEST_CLOSED_RING
    }

    fn whole_ring(&self) -> Vec<Placement> {
        let count = self.count as f32;
        (0..self.count)
            .map(|game| {
                let steps = game as f32 - self.selected as f32 - self.distance_travelled;
                Placement {
                    game,
                    offset: (steps + count / 2.0).rem_euclid(count) - count / 2.0,
                    visibility: 1.0,
                }
            })
            .collect()
    }

    fn dissolving_ring(&self) -> Vec<Placement> {
        self.games_by_slot
            .iter()
            .map(|(slot, game)| {
                let offset = *slot as f32 - self.distance_travelled;
                let dissolved =
                    (offset.abs() - DISSOLVE_BEGINS) / (DISSOLVE_ENDS - DISSOLVE_BEGINS);
                Placement {
                    game: *game,
                    offset,
                    visibility: 1.0 - dissolved.clamp(0.0, 1.0),
                }
            })
            .filter(|placement| placement.visibility > 0.0)
            .collect()
    }

    fn fill_slots_in_reach(&mut self) {
        for slot in -REACH..=REACH {
            self.games_by_slot.insert(slot, self.game_at(slot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG_ENOUGH_TO_SETTLE: Duration = Duration::from_secs(5);
    const FRAME: Duration = Duration::from_millis(16);

    fn offset_of(carousel: &Carousel, game: usize) -> f32 {
        let placements = carousel.placements();
        let placement = placements.iter().find(|placement| placement.game == game);
        placement.expect("the game is on the ring").offset
    }

    fn front(carousel: &Carousel) -> usize {
        let placements = carousel.placements();
        let distance = |placement: &&Placement| placement.offset.abs();
        let nearest = placements
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        nearest.unwrap().game
    }

    #[test]
    fn browsing_wraps_around_at_both_ends() {
        let mut carousel = Carousel::new(8);
        carousel.browse(-1);
        assert_eq!(carousel.selected(), 7);
        carousel.browse(1);
        assert_eq!(carousel.selected(), 0);
    }

    #[test]
    fn browsing_to_a_game_takes_the_shortest_way() {
        let mut carousel = Carousel::new(8);
        carousel.browse_to(7);
        assert_eq!(carousel.selected(), 7);
        assert_eq!(carousel.distance_travelled, 1.0);
    }

    #[test]
    fn selected_item_settles_in_the_centre() {
        for count in [8, 1700] {
            let mut carousel = Carousel::new(count);
            carousel.browse(-3);
            carousel.update(LONG_ENOUGH_TO_SETTLE);
            assert!(offset_of(&carousel, count - 3).abs() < 0.001);
        }
    }

    #[test]
    fn small_libraries_form_a_closed_ring() {
        let carousel = Carousel::new(8);
        assert_eq!(carousel.placements().len(), 8);
        assert_eq!(offset_of(&carousel, 1), 1.0);
        assert_eq!(offset_of(&carousel, 7), -1.0);
    }

    #[test]
    fn a_long_jump_starts_from_the_same_cases() {
        let mut carousel = Carousel::new(1700);
        let shown = |carousel: &Carousel| -> Vec<usize> {
            let placements = carousel.placements();
            placements.iter().map(|placement| placement.game).collect()
        };
        let before = shown(&carousel);
        carousel.browse(400);
        assert_eq!(shown(&carousel), before);
        assert_eq!(carousel.selected(), 400);
    }

    #[test]
    fn a_long_jump_never_leaves_a_gap() {
        for jump in [400, -400] {
            let mut carousel = Carousel::new(1700);
            carousel.browse(jump);
            for _ in 0..200 {
                carousel.update(FRAME);
                let placements = carousel.placements();
                assert!(placements.iter().any(|placement| placement.offset < -5.0));
                assert!(placements.iter().any(|placement| placement.offset > 5.0));
                assert!(
                    placements
                        .windows(2)
                        .all(|pair| (pair[1].offset - pair[0].offset - 1.0).abs() < 0.001)
                );
            }
            assert_eq!(front(&carousel), carousel.selected());
        }
    }

    #[test]
    fn neighbours_are_in_order_after_a_jump() {
        let mut carousel = Carousel::new(1700);
        carousel.browse(400);
        carousel.browse(-1);
        carousel.update(LONG_ENOUGH_TO_SETTLE);
        assert_eq!(offset_of(&carousel, 398).round(), -1.0);
        assert_eq!(offset_of(&carousel, 394).round(), -5.0);
    }
}
