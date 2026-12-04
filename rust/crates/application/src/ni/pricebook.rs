use super::PricePair;
use catalog_countries::rules::Rules;
use catalog_domain::XmlNode;

pub const PRICEBOOK_NAMESPACE: &str = "http://www.demandware.com/xml/impex/pricebook/2006-10-31";
pub const LIST_PRICEBOOK_ID: &str = "NIO_list_price";
pub const SALE_PRICEBOOK_ID: &str = "NIO_sale_price";

/// Which of the pair a given book publishes.
#[derive(Clone, Copy)]
enum PriceSide {
    List,
    Sale,
}

/// `<pricebooks>` for `NIO_list_price`, shaped after the header of the
/// approved `ni-list-price-1-12-2026.xml` reference.
pub fn build_list_pricebook(prices: &[(String, PricePair)], rules: &Rules) -> XmlNode {
    pricebook_document(
        rules.pricebook_list,
        "List Prices",
        None,
        prices,
        PriceSide::List,
        rules,
    )
}

/// `<pricebooks>` for `NIO_sale_price`, shaped after `ni-sale-price-1-12-2026.xml`.
pub fn build_sale_pricebook(prices: &[(String, PricePair)], rules: &Rules) -> XmlNode {
    pricebook_document(
        rules.pricebook_sale,
        "Sale Prices",
        Some(rules.pricebook_list),
        prices,
        PriceSide::Sale,
        rules,
    )
}

fn pricebook_document(
    pricebook_id: &str,
    display_name: &str,
    parent: Option<&str>,
    prices: &[(String, PricePair)],
    side: PriceSide,
    rules: &Rules,
) -> XmlNode {
    let mut root = XmlNode::new("pricebooks");
    root.attr("xmlns", PRICEBOOK_NAMESPACE);

    let mut book = XmlNode::new("pricebook");

    let mut header = XmlNode::new("header");
    header.attr("pricebook-id", pricebook_id);
    header.child(XmlNode::text_node("currency", rules.currency));
    let mut display = XmlNode::text_node("display-name", display_name);
    display.attr("xml:lang", "x-default");
    header.child(display);
    header.child(XmlNode::text_node("online-flag", "true"));
    if let Some(parent) = parent {
        header.child(XmlNode::text_node("parent", parent));
    }
    book.child(header);

    let mut tables = XmlNode::new("price-tables");
    for (product_id, pair) in prices {
        let amount = match side {
            PriceSide::List => &pair.list,
            PriceSide::Sale => &pair.sale,
        };
        let mut table = XmlNode::new("price-table");
        table.attr("product-id", product_id);
        let mut amount_node = XmlNode::text_node("amount", amount);
        amount_node.attr("quantity", "1");
        table.child(amount_node);
        tables.child(table);
    }
    book.child(tables);

    root.child(book);
    root
}
