//! Moving the keyboard through rows of results (features/0013) — the quick
//! switcher's rows and the search page's grid: Left and Right along a row,
//! Down and Up to the row below and above keeping the column (as far as
//! that row reaches), Tab and Shift+Tab through them in order. Up from the
//! top row and Shift+Tab from the first leave the results — back to the
//! field above them.
//!
//! Only the arithmetic: a screen reads the keys, keeps where the keyboard
//! is, and draws it.

/// A move of the keyboard through the results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
    /// Tab: the next result in order.
    Next,
    /// Shift+Tab: the one before.
    Back,
}

/// Where the keyboard goes from result `at` (`None`: the field) on `step`,
/// in rows `lengths` long: `None` back to the field. Left and Right stay on
/// the row; Down and Up keep the column as far as the other row reaches;
/// Up from the top row and Shift+Tab from the first result go to the field.
pub fn moved(lengths: &[usize], at: Option<usize>, step: Step) -> Option<usize> {
    let total: usize = lengths.iter().sum();
    let Some(at) = at else {
        return matches!(step, Step::Down | Step::Next)
            .then_some(0)
            .filter(|_| total > 0);
    };
    // Which row and column `at` is in, and where each row starts.
    let starts: Vec<usize> = lengths
        .iter()
        .scan(0, |start, length| {
            let here = *start;
            *start += length;
            Some(here)
        })
        .collect();
    let row = starts.iter().rposition(|&start| start <= at).unwrap_or(0);
    let column = at - starts[row];
    let in_row = |row: usize| starts[row] + column.min(lengths[row].saturating_sub(1));
    let forward = match step {
        Step::Right => column + 1 < lengths[row],
        Step::Next => at + 1 < total,
        _ => false,
    };
    let to_field = matches!((step, row, at), (Step::Up, 0, _) | (Step::Back, _, 0));
    if to_field {
        return None;
    }
    Some(match step {
        Step::Left => at - column.min(1),
        Step::Back => at - 1,
        Step::Right | Step::Next if forward => at + 1,
        Step::Down if row + 1 < lengths.len() => in_row(row + 1),
        Step::Up => in_row(row - 1),
        Step::Right | Step::Down | Step::Next => at,
    })
}
