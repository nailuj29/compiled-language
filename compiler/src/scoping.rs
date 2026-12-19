use std::{borrow::Borrow, collections::HashMap, hash::Hash};

/// A wrapper over a [std::collections::HashMap] allowing for scopes to be pushed and popped as they are entered and exited in the compiler.
#[derive(Debug, Clone)]
pub struct ScopedMap<K, V> {
    scopes: Vec<HashMap<K, V>>,
}

impl<K: Eq + Hash, V> ScopedMap<K, V> {
    /// Creates a new ScopedMap, currently in the global scope.
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    /// Pushes a new local scope to the map.
    pub fn push_new_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    /// Pops the innermost local scope from the map. Is a no-op if the innermost scope is the global scope.
    pub fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    /// Gets a value from the map, starting with the innermost scope and working its way outwards until it reaches the global scope.
    pub fn get_value<Q>(&self, name: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    /// Updates a value from the map, starting with the innermost scope and working its way outwards until it reaches the global scope.
    /// Returns true if the value was found and updated, false otherwise
    #[allow(dead_code)]
    pub fn put_value(&mut self, name: K, value: V) -> bool {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(&name) {
                *slot = value;
                return true;
            }
        }

        false
    }

    /// Declares a new value in the current innermost scope, setting it to the provided value.
    pub fn declare_value(&mut self, name: K, value: V) {
        self.scopes.last_mut().unwrap().insert(name, value);
    }
}

impl<K: Eq + Hash, V: Copy> ScopedMap<K, V> {
    /// Gets a value from the map, starting with the innermost scope and working its way outwards until it reaches the global scope, and copies it
    pub fn get_copied<Q>(&self, name: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.get_value(name).copied()
    }
}

#[cfg(test)]
mod test {
    use crate::scoping::ScopedMap;

    #[test]
    fn get_and_set_names() {
        let mut map = ScopedMap::new();
        map.declare_value("test", 123);
        assert_eq!(map.get_value("test"), Some(&123));

        assert!(map.put_value("test", 456));
        assert_eq!(map.get_value("test"), Some(&456));
    }

    #[test]
    fn push_and_pop_scopes() {
        let mut map = ScopedMap::new();
        map.push_new_scope();
        map.declare_value("test", 123);
        assert_eq!(map.get_value("test"), Some(&123));

        assert!(map.put_value("test", 456));
        assert_eq!(map.get_value("test"), Some(&456));

        map.pop_scope();
        assert!(!map.put_value("test", 456));
        assert_eq!(map.get_value("test"), None);
    }
}
