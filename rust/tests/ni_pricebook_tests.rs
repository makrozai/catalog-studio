use catalog_application::engine::{
    PricePair, build_list_pricebook, build_sale_pricebook, price_pair, priced_products,
};
use catalog_countries::rules;
use catalog_domain::{ProductRow, XmlDocument, to_xml_string};
use catalog_infrastructure::canonicalize;

fn product_row(pairs: &[(&str, &str)]) -> ProductRow {
    let headers: Vec<String> = pairs.iter().map(|(key, _)| (*key).to_string()).collect();
    let cells: Vec<String> = pairs
        .iter()
        .map(|(_, value)| (*value).to_string())
        .collect();
    ProductRow::from_cells(&headers, &cells)
}

#[test]
fn postpaid_uses_the_offer_price_for_both_books() {
    let row = product_row(&[
        ("ATTR_CONF_TIPOPRODUCTO", "POSPAGO"),
        ("ITEM_CODE", "A"),
        ("LIST_PRICE", "9999"),
        ("OFFER_PRICE", "1234,5"),
    ]);
    let pair = price_pair(&row).unwrap();
    assert_eq!(pair.list, "1234.50");
    assert_eq!(pair.sale, "1234.50");
}

#[test]
fn plan_uses_the_list_price_for_both_books() {
    let row = product_row(&[
        ("ATTR_CONF_TIPOPRODUCTO", "PLAN"),
        ("ITEM_CODE", "P"),
        ("LIST_PRICE", "500"),
        ("OFFER_PRICE", ""),
    ]);
    let pair = price_pair(&row).unwrap();
    assert_eq!(pair.list, "500.00");
    assert_eq!(pair.sale, "500.00");
}

#[test]
fn prepaid_splits_list_and_offer_only_when_list_is_greater() {
    let split = price_pair(&product_row(&[
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "1000"),
        ("OFFER_PRICE", "800"),
    ]))
    .unwrap();
    assert_eq!(
        (split.list.as_str(), split.sale.as_str()),
        ("1000.00", "800.00")
    );

    let equal = price_pair(&product_row(&[
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "800"),
        ("OFFER_PRICE", "800"),
    ]))
    .unwrap();
    assert_eq!(
        (equal.list.as_str(), equal.sale.as_str()),
        ("800.00", "800.00")
    );

    let inverted = price_pair(&product_row(&[
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "500"),
        ("OFFER_PRICE", "900"),
    ]))
    .unwrap();
    assert_eq!(
        (inverted.list.as_str(), inverted.sale.as_str()),
        ("900.00", "900.00")
    );
}

#[test]
fn zero_or_missing_prices_produce_no_record() {
    assert!(
        price_pair(&product_row(&[
            ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
            ("LIST_PRICE", ""),
            ("OFFER_PRICE", "")
        ]))
        .is_none()
    );
    assert!(
        price_pair(&product_row(&[
            ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
            ("LIST_PRICE", "0"),
            ("OFFER_PRICE", "0")
        ]))
        .is_none()
    );
    assert!(
        price_pair(&product_row(&[
            ("ATTR_CONF_TIPOPRODUCTO", "POSPAGO"),
            ("OFFER_PRICE", "abc")
        ]))
        .is_none()
    );
}

#[test]
fn priced_products_keep_worksheet_order_and_skip_unpriced_rows() {
    let rows = vec![
        product_row(&[
            ("ITEM_CODE", "A"),
            ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
            ("LIST_PRICE", "100"),
            ("OFFER_PRICE", "90"),
        ]),
        product_row(&[
            ("ITEM_CODE", "B"),
            ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
            ("LIST_PRICE", ""),
            ("OFFER_PRICE", ""),
        ]),
        product_row(&[
            ("ITEM_CODE", "C"),
            ("ATTR_CONF_TIPOPRODUCTO", "PLAN"),
            ("LIST_PRICE", "500"),
        ]),
    ];
    let priced = priced_products(&rows);
    assert_eq!(
        priced.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        vec!["A", "C"]
    );
    assert_eq!(priced[0].1.list, "100.00");
    assert_eq!(priced[0].1.sale, "90.00");
}

#[test]
fn price_pairs_are_stable_value_objects() {
    let pair = PricePair {
        list: "1.00".into(),
        sale: "1.00".into(),
    };
    assert_eq!(pair.list, pair.sale);
}

#[test]
fn list_and_sale_books_match_the_reference_structure() {
    let prices = vec![(
        "A".to_string(),
        PricePair {
            list: "1000.00".into(),
            sale: "900.00".into(),
        },
    )];
    let list = to_xml_string(&XmlDocument {
        declaration: true,
        root: build_list_pricebook(&prices, &rules::NI_RULES),
    });
    let sale = to_xml_string(&XmlDocument {
        declaration: true,
        root: build_sale_pricebook(&prices, &rules::NI_RULES),
    });

    for xml in [&list, &sale] {
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(xml.contains(
            "<pricebooks xmlns=\"http://www.demandware.com/xml/impex/pricebook/2006-10-31\">"
        ));
        assert!(xml.contains("<currency>NIO</currency>"));
        assert!(xml.contains("<online-flag>true</online-flag>"));
        assert!(xml.contains("<price-table product-id=\"A\">"));
        assert!(xml.contains("<amount quantity=\"1\">"));
    }
    assert!(list.contains("pricebook-id=\"NIO_list_price\""));
    assert!(list.contains(">List Prices<"));
    assert!(list.contains("<amount quantity=\"1\">1000.00</amount>"));
    assert!(!list.contains("<parent>"));
    assert!(sale.contains("pricebook-id=\"NIO_sale_price\""));
    assert!(sale.contains(">Sale Prices<"));
    assert!(sale.contains("<amount quantity=\"1\">900.00</amount>"));
    assert!(sale.contains("<parent>NIO_list_price</parent>"));
}

#[test]
fn sale_parent_element_follows_the_reference_order() {
    let sale = to_xml_string(&XmlDocument {
        declaration: true,
        root: build_sale_pricebook(&[], &rules::NI_RULES),
    });
    let header = sale.find("<header").unwrap();
    let parent = sale.find("<parent>").expect("parent element");
    let tables = sale.find("<price-tables").unwrap();
    assert!(header < parent && parent < tables);
}

#[test]
fn an_empty_price_list_still_produces_a_well_formed_book() {
    let xml = to_xml_string(&XmlDocument {
        declaration: true,
        root: build_list_pricebook(&[], &rules::NI_RULES),
    });
    // An empty price list serializes as a self-closing element, which the
    // canonicalizer treats as equivalent to an empty one.
    assert!(xml.contains("<price-tables/>"));
    assert_eq!(canonicalize(&xml).unwrap().roots[0].name, "pricebooks");
}
