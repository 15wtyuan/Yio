use yio_core::style::dynamic::{NthChildExpr, Specificity};
use yio_fence::css_rules::parse_selector;

fn nth(raw: &str) -> NthChildExpr {
    let sel = parse_selector(raw).unwrap_or_else(|| panic!("parse_selector({raw:?}) 返回 None"));
    sel.compound[0]
        .pseudo_nth_child
        .expect("selector 应带 :nth-child")
}

#[test]
fn nth_child_an_plus_b_parses_a_and_b() {
    assert_eq!(nth(".item:nth-child(2n+1)"), NthChildExpr { a: 2, b: 1 });
    let sel = parse_selector(".item:nth-child(2n+1)").unwrap();
    assert_eq!(sel.specificity, Specificity(0, 2, 0));
}

#[test]
fn nth_child_odd_even_n_shorthands() {
    assert_eq!(nth(":nth-child(odd)"), NthChildExpr { a: 2, b: 1 });
    assert_eq!(nth(":nth-child(even)"), NthChildExpr { a: 2, b: 0 });
    assert_eq!(nth(":nth-child(3)"), NthChildExpr { a: 0, b: 3 });
    assert_eq!(nth(":nth-child(1)"), NthChildExpr { a: 0, b: 1 });
}

#[test]
fn nth_child_whitespace_and_bare_n() {
    assert_eq!(nth(":nth-child(2n + 1)"), NthChildExpr { a: 2, b: 1 });
    assert_eq!(nth(":nth-child(2n+ 1)"), NthChildExpr { a: 2, b: 1 });
    assert_eq!(nth(":nth-child(2n-1)"), NthChildExpr { a: 2, b: -1 });
    assert_eq!(nth(":nth-child(n)"), NthChildExpr { a: 1, b: 0 });
    assert_eq!(nth(":nth-child( 2n+1 )"), NthChildExpr { a: 2, b: 1 });
}

#[test]
fn nth_child_bad_args_rejected() {
    assert!(parse_selector(":nth-child()").is_none());
    assert!(parse_selector(":nth-child(2n1)").is_none());
    assert!(parse_selector(":nth-child(2.5)").is_none());
    assert!(parse_selector(":nth-child(foo)").is_none());
    assert!(parse_selector(":nth-child(2n+)").is_none());
    assert!(parse_selector(":nth-child(2n+1").is_none());
    assert!(parse_selector(":nth-child").is_none());
    assert!(parse_selector(":nth-of-type(2)").is_none());
}

#[test]
fn nth_child_composes_with_other_simple_selectors() {
    let sel = parse_selector(".card:nth-child(2):hover").unwrap();
    assert_eq!(
        sel.compound[0].pseudo_nth_child,
        Some(NthChildExpr { a: 0, b: 2 })
    );
    assert!(sel.compound[0].pseudo_hover);
    assert_eq!(sel.specificity, Specificity(0, 3, 0));
}

#[test]
fn nth_child_with_descendant_combinator() {
    let sel = parse_selector(".list :nth-child(2n)").unwrap();
    assert_eq!(sel.compound.len(), 2);
    assert_eq!(
        sel.compound[1].pseudo_nth_child,
        Some(NthChildExpr { a: 2, b: 0 })
    );
    assert_eq!(sel.specificity, Specificity(0, 2, 0));
}
