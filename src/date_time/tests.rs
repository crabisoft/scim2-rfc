use super::*;

#[test]
fn rejects_a_text_that_is_not_an_xsd_date_time() {
    let texts = [
        "not a date",
        "2011-05-13",
        "2011-05-13T04:42Z",
        "2011-5-13T04:42:34Z",
        "2011-05-13T4:42:34Z",
        "+2011-05-13T04:42:34Z",
        " 2011-05-13T04:42:34Z",
        "2011-05-13T04:42:34.Z",
        "2011-05-13T04:42:34+0200",
        "2011-05-13T04:42:34+02:00:00",
        "2011-05-13T04:42:34+14:01",
        "2011-05-13T04:42:60Z",
        "2011-02-30T04:42:34Z",
    ];

    for text in texts {
        assert_eq!(parse_date_time(text), None, "{text}");
    }
}

#[test]
fn reads_an_offset_of_at_most_fourteen_hours() {
    let read = |text: &str| parse_date_time(text).map(|time| time.to_string());

    assert_eq!(
        read("2011-05-13T04:42:34+14:00"),
        Some("2011-05-12T14:42:34Z".to_owned())
    );
    assert_eq!(
        read("2011-05-13T04:42:34-14:00"),
        Some("2011-05-13T18:42:34Z".to_owned())
    );
}
