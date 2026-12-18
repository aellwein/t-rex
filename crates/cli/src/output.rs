//! Plain-text output: aligned tables and small formatting helpers.

/// Prints rows under a header, each column padded to its widest cell.
pub fn table(headers: &[&str], rows: &[Vec<String>]) {
    print!("{}", render(headers, rows));
}

/// The text of a table: the header, then one line per row. Each column is padded to its widest cell, and trailing spaces are removed.
pub fn render(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let header: Vec<String> = headers.iter().map(|h| h.to_string()).collect();
    let mut text = line(&header, &widths);
    for row in rows {
        text.push_str(&line(row, &widths));
    }
    text
}

/// One line of a table, padding each cell to its column width. Trailing spaces are removed.
fn line(cells: &[String], widths: &[usize]) -> String {
    let cells: Vec<String> = cells
        .iter()
        .zip(widths)
        .map(|(cell, width)| format!("{cell:<width$}"))
        .collect();
    format!("{}\n", cells.join("  ").trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|c| c.to_string()).collect()
    }

    #[test]
    fn columns_are_padded_to_the_widest_cell() {
        let text = render(
            &["Name", "Hours"],
            &[row(&["Website", "7.5"]), row(&["A", "12"])],
        );
        assert_eq!(text, "Name     Hours\nWebsite  7.5\nA        12\n");
    }

    #[test]
    fn trailing_spaces_are_removed() {
        let text = render(&["Name", "Note"], &[row(&["Website", ""])]);
        assert_eq!(text, "Name     Note\nWebsite\n");
    }

    #[test]
    fn widths_count_characters_not_bytes() {
        let text = render(&["Name"], &[row(&["Zürich"]), row(&["Bern"])]);
        assert_eq!(text, "Name\nZürich\nBern\n");
    }

    #[test]
    fn a_table_without_rows_has_only_the_header() {
        assert_eq!(render(&["ID", "Name"], &[]), "ID  Name\n");
    }
}
