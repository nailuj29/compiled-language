use std::{collections::HashMap, hash::Hash};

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
    pub fn get_value(&self, name: &K) -> Option<&V> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    /// Updates a value from the map, starting with the innermost scope and working its way outwards until it reaches the global scope.
    /// Returns true if the value was found and updated, false otherwise
    pub fn put_value(&mut self, name: &K, value: V) -> bool {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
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
