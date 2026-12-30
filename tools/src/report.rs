//! One line of text for each result.

use crate::stats::Results;

pub struct Report {
    pub name: String,
    pub unit: &'static str,
    /// The median must not be larger. None if the design has no limit for it.
    pub limit: Option<f64>,
    pub results: Results,
    /// The number of runs during which the device slept.
    pub slept: usize,
}

impl Report {
    pub fn line(&self) -> String {
        let (results, unit) = (&self.results, self.unit);
        let median = results.median();
        let verdict = match self.limit {
            Some(limit) if median <= limit => "PASS",
            Some(_) => "MISS",
            None => "    ",
        };
        let mut line = format!("{verdict} {}: {median:.2} {unit}", self.name);
        if let Some(limit) = self.limit {
            line += &format!(", limit {limit}");
        }
        line += &format!(
            " ({:.2} to {:.2}, {} runs)",
            results.smallest(),
            results.largest(),
            results.count()
        );
        if self.slept > 0 {
            line += &format!(" SLEPT in {}", self.slept);
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(limit: Option<f64>) -> Report {
        Report {
            name: "First page".into(),
            unit: "ms",
            limit,
            results: Results::new(vec![240.0, 260.004, 230.0]),
            slept: 0,
        }
    }

    #[test]
    fn compares_the_median_with_the_limit() {
        assert_eq!(
            report(Some(250.0)).line(),
            "PASS First page: 240.00 ms, limit 250 (230.00 to 260.00, 3 runs)"
        );
        assert!(report(Some(240.0)).line().starts_with("PASS "));
        assert!(report(Some(239.0)).line().starts_with("MISS "));
    }

    #[test]
    fn some_results_have_no_limit() {
        assert_eq!(
            report(None).line(),
            "     First page: 240.00 ms (230.00 to 260.00, 3 runs)"
        );
    }

    #[test]
    fn marks_runs_with_sleep() {
        let report = Report {
            slept: 2,
            ..report(None)
        };
        assert!(report.line().ends_with("3 runs) SLEPT in 2"));
    }
}
