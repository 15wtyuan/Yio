use yio_core::style::mapping::TRANSITION_CHANNELS;
use yio_fence::control_structure_check::{CheckSpec, REQUIRED_CHILDREN};
use yio_fence::schema::attr::{AttrValueDomain, GLOBAL_ATTR_ENUMS, SEMANTIC_CONTENT_ATTRS};
use yio_fence::schema::css::{CssValueParser, CSS_PROPS, CSS_SHORTHANDS};
use yio_fence::schema::{known_roles_list, SHELL_TAGS, TAGS};

fn main() {
    for name in std::env::args().skip(1) {
        let arg = if name == "nth-child" { "(2)" } else { "" };
        if yio_fence::css_rules::parse_selector(&format!(".sample:{name}{arg}")).is_some() {
            println!("pseudo\t{name}");
        }
    }
    for tag in SHELL_TAGS {
        println!("shell\t{tag}");
    }
    for tag in TAGS {
        println!("tag\t{}", tag.name);
        for attr in tag.content_attrs {
            println!("attr\t{}:{attr}", tag.name);
        }
        for attr in tag.structural_attrs {
            println!("attr\t{}:{}", tag.name, attr.name);
            if let AttrValueDomain::Enum(values) = attr.values {
                for value in values {
                    println!("attr-value\t{}:{}={value}", tag.name, attr.name);
                }
            }
        }
    }
    for (kind, attrs) in SEMANTIC_CONTENT_ATTRS {
        for attr in *attrs {
            println!("attr\t{kind:?}:{attr}");
        }
    }
    for (attr, values) in GLOBAL_ATTR_ENUMS {
        for value in *values {
            println!("attr-value\t{attr}={value}");
        }
    }
    for role in known_roles_list().split(", ") {
        println!("role\t{role}");
    }
    for (role, children) in REQUIRED_CHILDREN {
        for child in *children {
            match child {
                CheckSpec::Role(name) => println!("child\t{role}:role={name}"),
                CheckSpec::Slot(name) => println!("child\t{role}:data-slot={name}"),
            }
        }
    }
    for prop in CSS_PROPS {
        println!("css\t{}", prop.name);
        if let CssValueParser::Keyword(values) = prop.parser {
            for value in values {
                println!("keyword:{}\t{value}", prop.name);
            }
        }
    }
    for short in CSS_SHORTHANDS {
        println!("short\t{}", short.name);
    }
    for (prop, _) in TRANSITION_CHANNELS {
        println!("transition\t{prop}");
    }
}
