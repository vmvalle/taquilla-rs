//! A walk through chapter 00: `cargo run -p taquilla-basics --example tour`.

use taquilla_basics::enums::{SaleError, TicketKind, cheapest_message, parse_kind};
use taquilla_basics::structs::{SalesByChannel, Venue};
use taquilla_basics::traits::{Merchandise, Priced, Ticket, basket_total};
use taquilla_basics::{control_flow, functions, text, types, variables};

fn main() {
    println!("== {} ==", variables::BOX_OFFICE_NAME);

    // Variables and types.
    let rows = [20, 22, 24];
    println!("Seats in the venue: {}", variables::total_seats(&rows));
    println!("Typed \" 3 \" -> {:?}", variables::parse_quantity(" 3 "));
    println!("Seat {}", types::seat_label(('F', 12)));
    let (total, best) = types::weekly_summary(&[120, 80, 95, 110, 300, 450, 200]);
    println!("Week: {total} tickets, best day #{best}");
    println!("Average rating: {:?}", types::average_rating(&[5, 4, 4, 3]));

    // Functions and control flow.
    let (subtotal, fees, order) = functions::order_total(4_500, 2);
    println!("Order: {subtotal} + {fees} fees = {order} cents");
    println!("A 70-year-old is a {}", control_flow::age_band(70));
    println!("Row F: {:?}", control_flow::row_labels('F', 4));
    println!(
        "First free seat: {:?}",
        control_flow::first_free_seat(&[true, true, false])
    );

    // Text.
    println!("{}", text::ticket_line("El lago de los cisnes", "F-12"));
    println!("Initials: {}", text::initials("el lago de los cisnes"));

    // Structs, enums and traits.
    let mut venue = Venue::new("Sala Galileo", 3);
    for quantity in [2, 0, 5] {
        match venue.sell(quantity) {
            Ok(left) => println!("Sold {quantity}, {left} left"),
            Err(SaleError::ZeroQuantity) => println!("Nothing to sell"),
            Err(error) => println!("Sale refused: {error}"),
        }
    }
    println!("{venue}");

    let mut sales = SalesByChannel::default();
    sales.online += 2;
    sales.box_office += 1;
    println!("{sales:?} -> {} in total", sales.total());

    let kind = parse_kind("reduced:9").unwrap_or(TicketKind::General);
    let ticket = Ticket {
        base_cents: 2_000,
        kind,
    };
    let programme = Merchandise {
        name: "Programme".to_owned(),
        cents: 500,
    };
    let basket: [&dyn Priced; 2] = [&ticket, &programme];
    println!("{kind:?} ticket: {} cents", ticket.price_cents());
    println!("Basket: {} cents", basket_total(&basket));
    println!("{}", cheapest_message(&[4_500, 2_550]));
}
