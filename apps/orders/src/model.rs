//! Plain data and logic. No Leptos in here, so it is trivial to unit-test.

use serde::{Deserialize, Serialize};
use ui_kit::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OrderStatus {
    Pending,
    Paid,
    Shipped,
    Cancelled,
}

impl OrderStatus {
    pub const ALL: [OrderStatus; 4] =
        [OrderStatus::Pending, OrderStatus::Paid, OrderStatus::Shipped, OrderStatus::Cancelled];

    pub fn label(self) -> &'static str {
        match self {
            OrderStatus::Pending => "Pending",
            OrderStatus::Paid => "Paid",
            OrderStatus::Shipped => "Shipped",
            OrderStatus::Cancelled => "Cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.label() == value)
    }

    pub fn tone(self) -> Tone {
        match self {
            OrderStatus::Pending => Tone::Warning,
            OrderStatus::Paid => Tone::Success,
            OrderStatus::Shipped => Tone::Info,
            OrderStatus::Cancelled => Tone::Danger,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub id: u32,
    pub customer: String,
    pub amount_cents: u64,
    pub status: OrderStatus,
    /// ISO date, `YYYY-MM-DD`.
    pub date: String,
}

/// Case-insensitive search over customer and id, plus an optional status filter.
pub fn filter_orders(orders: &[Order], query: &str, status: Option<OrderStatus>) -> Vec<Order> {
    let needle = query.trim().to_lowercase();
    orders
        .iter()
        .filter(|order| status.is_none_or(|wanted| order.status == wanted))
        .filter(|order| {
            needle.is_empty()
                || order.customer.to_lowercase().contains(&needle)
                || order.id.to_string().contains(&needle)
        })
        .cloned()
        .collect()
}

pub fn total_pages(items: usize, per_page: usize) -> usize {
    items.div_ceil(per_page.max(1)).max(1)
}

/// `page` is 1-based and clamped into range.
pub fn page_slice<T: Clone>(items: &[T], page: usize, per_page: usize) -> Vec<T> {
    let page = page.clamp(1, total_pages(items.len(), per_page));
    let start = (page - 1) * per_page;
    items.iter().skip(start).take(per_page).cloned().collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormErrors {
    pub customer: Option<String>,
    pub amount: Option<String>,
}

impl FormErrors {
    pub fn is_empty(&self) -> bool {
        self.customer.is_none() && self.amount.is_none()
    }
}

/// Validates the "new order" form. Returns the trimmed customer and the amount in cents.
pub fn validate_new_order(customer: &str, amount: &str) -> Result<(String, u64), FormErrors> {
    let mut errors = FormErrors::default();

    let customer = customer.trim();
    if customer.is_empty() {
        errors.customer = Some("Customer name is required".into());
    } else if customer.chars().count() > 60 {
        errors.customer = Some("Keep the name under 60 characters".into());
    }

    let cents = match amount.trim().replace(',', "").parse::<f64>() {
        Ok(value) if value.is_finite() && value > 0.0 && value <= 1_000_000.0 => {
            Some((value * 100.0).round() as u64)
        }
        Ok(_) => {
            errors.amount = Some("Amount must be between 0.01 and 1,000,000".into());
            None
        }
        Err(_) => {
            errors.amount = Some("Enter the amount as a number, e.g. 249.99".into());
            None
        }
    };

    match (errors.is_empty(), cents) {
        (true, Some(cents)) => Ok((customer.to_string(), cents)),
        _ => Err(errors),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(id: u32, customer: &str, status: OrderStatus) -> Order {
        Order { id, customer: customer.into(), amount_cents: 1000, status, date: "2026-12-01".into() }
    }

    fn sample() -> Vec<Order> {
        vec![
            order(1001, "Asha Patel", OrderStatus::Paid),
            order(1002, "Rohan Mehta", OrderStatus::Pending),
            order(1003, "Asha Verma", OrderStatus::Shipped),
        ]
    }

    #[test]
    fn filters_by_text_and_status() {
        let orders = sample();
        assert_eq!(filter_orders(&orders, "", None).len(), 3);
        assert_eq!(filter_orders(&orders, "asha", None).len(), 2);
        assert_eq!(filter_orders(&orders, "ASHA", Some(OrderStatus::Paid)).len(), 1);
        assert_eq!(filter_orders(&orders, "1002", None)[0].customer, "Rohan Mehta");
        assert!(filter_orders(&orders, "zzz", None).is_empty());
    }

    #[test]
    fn paginates_and_clamps() {
        let items: Vec<u32> = (1..=10).collect();
        assert_eq!(total_pages(10, 4), 3);
        assert_eq!(total_pages(0, 4), 1);
        assert_eq!(page_slice(&items, 1, 4), vec![1, 2, 3, 4]);
        assert_eq!(page_slice(&items, 3, 4), vec![9, 10]);
        assert_eq!(page_slice(&items, 99, 4), vec![9, 10]);
        assert_eq!(page_slice(&items, 0, 4), vec![1, 2, 3, 4]);
    }

    #[test]
    fn validates_new_orders() {
        assert_eq!(validate_new_order("  Asha  ", "249.99").unwrap(), ("Asha".to_string(), 24_999));
        assert_eq!(validate_new_order("Asha", "1,200").unwrap().1, 120_000);

        let err = validate_new_order("", "abc").unwrap_err();
        assert!(err.customer.is_some() && err.amount.is_some());
        assert!(validate_new_order("Asha", "0").unwrap_err().amount.is_some());
        assert!(validate_new_order("Asha", "-5").unwrap_err().amount.is_some());
        assert!(validate_new_order("Asha", "NaN").unwrap_err().amount.is_some());
        assert!(validate_new_order(&"x".repeat(61), "5").unwrap_err().customer.is_some());
    }

    #[test]
    fn status_round_trips() {
        for status in OrderStatus::ALL {
            assert_eq!(OrderStatus::parse(status.label()), Some(status));
        }
        assert_eq!(OrderStatus::parse("nope"), None);
    }
}
