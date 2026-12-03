extern crate self as enum_iter;

pub use enum_iter_macro::EnumIter;

pub struct EnumIterator<E, const N: usize> {
    variants: core::array::IntoIter<E, N>,
}

impl<E, const N: usize> EnumIterator<E, N> {
    pub fn new(variants: [E; N]) -> Self {
        Self {
            variants: variants.into_iter(),
        }
    }
}

impl<E, const N: usize> Iterator for EnumIterator<E, N> {
    type Item = E;

    fn next(&mut self) -> Option<Self::Item> {
        self.variants.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.variants.size_hint()
    }
}
