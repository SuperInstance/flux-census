#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#[derive(Clone, Debug)]
pub struct Individual {
    pub id: u16,
    pub group: u8,
    pub metric: f64,
    pub timestamp: i64,
}

#[derive(Clone, Debug)]
pub struct Stats {
    pub mean: f64,
    pub median: f64,
    pub stddev: f64,
    pub min: f64,
    pub max: f64,
    pub count: usize,
}

pub struct Census {
    individuals: Vec<Individual>,
    history: Vec<f64>,
}

impl Default for Census {
    fn default() -> Self {
        Self::new()
    }
}

impl Census {
    pub fn new() -> Self {
        Self {
            individuals: Vec::new(),
            history: Vec::new(),
        }
    }

    pub fn add(&mut self, id: u16, group: u8, metric: f64, ts: i64) {
        self.individuals.push(Individual {
            id,
            group,
            metric,
            timestamp: ts,
        });
    }

    pub fn remove(&mut self, id: u16) -> bool {
        let len_before = self.individuals.len();
        self.individuals.retain(|i| i.id != id);
        self.individuals.len() != len_before
    }

    pub fn update(&mut self, id: u16, metric: f64) -> bool {
        if let Some(ind) = self.individuals.iter_mut().find(|i| i.id == id) {
            ind.metric = metric;
            true
        } else {
            false
        }
    }

    pub fn find(&self, id: u16) -> Option<&Individual> {
        self.individuals.iter().find(|i| i.id == id)
    }

    fn compute_stats(metrics: &[f64]) -> Stats {
        let count = metrics.len();
        if count == 0 {
            return Stats {
                mean: 0.0,
                median: 0.0,
                stddev: 0.0,
                min: 0.0,
                max: 0.0,
                count: 0,
            };
        }
        let sum: f64 = metrics.iter().sum();
        let mean = sum / count as f64;
        let variance = metrics.iter().map(|m| (m - mean).powi(2)).sum::<f64>() / count as f64;
        let stddev = variance.sqrt();
        let min = metrics.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = metrics.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let mut sorted = metrics.to_vec();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let median = if count.is_multiple_of(2) {
            (sorted[count / 2 - 1] + sorted[count / 2]) / 2.0
        } else {
            sorted[count / 2]
        };
        Stats {
            mean,
            median,
            stddev,
            min,
            max,
            count,
        }
    }

    pub fn stats(&self) -> Stats {
        let metrics: Vec<f64> = self.individuals.iter().map(|i| i.metric).collect();
        Self::compute_stats(&metrics)
    }

    pub fn group_stats(&self, group: u8) -> Stats {
        let metrics: Vec<f64> = self
            .individuals
            .iter()
            .filter(|i| i.group == group)
            .map(|i| i.metric)
            .collect();
        Self::compute_stats(&metrics)
    }

    pub fn group_count(&self, group: u8) -> usize {
        self.individuals.iter().filter(|i| i.group == group).count()
    }

    pub fn top_n(&self, n: usize) -> Vec<&Individual> {
        let mut sorted: Vec<&Individual> = self.individuals.iter().collect();
        sorted.sort_by(|a, b| b.metric.total_cmp(&a.metric));
        sorted.truncate(n);
        sorted
    }

    pub fn bottom_n(&self, n: usize) -> Vec<&Individual> {
        let mut sorted: Vec<&Individual> = self.individuals.iter().collect();
        sorted.sort_by(|a, b| a.metric.total_cmp(&b.metric));
        sorted.truncate(n);
        sorted
    }

    pub fn percentile(&self, p: f64) -> f64 {
        if self.individuals.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f64> = self.individuals.iter().map(|i| i.metric).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let idx = (p * (sorted.len() - 1) as f64) as usize;
        sorted[idx.min(sorted.len() - 1)]
    }

    pub fn record_aggregate(&mut self, value: f64) {
        self.history.push(value);
    }

    pub fn trend(&self) -> f64 {
        if self.history.len() < 2 {
            return 0.0;
        }
        let first = self.history[0];
        let last = self.history[self.history.len() - 1];
        if first == 0.0 {
            return 0.0;
        }
        (last - first) / first.abs()
    }

    pub fn outliers(&self, threshold: f64) -> Vec<&Individual> {
        if self.individuals.len() < 2 {
            return Vec::new();
        }
        let stats = self.stats();
        self.individuals
            .iter()
            .filter(|i| (i.metric - stats.mean).abs() > threshold * stats.stddev)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let c = Census::new();
        assert_eq!(c.stats().count, 0);
    }

    #[test]
    fn test_add_and_find() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 100);
        assert!(c.find(1).is_some());
        assert_eq!(c.find(1).unwrap().metric, 10.0);
        assert!(c.find(99).is_none());
    }

    #[test]
    fn test_add_multiple() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 100);
        c.add(2, 1, 20.0, 200);
        c.add(3, 0, 30.0, 300);
        assert_eq!(c.stats().count, 3);
    }

    #[test]
    fn test_remove() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 100);
        assert!(c.remove(1));
        assert!(!c.remove(1)); // already removed
        assert_eq!(c.stats().count, 0);
    }

    #[test]
    fn test_remove_nonexistent() {
        let mut c = Census::new();
        assert!(!c.remove(42));
    }

    #[test]
    fn test_update() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 100);
        assert!(c.update(1, 99.0));
        assert_eq!(c.find(1).unwrap().metric, 99.0);
    }

    #[test]
    fn test_update_nonexistent() {
        let mut c = Census::new();
        assert!(!c.update(1, 5.0));
    }

    #[test]
    fn test_stats_mean() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 0);
        c.add(2, 0, 20.0, 0);
        c.add(3, 0, 30.0, 0);
        let s = c.stats();
        assert_eq!(s.mean, 20.0);
        assert_eq!(s.count, 3);
    }

    #[test]
    fn test_stats_median_odd() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 0);
        c.add(2, 0, 30.0, 0);
        c.add(3, 0, 20.0, 0);
        assert_eq!(c.stats().median, 20.0);
    }

    #[test]
    fn test_stats_median_even() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 0);
        c.add(2, 0, 20.0, 0);
        assert_eq!(c.stats().median, 15.0);
    }

    #[test]
    fn test_stats_min_max() {
        let mut c = Census::new();
        c.add(1, 0, 5.0, 0);
        c.add(2, 0, 50.0, 0);
        c.add(3, 0, -3.0, 0);
        let s = c.stats();
        assert_eq!(s.min, -3.0);
        assert_eq!(s.max, 50.0);
    }

    #[test]
    fn test_stats_stddev() {
        let mut c = Census::new();
        c.add(1, 0, 2.0, 0);
        c.add(2, 0, 4.0, 0);
        c.add(3, 0, 4.0, 0);
        c.add(4, 0, 4.0, 0);
        c.add(5, 0, 5.0, 0);
        c.add(6, 0, 5.0, 0);
        c.add(7, 0, 7.0, 0);
        c.add(8, 0, 9.0, 0);
        let s = c.stats();
        assert!((s.stddev - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_group_stats() {
        let mut c = Census::new();
        c.add(1, 0, 10.0, 0);
        c.add(2, 1, 20.0, 0);
        c.add(3, 0, 30.0, 0);
        let gs = c.group_stats(0);
        assert_eq!(gs.mean, 20.0);
        assert_eq!(gs.count, 2);
        let gs1 = c.group_stats(1);
        assert_eq!(gs1.mean, 20.0);
        assert_eq!(gs1.count, 1);
    }

    #[test]
    fn test_group_count() {
        let mut c = Census::new();
        c.add(1, 0, 1.0, 0);
        c.add(2, 0, 2.0, 0);
        c.add(3, 1, 3.0, 0);
        assert_eq!(c.group_count(0), 2);
        assert_eq!(c.group_count(1), 1);
        assert_eq!(c.group_count(5), 0);
    }

    #[test]
    fn test_top_n() {
        let mut c = Census::new();
        c.add(1, 0, 5.0, 0);
        c.add(2, 0, 10.0, 0);
        c.add(3, 0, 1.0, 0);
        let top = c.top_n(2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].metric, 10.0);
        assert_eq!(top[1].metric, 5.0);
    }

    #[test]
    fn test_bottom_n() {
        let mut c = Census::new();
        c.add(1, 0, 5.0, 0);
        c.add(2, 0, 10.0, 0);
        c.add(3, 0, 1.0, 0);
        let bot = c.bottom_n(2);
        assert_eq!(bot.len(), 2);
        assert_eq!(bot[0].metric, 1.0);
        assert_eq!(bot[1].metric, 5.0);
    }

    #[test]
    fn test_percentile() {
        let mut c = Census::new();
        for i in 1..=100u16 {
            c.add(i, 0, i as f64, 0);
        }
        assert_eq!(c.percentile(0.0), 1.0);
        assert_eq!(c.percentile(0.5), 50.0);
        assert_eq!(c.percentile(1.0), 100.0);
        assert_eq!(c.percentile(0.25), 25.0);
    }

    #[test]
    fn test_trend() {
        let mut c = Census::new();
        assert_eq!(c.trend(), 0.0); // no history
        c.record_aggregate(100.0);
        assert_eq!(c.trend(), 0.0); // single point
        c.record_aggregate(200.0);
        assert_eq!(c.trend(), 1.0); // 100% rise
        c.record_aggregate(50.0);
        assert_eq!(c.trend(), -0.5); // 50% decline
    }

    #[test]
    fn test_outliers() {
        let mut c = Census::new();
        for i in 0..20 {
            c.add(i, 0, 10.0 + (i as f64 % 3.0), 0);
        }
        c.add(100, 0, 1000.0, 0);
        let outliers = c.outliers(2.0);
        assert!(!outliers.is_empty());
        assert!(outliers.iter().any(|o| o.id == 100));
    }

    #[test]
    fn test_empty_stats() {
        let c = Census::new();
        let s = c.stats();
        assert_eq!(s.count, 0);
        assert_eq!(s.mean, 0.0);
    }

    #[test]
    fn test_outliers_empty() {
        let c = Census::new();
        assert!(c.outliers(1.0).is_empty());
    }

    #[test]
    fn test_percentile_empty() {
        let c = Census::new();
        assert_eq!(c.percentile(0.5), 0.0);
    }
}
