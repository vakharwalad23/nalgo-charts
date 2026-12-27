//! Ordering by an integer key, compiled once for every caller.

/// Sorts keys with the place each came from; equal keys keep their order.
pub fn sort_keys(keys: &mut [(i64, usize)]) {
    keys.sort_unstable();
}

/// An integer that orders as `v` does.
pub fn float_key(v: f64) -> i64 {
    let bits = v.to_bits() as i64;
    // Negative floats count down as their bits count up, so all but the sign flips
    bits ^ (((bits >> 63) as u64) >> 1) as i64
}

/// Sorts `items` by key, equal keys in order; input already in order is left as it is.
pub(crate) fn sort_by_key<T: Clone>(items: &mut Vec<T>, key: impl Fn(&T) -> i64) {
    if items.is_sorted_by_key(&key) {
        return;
    }
    let mut keys: Vec<(i64, usize)> = items.iter().enumerate().map(|(i, v)| (key(v), i)).collect();
    sort_keys(&mut keys);
    *items = keys
        .iter()
        .filter_map(|(_, i)| items.get(*i).cloned())
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_keys_keep_their_order() {
        let mut items = vec![(3, 'a'), (1, 'b'), (3, 'c'), (2, 'd'), (1, 'e')];
        sort_by_key(&mut items, |i| i.0);
        assert_eq!(items, [(1, 'b'), (1, 'e'), (2, 'd'), (3, 'a'), (3, 'c')]);
    }

    #[test]
    fn float_keys_order_as_the_floats_do() {
        let floats = [f64::MIN, -2.5, -1e-300, 0.0, 1e-300, 2.5, f64::MAX];
        assert!(floats.is_sorted_by_key(|v| float_key(*v)));
    }
}
