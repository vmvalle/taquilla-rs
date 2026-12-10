//! Pricing policies: one trait, one implementation per kind of show.
//!
//! # Static or dynamic dispatch?
//!
//! * A **generic** (`fn total<P: PricingPolicy>(p: &P, ..)`) is compiled once
//!   per concrete type (*monomorphization*): direct calls the optimizer can
//!   inline. Use it when the type is known where the code is written.
//! * A **trait object** (`&dyn PricingPolicy`, `Box<dyn PricingPolicy>`) is
//!   a pointer plus a table of functions (*vtable*): one indirect call, but
//!   values of different types can live in the same collection. Use it when
//!   the choice happens at run time, like [`Policies`], keyed by show kind.

use std::collections::HashMap;

use crate::error::BookingError;
use crate::money::Money;
use crate::show::ShowKind;

/// 100 % in basis points.
pub const FULL_BP: u32 = 10_000;

/// What a policy needs to know to price one ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceRequest {
    /// Base price of the zone or seat.
    pub base: Money,
    /// Occupancy of the session in basis points (`0..=10_000`).
    pub occupancy_bp: u32,
    /// Number of sessions bought together (season passes).
    pub sessions: u32,
}

/// How a kind of show prices its tickets.
pub trait PricingPolicy {
    /// Price of a single ticket.
    fn unit_price(&self, request: &PriceRequest) -> Money;

    /// Price of `quantity` tickets, or `None` on overflow. A *default
    /// method*: implementors get it for free and may override it.
    fn price_for(&self, request: &PriceRequest, quantity: u32) -> Option<Money> {
        self.unit_price(request).checked_mul(quantity)
    }
}

/// Same price always (cinema: fixed per room and day).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FixedPrice;

impl PricingPolicy for FixedPrice {
    fn unit_price(&self, request: &PriceRequest) -> Money {
        request.base
    }
}

/// Price grows linearly with occupancy (concerts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicPrice {
    /// Surcharge with a full venue, in basis points (5 000 = +50 %).
    pub max_surcharge_bp: u32,
}

impl PricingPolicy for DynamicPrice {
    fn unit_price(&self, request: &PriceRequest) -> Money {
        let occupancy = u64::from(request.occupancy_bp.min(FULL_BP));
        // surcharge_bp = max_surcharge × occupancy / 100 %; fits in u32
        // because occupancy <= 10 000.
        let surcharge_bp = u64::from(self.max_surcharge_bp) * occupancy / u64::from(FULL_BP);
        let surcharge_bp = u32::try_from(surcharge_bp).unwrap_or(u32::MAX);
        request.base + request.base.percent_bp(surcharge_bp)
    }
}

/// Discount when buying several sessions at once (sports season passes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeasonPassPrice {
    /// Discount in basis points (2 000 = -20 %).
    pub discount_bp: u32,
    /// Minimum number of sessions for the discount to apply.
    pub min_sessions: u32,
}

impl PricingPolicy for SeasonPassPrice {
    fn unit_price(&self, request: &PriceRequest) -> Money {
        if request.sessions >= self.min_sessions {
            let discount = request.base.percent_bp(self.discount_bp.min(FULL_BP));
            Money::from_cents(request.base.cents() - discount.cents())
        } else {
            request.base
        }
    }
}

/// Static dispatch: `P` is known at compile time. `?Sized` also admits
/// `dyn PricingPolicy`, so this one function serves both worlds.
pub fn total<P: PricingPolicy + ?Sized>(
    policy: &P,
    request: &PriceRequest,
    quantity: u32,
) -> Option<Money> {
    policy.price_for(request, quantity)
}

/// Dynamic dispatch: the policy is chosen at run time by show kind.
///
/// `Send + Sync` make the boxed policies shareable between threads and async
/// tasks, which the services will need (modules 09 and 10).
pub type Policies = HashMap<ShowKind, Box<dyn PricingPolicy + Send + Sync>>;

/// The policies Taquilla uses by default.
#[must_use]
pub fn default_policies() -> Policies {
    let mut policies: Policies = HashMap::with_capacity(3);
    policies.insert(ShowKind::Cinema, Box::new(FixedPrice));
    policies.insert(
        ShowKind::Concert,
        Box::new(DynamicPrice {
            max_surcharge_bp: 5_000,
        }),
    );
    policies.insert(
        ShowKind::Sports,
        Box::new(SeasonPassPrice {
            discount_bp: 2_000,
            min_sessions: 3,
        }),
    );
    policies
}

/// Total for `quantity` tickets of a show of kind `kind`.
///
/// # Errors
/// [`BookingError::NoPricingPolicy`] if no policy is registered for `kind`,
/// [`BookingError::InvalidQuantity`] for a bad quantity and
/// [`BookingError::AmountOverflow`] if the amount does not fit.
pub fn calculate_total(
    policies: &Policies,
    kind: ShowKind,
    request: &PriceRequest,
    quantity: u32,
) -> Result<Money, BookingError> {
    let quantity = crate::error::validate_quantity(quantity)?;
    let policy = policies
        .get(&kind)
        .ok_or(BookingError::NoPricingPolicy(kind))?;
    // `policy` is `&Box<dyn PricingPolicy + ..>`; `&**policy` is the
    // `&dyn PricingPolicy` inside, which `total` accepts thanks to `?Sized`.
    total(&**policy, request, quantity).ok_or(BookingError::AmountOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn request(base: i64, occupancy_bp: u32, sessions: u32) -> PriceRequest {
        PriceRequest {
            base: Money::from_cents(base),
            occupancy_bp,
            sessions,
        }
    }

    const CONCERT: DynamicPrice = DynamicPrice {
        max_surcharge_bp: 5_000,
    };

    #[test]
    fn dynamic_price_table() {
        // (occupancy, expected unit price) for a 40,00 € base and +50 % max.
        let cases = [(0, 4_000), (5_000, 5_000), (10_000, 6_000), (20_000, 6_000)];
        for (occupancy, expected) in cases {
            assert_eq!(
                CONCERT.unit_price(&request(4_000, occupancy, 1)),
                Money::from_cents(expected),
                "occupancy {occupancy}"
            );
        }
    }

    #[test]
    fn season_pass_applies_from_min_sessions() {
        let pass = SeasonPassPrice {
            discount_bp: 2_000,
            min_sessions: 3,
        };
        assert_eq!(
            pass.unit_price(&request(5_000, 0, 2)),
            Money::from_cents(5_000)
        );
        assert_eq!(
            pass.unit_price(&request(5_000, 0, 3)),
            Money::from_cents(4_000)
        );
    }

    #[test]
    fn generic_and_dyn_give_the_same_result() {
        let req = request(3_000, 8_000, 1);
        let as_dyn: &dyn PricingPolicy = &CONCERT;
        assert_eq!(total(&CONCERT, &req, 2), total(as_dyn, &req, 2));
    }

    #[test]
    fn calculate_total_uses_the_policy_of_the_kind() {
        let policies = default_policies();
        let req = request(1_000, 10_000, 1);
        assert_eq!(
            calculate_total(&policies, ShowKind::Cinema, &req, 2),
            Ok(Money::from_cents(2_000))
        );
        assert_eq!(
            calculate_total(&policies, ShowKind::Concert, &req, 2),
            Ok(Money::from_cents(3_000))
        );
    }

    #[test]
    fn calculate_total_errors() {
        let policies = default_policies();
        assert_eq!(
            calculate_total(&Policies::new(), ShowKind::Cinema, &request(1, 0, 1), 1),
            Err(BookingError::NoPricingPolicy(ShowKind::Cinema))
        );
        assert_eq!(
            calculate_total(&policies, ShowKind::Cinema, &request(i64::MAX, 0, 1), 2),
            Err(BookingError::AmountOverflow)
        );
        assert_eq!(
            calculate_total(&policies, ShowKind::Cinema, &request(1, 0, 1), 0),
            Err(BookingError::InvalidQuantity { max: 8 })
        );
    }

    proptest! {
        /// Dynamic price is never below the base and never above base + max surcharge.
        #[test]
        fn dynamic_price_is_bounded(base in 0i64..10_000_000, occupancy in 0u32..=20_000) {
            let price = CONCERT.unit_price(&request(base, occupancy, 1));
            prop_assert!(price.cents() >= base);
            prop_assert!(price <= Money::from_cents(base) + Money::from_cents(base).percent_bp(5_000));
        }

        /// More occupancy never makes a ticket cheaper.
        #[test]
        fn dynamic_price_is_monotonic(base in 0i64..10_000_000, a in 0u32..=10_000, b in 0u32..=10_000) {
            let (low, high) = (a.min(b), a.max(b));
            prop_assert!(CONCERT.unit_price(&request(base, low, 1)) <= CONCERT.unit_price(&request(base, high, 1)));
        }
    }
}
