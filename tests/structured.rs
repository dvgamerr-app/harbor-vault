use harbor_vault::structured::{Card, Details, normalize_year};

#[test]
fn number_changes_detect_the_original_card_brands() {
    for (number, brand) in [
        ("4111 1111 1111 1111", Some("Visa")),
        ("5555555555554444", Some("Mastercard")),
        ("378282246310005", Some("Amex")),
        ("6011111111111117", Some("Discover")),
        ("not-a-number", None),
    ] {
        assert_eq!(Card::brand_for(number), brand);
    }
}
#[test]
fn expiry_year_uses_the_supplied_current_century() {
    for (input, year, expected) in [
        ("28", 2026, "2028"),
        ("2028", 2026, "2028"),
        ("00028", 3107, "3128"),
        ("2.8", 2026, "2028"),
        ("", 2026, ""),
    ] {
        assert_eq!(normalize_year(input, year), expected);
    }
}
#[test]
fn structured_values_round_trip_without_losing_multiline_or_unicode() -> anyhow::Result<()> {
    let mut details = Details::new(harbor_vault::vault::Kind::Identity).unwrap();
    details.set("firstName", "ชื่อ ทดสอบ".into())?;
    details.set("address1", "line one\nline two".into())?;
    let restored: Details = serde_json::from_str(&serde_json::to_string(&details)?)?;
    assert!(details == restored);
    assert_eq!(restored.value("address1"), Some("line one\nline two"));
    assert!(details.set("not-a-field", "rejected".into()).is_err());
    Ok(())
}

#[test]
fn mismatched_types_and_oversized_fields_are_rejected() -> anyhow::Result<()> {
    use harbor_vault::vault::{self, Item, Kind};
    let mut item = Item::new(Kind::Card);
    item.name = "Disposable card".into();
    item.details = Details::new(Kind::Identity);
    assert!(vault::validate(&item).is_err());
    item.details = Details::new(Kind::Card);
    item.details
        .as_mut()
        .unwrap()
        .set("cardholderName", "x".repeat(65537))?;
    assert!(vault::validate(&item).is_err());
    Ok(())
}

#[test]
fn credit_card_number_pipe_matches_source_cases() {
    for (number, brand, expected) in [
        ("4111111111111111", "Visa", "4111 1111 1111 1111"),
        ("378282246310005", "Amex", "3782 822463 10005"),
        ("36259600000004", "Diners Club", "3625 960000 0004"),
        ("6200000000000000003", "UnionPay", "620000 0000000000003"),
        ("4111111111111111", "UnknownBrand", "4111 1111 1111 1111"),
        ("4111-1111-1111-1111", "Visa", "4111 1111 1111 1111"),
        ("4111 1111 1111 1111", "Visa", "4111 1111 1111 1111"),
        ("4111.1111/1111#1111", "Visa", "4111 1111 1111 1111"),
        ("41111111111111115555", "Visa", "4111 1111 1111 1111 5555"),
        ("----", "Visa", "   "),
    ] {
        assert_eq!(Card::format_number(number, brand), expected);
    }
}

#[test]
fn identity_view_composes_name_and_multiline_address() -> anyhow::Result<()> {
    let mut details = Details::new(harbor_vault::vault::Kind::Identity).unwrap();
    for (key, value) in [
        ("title", "Mr"),
        ("firstName", "Ron"),
        ("middleName", " "),
        ("lastName", "Burgundy"),
        ("address1", "2920 Zoo Dr"),
        ("address2", "Suite 2"),
        ("city", "San Diego"),
        ("state", "CA"),
        ("postalCode", "92101"),
        ("country", "United States"),
    ] {
        details.set(key, value.into())?;
    }
    assert_eq!(
        details.copy_value("fullName", 2026).as_deref(),
        Some("Mr Ron Burgundy")
    );
    assert_eq!(
        details.copy_value("address", 2026).as_deref(),
        Some("2920 Zoo Dr\nSuite 2\nSan Diego, CA, 92101\nUnited States")
    );
    details.set("city", "".into())?;
    details.set("postalCode", "".into())?;
    assert!(
        details
            .copy_value("address", 2026)
            .unwrap()
            .contains("-, CA, -")
    );
    Ok(())
}

#[test]
fn card_view_combines_expiry_without_changing_raw_copy() -> anyhow::Result<()> {
    for (month, year, expected) in [
        ("5", "28", "05 / 2028"),
        ("12", "2028", "12 / 2028"),
        ("5", "", "05 / ____"),
        ("", "2028", "__ / 2028"),
        ("", "", ""),
    ] {
        let mut details = Details::new(harbor_vault::vault::Kind::Card).unwrap();
        details.set("expMonth", month.into())?;
        details.set("expYear", year.into())?;
        assert_eq!(
            details.copy_value("expiration", 2026).as_deref(),
            Some(expected)
        );
        assert_eq!(details.value("expYear"), Some(year));
    }
    let mut details = Details::new(harbor_vault::vault::Kind::Card).unwrap();
    details.set("number", "4111-1111-1111-1111".into())?;
    details.set("brand", "Visa".into())?;
    assert_eq!(
        details.display_value("number", 2026).as_deref(),
        Some("4111 1111 1111 1111")
    );
    assert_eq!(
        details.copy_value("number", 2026).as_deref(),
        Some("4111-1111-1111-1111")
    );
    Ok(())
}
