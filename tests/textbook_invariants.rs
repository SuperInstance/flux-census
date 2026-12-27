use flux_census::Census;

#[test]
fn population_variance_and_percentile_conventions() {
    let mut c = Census::new();
    for (i, m) in [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0].iter().enumerate() {
        c.add(i as u16, 0, *m, 0);
    }
    let s = c.stats();
    assert_eq!((s.mean, s.median, s.stddev), (5.0, 4.5, 2.0));
    // Truncated nearest-rank: floor(0.5 * 7) = 3.
    assert_eq!(c.percentile(0.5), 4.0);
    assert_eq!(c.percentile(1.0), 9.0);
    assert_eq!(c.percentile(0.0), 2.0);
}

#[test]
fn nan_metric_sorts_without_panicking() {
    let mut c = Census::new();
    c.add(1, 0, f64::NAN, 0);
    c.add(2, 0, 1.0, 0);
    assert_eq!(c.top_n(1)[0].id, 1); // NaN above +inf in total order
    assert!(c.stats().mean.is_nan());
}

#[test]
fn empty_and_trend_sentinels() {
    let mut c = Census::new();
    assert_eq!(c.stats().count, 0);
    assert_eq!(c.trend(), 0.0);
    c.record_aggregate(0.0);
    c.record_aggregate(5.0);
    assert_eq!(c.trend(), 0.0); // zero first aggregate
}
