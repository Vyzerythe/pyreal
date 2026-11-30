//! Vendor quantity, price and purse lines.

use pyreal_client_contract::view::ShopCurrency;

/// An amount of money: `1,234p` in pyreals, or `10 Ancient Mhoire Coins` in a vendor's currency.
#[must_use]
pub fn amount(value: i32, currency: Option<&ShopCurrency>) -> String {
    let n = crate::appraisal::insert_commas(value);
    let Some(c) = currency else {
        return format!("{n}p");
    };
    let name = match &c.name {
        Some(one) if value == 1 => one.as_str(),
        _ if c.plural_name.is_empty() => "of the shop's currency",
        _ => c.plural_name.as_str(),
    };
    format!("{n} {name}")
}

#[must_use]
pub fn transaction_line(
    verb: &str,
    items: i32,
    value: i32,
    currency: Option<&ShopCurrency>,
) -> String {
    let noun = if items == 1 { "item" } else { "items" };
    format!("{verb} {items} {noun} worth {}", amount(value, currency))
}

#[must_use]
pub fn purse_line(total_value: i32, currency: Option<&ShopCurrency>) -> String {
    format!("You have {}", amount(total_value, currency))
}

#[must_use]
pub fn item_name_line(name: &str, plural: Option<&str>, split_size: u32) -> String {
    if split_size > 1 {
        format!("{split_size} {}", plural.unwrap_or(name))
    } else {
        name.to_string()
    }
}

#[must_use]
pub fn item_cost_line(
    price: i32,
    total_value: i32,
    split_size: u32,
    currency: Option<&ShopCurrency>,
) -> String {
    let verb = if split_size > 1 { "cost" } else { "costs" };
    format!(
        "{verb} {} (you have {})",
        amount(price, currency),
        amount(total_value, currency)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coins(held: i32, name: Option<&str>) -> ShopCurrency {
        ShopCurrency {
            wcid: 23_400,
            name: name.map(str::to_owned),
            plural_name: "Ancient Mhoire Coins".into(),
            held,
        }
    }

    #[test]
    fn a_pyreal_shop_s_lines_count_pyreals() {
        assert_eq!(purse_line(1_033_306, None), "You have 1,033,306p");
        assert_eq!(
            item_cost_line(10, 1_033_306, 1, None),
            "costs 10p (you have 1,033,306p)"
        );
        assert_eq!(
            transaction_line("Buying", 2, 1_500, None),
            "Buying 2 items worth 1,500p"
        );
    }

    #[test]
    fn an_alternate_currency_shop_s_lines_name_its_currency() {
        let c = coins(12, Some("Ancient Mhoire Coin"));
        assert_eq!(
            purse_line(c.held, Some(&c)),
            "You have 12 Ancient Mhoire Coins"
        );
        assert_eq!(
            item_cost_line(10, c.held, 1, Some(&c)),
            "costs 10 Ancient Mhoire Coins (you have 12 Ancient Mhoire Coins)"
        );
        assert_eq!(
            transaction_line("Buying", 1, 1, Some(&c)),
            "Buying 1 item worth 1 Ancient Mhoire Coin"
        );
        assert_eq!(amount(1_500, Some(&c)), "1,500 Ancient Mhoire Coins");
    }

    #[test]
    fn one_of_a_currency_the_player_has_none_of_keeps_the_server_s_name() {
        let c = coins(0, None);
        assert_eq!(amount(1, Some(&c)), "1 Ancient Mhoire Coins");
        let unnamed = ShopCurrency {
            plural_name: String::new(),
            ..c
        };
        assert_eq!(amount(3, Some(&unnamed)), "3 of the shop's currency");
    }
}
