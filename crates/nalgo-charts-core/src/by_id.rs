//! A small map from an id to a value in id order. A chart holds a handful of entries, where a
//! sorted list is as fast as a tree and a tenth of its code in the web module.

/// Values by id, in id order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ById<V>(Vec<(String, V)>);

impl<V> Default for ById<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> ById<V> {
    pub(crate) const fn new() -> Self {
        Self(Vec::new())
    }

    fn find(&self, id: &str) -> Result<usize, usize> {
        self.0.binary_search_by(|(k, _)| k.as_str().cmp(id))
    }

    pub(crate) fn get(&self, id: &str) -> Option<&V> {
        let at = self.find(id).ok()?;
        self.0.get(at).map(|(_, v)| v)
    }

    pub(crate) fn get_mut(&mut self, id: &str) -> Option<&mut V> {
        let at = self.find(id).ok()?;
        self.0.get_mut(at).map(|(_, v)| v)
    }

    /// Adds a value, replacing the one the id had.
    pub(crate) fn insert(&mut self, id: &str, value: V) {
        match self.find(id) {
            Ok(at) => self.0[at].1 = value,
            Err(at) => self.0.insert(at, (id.to_owned(), value)),
        }
    }

    pub(crate) fn remove(&mut self, id: &str) -> Option<V> {
        let at = self.find(id).ok()?;
        Some(self.0.remove(at).1)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut V)> {
        self.0.iter_mut().map(|(k, v)| (k.as_str(), v))
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &V> {
        self.0.iter().map(|(_, v)| v)
    }

    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.0.iter_mut().map(|(_, v)| v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_id_order_and_one_value_per_id() {
        let mut map = ById::new();
        for (id, v) in [("rsi", 1), ("ema", 2), ("vwap", 3), ("ema", 4)] {
            map.insert(id, v);
        }
        assert_eq!(
            map.iter().collect::<Vec<_>>(),
            [("ema", &4), ("rsi", &1), ("vwap", &3)]
        );
        assert_eq!(map.remove("rsi"), Some(1));
        assert_eq!((map.remove("rsi"), map.get("rsi")), (None, None));
        if let Some(v) = map.get_mut("vwap") {
            *v = 9;
        }
        assert_eq!(map.values().sum::<i32>(), 13);
    }
}
