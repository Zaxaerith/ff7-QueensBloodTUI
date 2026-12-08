// SPDX-License-Identifier: GPL-3.0-only
//! Bit-faithful Mulberry32 PRNG matching FF7QueensBloodClassic's deterministic shuffles.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6D2B_79F5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u32() as f64) / 4_294_967_296.0
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = (self.next_f64() * ((i + 1) as f64)).floor() as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_is_deterministic() {
        let mut a = Mulberry32::new(701);
        let mut b = Mulberry32::new(701);
        let seq_a: Vec<u32> = (0..8).map(|_| a.next_u32()).collect();
        let seq_b: Vec<u32> = (0..8).map(|_| b.next_u32()).collect();
        assert_eq!(seq_a, seq_b);

        let mut deck_a = vec![1, 4, 12, 35, 41, 86, 96, 143];
        let mut deck_b = deck_a.clone();
        Mulberry32::new(1234).shuffle(&mut deck_a);
        Mulberry32::new(1234).shuffle(&mut deck_b);
        assert_eq!(deck_a, deck_b);
    }
}
