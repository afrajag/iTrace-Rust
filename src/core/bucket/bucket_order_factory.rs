use crate::system::{Module, UI};
use super::{BucketOrder, InvertedBucketOrder};

/// Factory helper mirroring Java's BucketOrderFactory, including inverse prefixes.
pub fn create_bucket_order(order: &str, registry_lookup: impl Fn(&str) -> Option<Box<dyn BucketOrder>>) -> Option<Box<dyn BucketOrder>> {
    let mut flip = false;
    let mut name = order.trim();
    if name.starts_with("inverse") || name.starts_with("invert") || name.starts_with("reverse") {
        let tokens: Vec<&str> = name.split_whitespace().collect();
        if tokens.len() == 2 {
            name = tokens[1];
            flip = true;
        }
    }

    let mut o = registry_lookup(name);
    if o.is_none() {
        UI::print_warning(Module::BCKT, format!("Unrecognized bucket ordering: \"{}\" - using hilbert", name));
        o = registry_lookup("hilbert");
    }

    if flip {
        if let Some(inner) = o {
            return Some(Box::new(InvertedBucketOrder::new(inner)));
        }
    }

    o
}
