use scim2_rfc::{PageQuery, PageSizes};

#[test]
fn builds_the_page_sizes_of_a_service_provider() {
    let sizes = PageSizes::new(20, 100);

    assert_eq!(PageQuery::new(None, None, sizes).count(), 20);
    assert_eq!(PageQuery::new(None, Some(500), sizes).count(), 100);
}
