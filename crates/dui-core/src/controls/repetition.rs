//! Where one repetition of a part stands among the others, such as a day in its month.

use super::value::rounded;

#[derive(Clone, Copy, Debug)]
pub(super) struct Repetition {
    pub index: usize,
    pub count: usize,
}

impl Repetition {
    pub fn is_first(self) -> bool {
        self.index == 0
    }

    pub fn is_last(self) -> bool {
        self.index + 1 == self.count
    }

    /// Every second repetition, from the second on.
    pub fn is_odd(self) -> bool {
        self.index % 2 == 1
    }

    pub fn place(self) -> f64 {
        self.index as f64
    }

    /// How many come after this one, as a share of all.
    pub fn later(self) -> f64 {
        (self.count - 1 - self.index) as f64 / self.count as f64
    }

    /// Where the step a repetition stands for lies in the range of a control. Both ends of
    /// the range are not steps.
    pub fn step(self) -> f64 {
        rounded((self.index + 1) as f64 / (self.count + 1) as f64)
    }

    /// The column of a repetition in rows of this many columns, such as the weekday of a day
    /// of a month. The first repetition is in the column `first`.
    pub fn column(self, first: f64, columns: f64) -> f64 {
        (self.place() + first).rem_euclid(columns)
    }
}

#[cfg(test)]
mod tests {
    use super::Repetition;

    #[test]
    fn a_step_lies_between_the_ends_of_the_range() {
        let steps: Vec<f64> = (0..3)
            .map(|index| Repetition { index, count: 3 }.step())
            .collect();
        assert_eq!(steps, [0.25, 0.5, 0.75]);
    }

    #[test]
    fn a_day_falls_on_the_weekday_after_the_start_of_its_month() {
        let day = |index| Repetition { index, count: 31 }.column(3.0, 7.0);
        assert_eq!([day(0), day(3), day(4), day(30)], [3.0, 6.0, 0.0, 5.0]);
    }
}
