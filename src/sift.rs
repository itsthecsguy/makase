//! Which phrases are worth a try for a request.
//!
//! There are more than 4,000 phrases, and one request is held against them many
//! times, in other words each time. Most phrases are about something else, and a
//! few words tell. So each phrase keeps the words it cannot do without and the
//! words it has at all. A word is one of 128 bits here, and two words may share
//! one. Then a phrase is tried that does not fit. One that fits is never left out.

/// Some words, as bits.
pub type Bits = u128;

/// The bit of these words written as one.
pub fn bit(words: &[&str]) -> Bits {
    let mixed = words
        .iter()
        .flat_map(|word| word.bytes())
        .fold(0xcbf2_9ce4_8422_2325_u64, |all, letter| (all ^ u64::from(letter)).wrapping_mul(0x100_0000_01b3));
    1 << (mixed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 57)
}

/// How many of `NEEDS` are kept. The first look is over when they are there.
const NEEDS: usize = 4;

/// What a phrase asks of a request.
#[derive(Debug)]
pub struct Sieve {
    /// The request has to have one of the words of each.
    needs: [Bits; NEEDS],
    /// Every word of the phrase.
    has: Bits,
    /// One of its words may be written as two.
    splits: bool,
    /// The most words that can go into its slots.
    room: usize,
}

impl Sieve {
    pub fn new(mut needs: Vec<Bits>, has: Bits, splits: bool, room: usize) -> Sieve {
        // The fewer words would do, the more the need says.
        needs.sort_by_key(|need| need.count_ones());
        let mut kept = [Bits::MAX; NEEDS];
        kept.iter_mut().zip(needs).for_each(|(kept, need)| *kept = need);
        Sieve { needs: kept, has, splits, room }
    }

    /// False if the phrase cannot fit, even with `mend` words put right.
    pub fn lets(&self, asked: &Asked, mend: usize) -> bool {
        let gone = self.needs.iter().filter(|need| *need & asked.all == 0).count();
        gone <= mend && self.takes_all(asked, mend)
    }

    /// Whether the words that are not in the phrase can be in its slots.
    fn takes_all(&self, asked: &Asked, mend: usize) -> bool {
        let most = self.room.saturating_add(mend);
        let is_new = |(alone, pairs): &&(Bits, Bits)| self.has & alone == 0 && !(self.splits && self.has & pairs != 0);
        asked.words.len() <= most || asked.words.iter().filter(is_new).count() <= most
    }
}

/// The words of a request.
#[derive(Debug, Default, Clone)]
pub struct Asked {
    all: Bits,
    /// Each word, and the same written as one with a word beside it.
    words: Vec<(Bits, Bits)>,
}

impl Asked {
    /// As the words were typed.
    pub fn new(words: &[String]) -> Asked {
        let all: Vec<usize> = (0..words.len()).collect();
        Asked::of(words, &all, |word| bit(&[word]))
    }

    /// Only the words at these places, each with an "s" more or less too.
    pub fn loosely(words: &[String], places: &[usize]) -> Asked {
        Asked::of(words, places, |word| bit(&[word]) | bit(&[word, "s"]) | word.strip_suffix('s').map_or(0, |one| bit(&[one])))
    }

    /// The word at this place may be read as this one too.
    pub fn add(&mut self, at: usize, other: Bits) {
        self.all |= other;
        self.words[at].0 |= other;
    }

    fn of(words: &[String], places: &[usize], alone: impl Fn(&str) -> Bits) -> Asked {
        let pair = |at: usize| if at + 1 < words.len() { bit(&[&words[at], &words[at + 1]]) } else { 0 };
        let of = |at: &usize| (alone(&words[*at]), pair(*at) | at.checked_sub(1).map_or(0, pair));
        let words: Vec<(Bits, Bits)> = places.iter().map(of).collect();
        Asked {
            all: words.iter().fold(0, |all, (alone, pairs)| all | alone | pairs),
            words,
        }
    }
}
