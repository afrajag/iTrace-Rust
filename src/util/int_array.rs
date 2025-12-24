/// Simple growable array of `i32` used by acceleration structures.
#[derive(Default, Clone, Debug)]
pub struct IntArray {
    data: Vec<i32>,
}

impl IntArray {
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self { data: Vec::with_capacity(cap) }
    }

    /// Push a value to the end of the array.
    pub fn add(&mut self, v: i32) {
        self.data.push(v);
    }

    /// Set an existing entry; panics if out of bounds (matching Java's expectation).
    pub fn set(&mut self, idx: usize, v: i32) {
        self.data[idx] = v;
    }

    pub fn get(&self, idx: usize) -> i32 {
        self.data[idx]
    }

    pub fn get_size(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Return the underlying vector, shrinking capacity to fit.
    pub fn trim(mut self) -> Vec<i32> {
        self.data.shrink_to_fit();
        self.data
    }

    /// Consume and return the vector without trimming.
    pub fn into_vec(self) -> Vec<i32> {
        self.data
    }
}
