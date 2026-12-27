//! The card of a show (#453): who is in it, its matches in order, which one is now, and who of it has come in. Everyone on it is
//! a lane, whose first press is the entrance and whose next one is the winner's theme.
//!
//! `{"people": ["1-20", "1-30"], "matches": [{"name": "Opening match", "people": ["1-20", "1-30"]}], "now": 1, "came": ["1-20"]}`
//!
//! It plays nothing and stops nothing: another match changes what the screens show, and no more.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::line::{Addr, name_ok, parse_addr};

const MAX_PEOPLE: usize = 200;
const MAX_MATCHES: usize = 100;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Match {
    /// Empty: the screens call it by its number.
    pub name: String,
    pub people: Vec<Addr>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    /// Everyone, also who is in no match yet.
    pub people: Vec<Addr>,
    pub matches: Vec<Match>,
    /// The match that is now, from 1; 0 with none.
    pub now: usize,
    /// Who of that match has been heard since it began.
    pub came: BTreeSet<Addr>,
}

fn addrs(v: Option<&Value>) -> Option<Vec<Addr>> {
    let Some(v) = v else { return Some(Vec::new()) };
    let mut out = Vec::new();
    for a in v.as_array().filter(|a| a.len() <= MAX_PEOPLE)? {
        let a = parse_addr(a.as_str()?).filter(|a| a.layer.is_some_and(|l| l > 0))?;
        if out.contains(&a) {
            return None;
        }
        out.push(a);
    }
    Some(out)
}

impl Card {
    /// What [`Card::json`] wrote, or a person; None for anything else. `now` and `came` may be left out.
    pub fn read(v: &Value) -> Option<Card> {
        let o = v.as_object().filter(|o| o.keys().all(|k| ["people", "matches", "now", "came"].contains(&k.as_str())))?;
        let people = addrs(o.get("people"))?;
        let mut matches = Vec::new();
        for m in o.get("matches").map_or(Some(&Vec::new()), Value::as_array).filter(|m| m.len() <= MAX_MATCHES)? {
            let m = m.as_object().filter(|m| m.keys().all(|k| ["name", "people"].contains(&k.as_str())))?;
            let name = match m.get("name").map_or(Some(""), Value::as_str)? {
                "" => String::new(),
                n => name_ok(n)?,
            };
            let of = addrs(m.get("people"))?;
            if of.iter().any(|a| !people.contains(a)) {
                return None;
            }
            matches.push(Match { name, people: of });
        }
        let now = match o.get("now") {
            None => matches.len().min(1),
            Some(n) => usize::try_from(n.as_u64()?).ok().filter(|n| *n <= matches.len() && (*n > 0 || matches.is_empty()))?,
        };
        let mut card = Card { people, matches, now, came: addrs(o.get("came"))?.into_iter().collect() };
        card.tidy();
        Some(card)
    }

    pub fn json(&self) -> Value {
        let mut v = self.plan();
        v["now"] = self.now.into();
        v["came"] = names(&self.came);
        v
    }

    /// Without how far the show has come: what a game type has of it.
    pub fn plan(&self) -> Value {
        let matches: Vec<Value> = self.matches.iter().map(|m| json!({"name": m.name, "people": names(&m.people)})).collect();
        json!({"people": names(&self.people), "matches": matches})
    }

    /// The one that is now.
    pub fn current(&self) -> Option<&Match> {
        self.matches.get(self.now.checked_sub(1)?)
    }

    /// Who came in is of the match that is now, and of nobody who left it.
    fn tidy(&mut self) {
        let here = self.current().map(|m| m.people.clone()).unwrap_or_default();
        self.came.retain(|a| here.contains(a));
    }

    /// To match `n`: false when there is none. In the one that is now already nothing changes.
    pub fn go(&mut self, n: usize) -> bool {
        if n == 0 || n > self.matches.len() {
            return false;
        }
        if n != self.now {
            self.now = n;
            self.came.clear();
        }
        true
    }

    /// The show from its beginning.
    pub fn again(&mut self) {
        self.now = self.matches.len().min(1);
        self.came.clear();
    }

    /// Somebody is heard: true when that is news.
    pub fn heard(&mut self, a: Addr) -> bool {
        self.current().is_some_and(|m| m.people.contains(&a)) && self.came.insert(a)
    }

    /// The lane has gone, or another place: true when the card had it.
    pub fn moved(&mut self, from: Addr, to: Option<Addr>) -> bool {
        if !self.people.contains(&from) {
            return false;
        }
        for l in std::iter::once(&mut self.people).chain(self.matches.iter_mut().map(|m| &mut m.people)) {
            *l = l.iter().filter_map(|a| if *a == from { to } else { Some(*a) }).collect();
        }
        if self.came.remove(&from) {
            self.came.extend(to);
        }
        true
    }

    /// Only who is a lane.
    pub fn only(mut self, lane: impl Fn(&Addr) -> bool) -> Card {
        for a in self.people.clone().into_iter().filter(|a| !lane(a)) {
            self.moved(a, None);
        }
        self
    }
}

fn names<'a>(l: impl IntoIterator<Item = &'a Addr>) -> Value {
    l.into_iter().map(Addr::to_string).collect::<Vec<_>>().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(layer: u32) -> Addr {
        Addr { channel: 1, layer: Some(layer) }
    }

    fn card() -> Card {
        let matches = json!([{"name": "Opening match", "people": ["1-20", "1-30"]}, {"people": ["1-40", "1-20"]}]);
        Card::read(&json!({"people": ["1-20", "1-30", "1-40", "1-50"], "matches": matches})).unwrap()
    }

    /// Requirements: RP-212.
    #[test]
    fn it_is_read_as_it_was_written_and_nothing_else_is() {
        let mut c = card();
        assert_eq!(c.now, 1, "it begins with the first");
        c.heard(at(20));
        assert_eq!(Card::read(&c.json()), Some(c.clone()));
        assert_eq!(Card::read(&c.plan()).unwrap().came.len(), 0, "a game type has no show under way");
        assert_eq!(Card::read(&json!({})).unwrap(), Card::default());
        for bad in [
            json!([]),
            json!({"people": ["1-20", "1-20"]}),
            json!({"people": ["1"]}),
            json!({"people": ["1-20"], "matches": [{"people": ["1-30"]}]}),
            json!({"people": ["1-20"], "matches": [{"name": "\n"}]}),
            json!({"matches": [{}], "now": 2}),
            json!({"matches": [{}], "now": 0}),
            json!({"winner": "1-20"}),
        ] {
            assert_eq!(Card::read(&bad), None, "{bad}");
        }
    }

    /// Requirements: RP-212.
    #[test]
    fn who_came_in_is_of_the_match_that_is_now() {
        let mut c = card();
        assert!(c.heard(at(20)) && !c.heard(at(20)));
        assert!(!c.heard(at(40)), "who interrupts is not in the match");
        assert!(c.go(1) && c.came.contains(&at(20)), "the same one goes on");
        assert!(c.go(2) && c.came.is_empty());
        assert!(!c.go(3) && !c.go(0) && c.now == 2);
        c.heard(at(20));
        c.again();
        assert!(c.now == 1 && c.came.is_empty());
    }

    /// Requirements: RP-212.
    #[test]
    fn it_follows_the_lanes() {
        let mut c = card();
        c.heard(at(20));
        assert!(c.moved(at(20), Some(at(25))) && !c.moved(at(90), None));
        assert_eq!((c.matches[0].people.clone(), c.matches[1].people.clone()), (vec![at(25), at(30)], vec![at(40), at(25)]));
        assert!(c.came.contains(&at(25)));
        let c = c.only(|a| *a != at(25));
        assert_eq!((c.people.len(), c.matches.len(), c.came.len()), (3, 2, 0));
    }
}
