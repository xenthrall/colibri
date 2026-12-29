/// The last samples that went by, so they can be heard later.
#[derive(Clone, Default)]
pub struct Delay<T> {
    samples: Vec<T>,
    /// Where the next one goes, which is also the oldest one.
    next: usize,
}

impl<T: Copy + Default> Delay<T> {
    /// Remembers at least this many. What was already there is kept.
    pub fn reserve(&mut self, length: usize) {
        if self.samples.len() < length {
            self.samples.rotate_left(self.next);
            let missing = length - self.samples.len();
            self.samples
                .splice(0..0, std::iter::repeat_n(T::default(), missing));
            self.next = 0;
        }
    }

    pub fn push(&mut self, sample: T) {
        self.samples[self.next] = sample;
        self.next += 1;
        if self.next == self.samples.len() {
            self.next = 0;
        }
    }

    /// The sample pushed `ago` pushes back. 1 is the last one.
    pub fn read(&self, ago: usize) -> T {
        let length = self.samples.len();
        let at = self.next + length - ago;
        self.samples[if at >= length { at - length } else { at }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_what_it_had_when_it_grows() {
        let mut delay = Delay::default();
        delay.reserve(3);
        (1..=5).for_each(|sample| delay.push(sample));
        assert_eq!([1, 2, 3].map(|ago| delay.read(ago)), [5, 4, 3]);

        delay.reserve(6);
        delay.push(6);
        let recent = [1, 2, 3, 4, 5, 6].map(|ago| delay.read(ago));
        assert_eq!(recent, [6, 5, 4, 3, 0, 0]);
    }
}
