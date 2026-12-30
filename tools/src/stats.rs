//! Summarises the results of repeated runs.

/// The results in ascending order. There is at least one.
pub struct Results(Vec<f64>);

impl Results {
    pub fn new(mut results: Vec<f64>) -> Self {
        assert!(!results.is_empty());
        results.sort_by(f64::total_cmp);
        Results(results)
    }

    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn median(&self) -> f64 {
        let (lower, upper) = (self.count().div_ceil(2) - 1, self.count() / 2);
        (self.0[lower] + self.0[upper]) / 2.0
    }

    pub fn smallest(&self) -> f64 {
        self.0[0]
    }

    pub fn largest(&self) -> f64 {
        self.0[self.count() - 1]
    }

    /// 95 percent of the results are at most this large.
    pub fn percentile_95(&self) -> f64 {
        self.0[(self.count() * 95).div_ceil(100) - 1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_is_in_the_middle() {
        assert_eq!(Results::new(vec![7.0]).median(), 7.0);
        assert_eq!(Results::new(vec![9.0, 1.0, 2.0]).median(), 2.0);
        assert_eq!(Results::new(vec![9.0, 1.0, 2.0, 4.0]).median(), 3.0);
    }

    #[test]
    fn knows_the_extremes_and_the_95th_percentile() {
        let results = Results::new((1..=200).rev().map(f64::from).collect());
        assert_eq!(results.count(), 200);
        assert_eq!((results.smallest(), results.largest()), (1.0, 200.0));
        assert_eq!(results.percentile_95(), 190.0);
        assert_eq!(Results::new(vec![1.0, 2.0]).percentile_95(), 2.0);
    }
}
