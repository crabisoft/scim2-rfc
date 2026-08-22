use super::*;

#[test]
fn clamps_zero_start_index_to_one() {
    let page = page(Some(0), Some(25));

    assert_eq!(page.start_index(), 1);
    assert_eq!(page.zero_based_offset(), 0);
}

#[test]
fn skips_resources_before_start_index() {
    let page = page(Some(3), Some(25));

    assert_eq!(page.start_index(), 3);
    assert_eq!(page.zero_based_offset(), 2);
}

#[test]
fn clamps_negative_start_index_to_one() {
    let page = page(Some(-5), Some(25));

    assert_eq!(page.start_index(), 1);
}

#[test]
fn keeps_requested_count_below_max_page_size() {
    let page = page(Some(1), Some(25));

    assert_eq!(page.count(), 25);
}

#[test]
fn caps_count_to_max_page_size() {
    let page = page(Some(1), Some(5000));

    assert_eq!(page.count(), 100);
}

#[test]
fn clamps_negative_count_to_zero() {
    let page = page(Some(1), Some(-5));

    assert_eq!(page.count(), 0);
}

#[test]
fn preserves_zero_count_for_total_results_probe() {
    let page = page(Some(1), Some(0));

    assert_eq!(page.count(), 0);
}

#[test]
fn defaults_count_to_default_page_size() {
    let sizes = PageSizes {
        default_page_size: 20,
        max_page_size: 100,
    };

    let page = PageQuery::new(Some(1), None, sizes);

    assert_eq!(page.count(), 20);
}

#[test]
fn caps_default_page_size_to_max_page_size() {
    let sizes = PageSizes {
        default_page_size: 200,
        max_page_size: 100,
    };

    let page = PageQuery::new(Some(1), None, sizes);

    assert_eq!(page.count(), 100);
}

fn page(start_index: Option<i64>, count: Option<i64>) -> PageQuery {
    let sizes = PageSizes {
        default_page_size: 20,
        max_page_size: 100,
    };
    PageQuery::new(start_index, count, sizes)
}
