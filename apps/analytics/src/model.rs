use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DayStat {
    /// ISO date, `YYYY-MM-DD`.
    pub date: String,
    pub revenue_cents: u64,
    pub visits: u64,
    pub orders: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    pub revenue_cents: u64,
    pub visits: u64,
    pub orders: u64,
    /// Orders per 100 visits.
    pub conversion_percent: f64,
}

/// The last `days` entries (or fewer if there is less data).
pub fn last_days(stats: &[DayStat], days: usize) -> &[DayStat] {
    &stats[stats.len().saturating_sub(days)..]
}

pub fn totals(stats: &[DayStat]) -> Totals {
    let revenue_cents = stats.iter().map(|d| d.revenue_cents).sum();
    let visits: u64 = stats.iter().map(|d| d.visits).sum();
    let orders: u64 = stats.iter().map(|d| d.orders).sum();
    let conversion_percent = if visits == 0 { 0.0 } else { orders as f64 * 100.0 / visits as f64 };
    Totals { revenue_cents, visits, orders, conversion_percent }
}

/// `"2026-12-09"` -> `"12-09"` for compact chart labels.
pub fn short_date(date: &str) -> String {
    date.split_once('-').map(|(_, rest)| rest.to_string()).unwrap_or_else(|| date.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str, revenue_cents: u64, visits: u64, orders: u64) -> DayStat {
        DayStat { date: date.into(), revenue_cents, visits, orders }
    }

    #[test]
    fn takes_the_most_recent_days() {
        let stats = vec![day("2026-12-01", 1, 1, 1), day("2026-12-02", 2, 2, 2), day("2026-12-03", 3, 3, 3)];
        assert_eq!(last_days(&stats, 2).len(), 2);
        assert_eq!(last_days(&stats, 2)[0].date, "2026-12-02");
        assert_eq!(last_days(&stats, 99).len(), 3);
        assert!(last_days(&[], 5).is_empty());
    }

    #[test]
    fn sums_and_computes_conversion() {
        let stats = vec![day("a", 1000, 100, 5), day("b", 3000, 300, 7)];
        let t = totals(&stats);
        assert_eq!((t.revenue_cents, t.visits, t.orders), (4000, 400, 12));
        assert!((t.conversion_percent - 3.0).abs() < 1e-9);
        assert_eq!(totals(&[]).conversion_percent, 0.0);
    }

    #[test]
    fn shortens_dates() {
        assert_eq!(short_date("2026-12-09"), "12-09");
        assert_eq!(short_date("oops"), "oops");
    }
}
