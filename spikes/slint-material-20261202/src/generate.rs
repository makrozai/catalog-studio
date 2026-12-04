#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorkbookSummary {
    pub tabs: usize,
    pub products: usize,
    pub warnings: usize,
}

pub fn xlsx_filter() -> (&'static str, &'static [&'static str]) {
    ("Excel workbook", &["xlsx"])
}

pub fn clamp_selected(selected: isize, count: usize) -> usize {
    if count == 0 || selected < 0 {
        return 0;
    }
    let selected = selected as usize;
    if selected >= count {
        count - 1
    } else {
        selected
    }
}
