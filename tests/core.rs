use prism::{Pane, SortBy, format_bytes, percent_to_ratio};

#[test]
fn format_bytes_picks_the_right_unit() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1024), "1.0 KB");
    assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
    assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
}

#[test]
fn sort_by_toggle_alternates() {
    assert_eq!(SortBy::Cpu.toggle(), SortBy::Memory);
    assert_eq!(SortBy::Memory.toggle(), SortBy::Cpu);
}

#[test]
fn pane_next_cycles_in_order() {
    let order = [Pane::Cpu, Pane::Memory, Pane::Processes];
    let mut p = order[0];
    for expected in &order {
        assert_eq!(p, *expected);
        p = p.next();
    }
    assert_eq!(p, Pane::Cpu);
}

#[test]
fn percent_to_ratio_clamps_to_unit_interval() {
    assert_eq!(percent_to_ratio(0.0), 0.0);
    assert_eq!(percent_to_ratio(50.0), 0.5);
    assert_eq!(percent_to_ratio(100.0), 1.0);
    assert_eq!(percent_to_ratio(150.0), 1.0);
    assert_eq!(percent_to_ratio(-10.0), 0.0);
}
