//! The weeks of a calendar.

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

/// The day at the beginning of the first week of a month. `month` is its first day.
pub fn first_cell(month: Date, first: Weekday) -> Date {
    let before = (month.weekday().to_monday_zero_offset() - first.to_monday_zero_offset()).rem_euclid(7);
    month.checked_sub(before.days()).unwrap_or(month)
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Weekday, date};

    use super::first_cell;

    #[test]
    fn a_month_begins_in_its_first_week() {
        // The first of December 2026 is a Tuesday, and that of March 2026 a Sunday.
        assert_eq!(first_cell(date(2026, 12, 1), Weekday::Monday), date(2026, 11, 30));
        assert_eq!(first_cell(date(2026, 12, 1), Weekday::Sunday), date(2026, 11, 29));
        assert_eq!(first_cell(date(2026, 12, 1), Weekday::Saturday), date(2026, 11, 28));
        assert_eq!(first_cell(date(2026, 3, 1), Weekday::Sunday), date(2026, 3, 1));
        assert_eq!(first_cell(date(2026, 3, 1), Weekday::Monday), date(2026, 2, 23));
    }
}
