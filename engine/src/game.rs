//! The game: what plays, what has played, what comes next, the score and the clock.
//! Pure logic: commands and the passing of time change it, and it asks for audio through `out`.

use serde::{Deserialize, Serialize};

use crate::model::{Played, Slot, Source, Team, Track};

/// Seconds a fade out takes.
pub const FADE: f64 = 3.0;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Slot,
    Queue,
}

/// The track playing: a slot's track or a queue entry, and where it is.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Now {
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub i: usize,
    #[serde(default)]
    pub pos: f64,
    #[serde(default)]
    pub paused: bool,
    /// Seconds of fade left; 0 when not fading.
    #[serde(default)]
    pub fade: f64,
    /// Played from the track editor: it isn't marked as played and nothing follows it.
    #[serde(default)]
    pub preview: bool,
    /// Paused with nothing loaded in the audio side: after a restart or a loaded session (#9).
    /// Play starts the track at `pos` then; it is never saved, as a restart cues anyway.
    #[serde(skip)]
    pub cued: bool,
}

impl Now {
    fn slot(id: &str, i: usize) -> Now {
        Now { kind: Kind::Slot, id: Some(id.to_string()), i, pos: 0.0, paused: false, fade: 0.0, preview: false, cued: false }
    }
    fn queue(i: usize) -> Now {
        Now { kind: Kind::Queue, id: None, i, pos: 0.0, paused: false, fade: 0.0, preview: false, cued: false }
    }
}

/// What the game asks of the audio side.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Play { src: Source, path: Option<String>, title: String, start: f64 },
    Pause,
    Resume,
    Stop,
    Volume(f32),
}

/// What a client asks for.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    PlaySlot {
        slot: String,
    },
    Next,
    Pause,
    Fade,
    Panic,
    /// Make a slot's waiting track next, or mark a played one as not played.
    SetNext {
        slot: String,
        i: usize,
    },
    /// Play a queue entry now, or mark a played one as not played.
    QueueRow {
        i: usize,
    },
    Reshuffle,
    NewGame,
    Score {
        team: Team,
        delta: i32,
    },
    ClockToggle,
    PeriodNext,
    Auto {
        on: bool,
    },
    NudgeStart {
        slot: String,
        i: usize,
        delta: f64,
    },
    SetStart {
        slot: String,
        i: usize,
        start: f64,
    },
    Preview {
        slot: String,
        i: usize,
    },
    Teams {
        home: TeamInfo,
        away: TeamInfo,
    },
}

/// A team's name, and the short form the scoreboard shows.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TeamInfo {
    pub name: String,
    pub short: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Teams {
    pub home: TeamInfo,
    pub away: TeamInfo,
}

impl Default for Teams {
    fn default() -> Teams {
        Teams { home: TeamInfo { name: "Home".into(), short: "HOM".into() }, away: TeamInfo { name: "Away".into(), short: "AWY".into() } }
    }
}

impl TeamInfo {
    /// Trimmed, at most 40 characters; the short form upper case, at most 4, from the name if empty.
    fn clean(mut self) -> TeamInfo {
        self.name = self.name.trim().chars().take(40).collect();
        let short: String = self.short.trim().chars().filter(|c| !c.is_whitespace()).take(4).collect();
        self.short = if short.is_empty() { self.name.chars().filter(|c| c.is_alphanumeric()).take(3).collect() } else { short }.to_uppercase();
        self
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub home: u32,
    pub away: u32,
}

/// A small random number source (xorshift); good enough to pick songs.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn seeded() -> Rng {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        Rng(t | 1)
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    #[serde(default)]
    pub teams: Teams,
    /// The name of the saved session this game was loaded from or saved as.
    #[serde(default)]
    pub session: Option<String>,
    /// Changed since the session was last saved or loaded.
    #[serde(default)]
    pub dirty: bool,
    pub score: Score,
    pub period: u32,
    /// Game clock, seconds left in the period.
    pub clock: f64,
    #[serde(default)]
    pub clock_run: bool,
    /// When a track ends, the next waiting queue entry plays.
    #[serde(default = "yes")]
    pub auto: bool,
    pub slots: Vec<Slot>,
    pub queue: Vec<Track>,
    #[serde(default)]
    pub now: Option<Now>,
    /// What a goal interrupted; it plays again when the goal song ends.
    #[serde(default)]
    pub resume: Option<Now>,
    #[serde(skip)]
    pub out: Vec<Effect>,
    #[serde(skip)]
    pub toast: Option<String>,
    #[serde(skip, default = "Rng::seeded")]
    rng: Rng,
}

impl Game {
    pub fn new(slots: Vec<Slot>, queue: Vec<Track>) -> Game {
        Game {
            teams: Teams::default(),
            session: None,
            dirty: false,
            score: Score::default(),
            period: 1,
            clock: 1200.0,
            clock_run: false,
            auto: true,
            slots,
            queue,
            now: None,
            resume: None,
            out: Vec::new(),
            toast: None,
            rng: Rng::seeded(),
        }
    }

    // ---------- lookups ----------
    fn slot_ix(&self, id: &str) -> Option<usize> {
        self.slots.iter().position(|s| s.id == id)
    }
    fn valid(&self, n: &Now) -> bool {
        match n.kind {
            Kind::Queue => n.i < self.queue.len(),
            Kind::Slot => n.id.as_deref().and_then(|id| self.slot_ix(id)).is_some_and(|s| n.i < self.slots[s].tracks.len()),
        }
    }
    /// The track `n` points at; none when it points at nothing, as after a hand-edited file (#3).
    pub fn track(&self, n: &Now) -> Option<&Track> {
        match n.kind {
            Kind::Queue => self.queue.get(n.i),
            Kind::Slot => self.slots.get(self.slot_ix(n.id.as_deref()?)?)?.tracks.get(n.i),
        }
    }
    fn track_mut(&mut self, n: &Now) -> Option<&mut Track> {
        match n.kind {
            Kind::Queue => self.queue.get_mut(n.i),
            Kind::Slot => {
                let s = self.slot_ix(n.id.as_deref()?)?;
                self.slots[s].tracks.get_mut(n.i)
            }
        }
    }

    /// Drop what points at nothing: what plays, what a goal interrupted, and a slot's next track (#3).
    /// Run after loading and after every change. Says what was dropped.
    pub fn check(&mut self) -> Vec<String> {
        let mut dropped = Vec::new();
        if self.now.as_ref().is_some_and(|n| !self.valid(n)) {
            self.now = None;
            dropped.push("what was playing".to_string());
        }
        if self.resume.as_ref().is_some_and(|n| !self.valid(n)) {
            self.resume = None;
            dropped.push("what to play after the goal song".to_string());
        }
        for si in 0..self.slots.len() {
            if self.slots[si].next.is_some_and(|i| i >= self.slots[si].tracks.len()) {
                dropped.push(format!("the next track of {}", self.slots[si].name));
                self.pick_next(si);
            }
        }
        dropped
    }
    fn is_now(&self, kind: Kind, id: Option<&str>, i: usize) -> bool {
        self.now.as_ref().is_some_and(|n| n.kind == kind && (kind == Kind::Queue || n.id.as_deref() == id) && n.i == i)
    }
    /// The track plays now, or waits to play again after the goal song: it must not be picked as next (#7).
    fn is_held(&self, id: &str, i: usize) -> bool {
        self.is_now(Kind::Slot, Some(id), i) || self.resume.as_ref().is_some_and(|r| r.kind == Kind::Slot && r.id.as_deref() == Some(id) && r.i == i)
    }
    fn now_slot(&self) -> Option<usize> {
        self.now.as_ref().filter(|n| n.kind == Kind::Slot).and_then(|n| n.id.as_deref()).and_then(|id| self.slot_ix(id))
    }

    // ---------- the rules ----------
    /// Choose a slot's next track among the waiting ones, by its mode.
    pub fn pick_next(&mut self, si: usize) {
        let id = self.slots[si].id.clone();
        let waiting: Vec<usize> =
            (0..self.slots[si].tracks.len()).filter(|&i| self.slots[si].tracks[i].st == Played::W && !self.is_held(&id, i)).collect();
        let random = matches!(self.slots[si].mode, crate::model::Mode::Random | crate::model::Mode::Shuffle);
        self.slots[si].next = match (waiting.is_empty(), random) {
            (true, _) => None,
            (false, true) => Some(waiting[self.rng.below(waiting.len())]),
            (false, false) => Some(waiting[0]),
        };
    }
    fn mark_played(&mut self, n: &Now) {
        if !n.preview {
            if let Some(t) = self.track_mut(n) {
                t.st = Played::X;
            }
        }
    }
    fn begin(&mut self, mut n: Now, at: Option<f64>) {
        let Some(t) = self.track(&n).cloned() else {
            self.now = None;
            self.out.push(Effect::Stop);
            return;
        };
        n.pos = at.unwrap_or(t.start);
        n.paused = false;
        n.cued = false;
        n.fade = 0.0;
        self.out.push(Effect::Volume(1.0));
        self.out.push(Effect::Play { src: t.src, path: t.path, title: t.t, start: n.pos });
        let pick = (n.kind == Kind::Slot && !n.preview && at.is_none()).then(|| n.id.clone()).flatten();
        self.now = Some(n);
        if let Some(si) = pick.and_then(|id| self.slot_ix(&id)) {
            self.pick_next(si);
        }
    }

    pub fn play_slot(&mut self, id: &str) -> Result<(), String> {
        let si = self.slot_ix(id).ok_or_else(|| format!("no slot {id}"))?;
        let name = self.slots[si].name.clone();
        // pressed again while it plays: restart it
        if let Some(n) = self.now.clone().filter(|n| n.kind == Kind::Slot && n.id.as_deref() == Some(id) && !n.preview) {
            let start = self.track(&n).map_or(0.0, |t| t.start);
            self.begin(n, Some(start));
            self.toast = Some(format!("{name}: restarted"));
            return Ok(());
        }
        if self.slots[si].next.is_none() {
            for t in &mut self.slots[si].tracks {
                t.st = Played::W;
            }
            self.pick_next(si);
            self.toast = Some(format!("{name}: all played, starting from the top"));
        }
        let i = self.slots[si].next.ok_or_else(|| format!("{name} has no tracks"))?;
        let interrupting_already = self.now_slot().is_some_and(|k| self.slots[k].interrupt);
        if self.slots[si].interrupt && self.now.is_some() && !interrupting_already {
            self.resume = self.now.clone();
        } else if let Some(n) = self.now.clone() {
            self.mark_played(&n);
        }
        match self.slots[si].team {
            Some(Team::Home) => self.score.home += 1,
            Some(Team::Away) => self.score.away += 1,
            None => {}
        }
        self.begin(Now::slot(id, i), None);
        Ok(())
    }

    fn play_queue(&mut self, i: Option<usize>) {
        let i = i.or_else(|| (0..self.queue.len()).find(|&j| self.queue[j].st == Played::W && !self.is_now(Kind::Queue, None, j)));
        match i {
            None => {
                self.now = None;
                self.out.push(Effect::Stop);
                self.toast = Some("The queue is empty".into());
            }
            Some(i) => {
                if let Some(n) = self.now.clone() {
                    self.mark_played(&n);
                }
                self.resume = None;
                self.begin(Now::queue(i), None);
            }
        }
    }

    /// The playing track reached its end.
    fn finish(&mut self) {
        self.end(true)
    }

    /// The track that plays could not (SP-08): nothing is marked as played, and what follows plays as when it ends.
    pub fn track_failed(&mut self, path: &str, why: &str) -> bool {
        let Some(n) = self.now.clone() else { return false };
        let Some(t) = self.track(&n) else { return false };
        if t.path.as_deref() != Some(path) {
            return false;
        }
        self.toast = Some(format!("{} {why}", t.t));
        self.end(false);
        true
    }

    /// Add tracks to a slot, or to the queue when `slot` is none (SP-06, SP-07).
    pub fn add_tracks(&mut self, slot: Option<&str>, tracks: Vec<Track>) -> Result<(), String> {
        let n = tracks.len();
        let what = if n == 1 { tracks[0].t.clone() } else { format!("{n} tracks") };
        match slot {
            Some(id) => {
                let si = self.slot_ix(id).ok_or_else(|| format!("No slot called {id}"))?;
                self.slots[si].tracks.extend(tracks);
                if self.slots[si].next.is_none() {
                    self.pick_next(si);
                }
                self.toast = Some(format!("Added {what} to {}", self.slots[si].name));
            }
            None => {
                self.queue.extend(tracks);
                self.toast = Some(format!("Added {what} to the queue"));
            }
        }
        Ok(())
    }

    fn end(&mut self, played: bool) {
        let Some(n) = self.now.take() else { return };
        if played {
            self.mark_played(&n);
        }
        if let Some(r) = self.resume.take().filter(|r| self.valid(r)) {
            self.toast = self.track(&r).map(|t| format!("Back to {}", t.t));
            let pos = r.pos;
            self.begin(r, Some(pos));
            return;
        }
        if n.kind == Kind::Slot && !n.preview {
            if let Some(si) = n.id.as_deref().and_then(|id| self.slot_ix(id)) {
                if let (true, Some(nx)) = (self.slots[si].continuous, self.slots[si].next) {
                    let id = self.slots[si].id.clone();
                    self.begin(Now::slot(&id, nx), None);
                    return;
                }
            }
        }
        if self.auto && !n.preview && !played && n.kind == Kind::Queue {
            // not the failed entry again: the next waiting one after it
            match (n.i + 1..self.queue.len()).find(|&j| self.queue[j].st == Played::W) {
                Some(i) => self.begin(Now::queue(i), None),
                None => self.out.push(Effect::Stop),
            }
        } else if self.auto && !n.preview {
            self.play_queue(None);
        } else {
            self.out.push(Effect::Stop);
        }
    }

    pub fn next(&mut self) {
        if let Some(n) = self.now.clone() {
            if let Some(si) = self.now_slot() {
                if let (true, Some(nx), false) = (self.slots[si].continuous, self.slots[si].next, n.preview) {
                    self.mark_played(&n);
                    let id = self.slots[si].id.clone();
                    self.begin(Now::slot(&id, nx), None);
                    return;
                }
            }
            self.mark_played(&n);
        }
        self.now = None;
        self.resume = None;
        self.play_queue(None);
    }

    pub fn fade(&mut self) {
        if let Some(n) = self.now.as_mut() {
            if n.fade <= 0.0 {
                n.fade = FADE;
                if n.paused {
                    self.unpause();
                }
            }
        }
    }

    pub fn panic(&mut self) {
        if let Some(n) = self.now.take() {
            self.mark_played(&n);
        }
        self.resume = None;
        self.out.push(Effect::Stop);
        self.toast = Some("Stopped".into());
    }

    pub fn pause(&mut self) {
        match self.now.as_mut() {
            Some(n) if n.paused => self.unpause(),
            Some(n) => {
                n.paused = true;
                self.out.push(Effect::Pause);
            }
            None => {}
        }
    }

    /// Go on from a pause. A cued track has nothing in the audio side yet: it starts at its position.
    fn unpause(&mut self) {
        let Some(n) = self.now.clone() else { return };
        let now = self.now.as_mut().expect("now");
        now.paused = false;
        now.cued = false;
        if !n.cued {
            self.out.push(Effect::Resume);
            return;
        }
        match self.track(&n).cloned() {
            Some(t) => {
                self.out.push(Effect::Volume(1.0));
                self.out.push(Effect::Play { src: t.src, path: t.path, title: t.t, start: n.pos });
            }
            None => {
                self.now = None;
                self.out.push(Effect::Stop);
            }
        }
    }

    /// After a restart or a loaded session: what was playing waits, paused at its position, with
    /// nothing sent to the audio side, until the operator presses Play (#9, SE-17).
    pub fn cue(&mut self) {
        if let Some(n) = self.now.as_mut() {
            n.paused = true;
            n.cued = true;
            n.fade = 0.0;
        }
    }

    /// A track plays, and its position moves.
    pub fn playing(&self) -> bool {
        self.now.as_ref().is_some_and(|n| !n.paused || n.fade > 0.0)
    }

    pub fn new_game(&mut self) {
        for s in &mut self.slots {
            for t in &mut s.tracks {
                t.st = Played::W;
            }
        }
        for q in &mut self.queue {
            q.st = Played::W;
        }
        self.now = None;
        self.resume = None;
        self.out.push(Effect::Stop);
        self.score = Score::default();
        self.period = 1;
        self.clock = 1200.0;
        self.clock_run = false;
        for si in 0..self.slots.len() {
            self.pick_next(si);
        }
        self.toast = Some("New game: played marks cleared, score 0–0".into());
    }

    /// Shuffle the waiting tracks of the random and shuffle slots and pick again.
    pub fn reshuffle(&mut self) {
        for si in 0..self.slots.len() {
            if !matches!(self.slots[si].mode, crate::model::Mode::Random | crate::model::Mode::Shuffle) {
                continue;
            }
            let id = self.slots[si].id.clone();
            // The new order as old indices: played and held tracks first, then the waiting ones shuffled.
            // What plays and what waits to resume stay out of the shuffle, and both follow their track (#7).
            let (mut order, mut wait): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
            for (i, t) in self.slots[si].tracks.iter().enumerate() {
                if t.st == Played::W && !self.is_held(&id, i) { wait.push(i) } else { order.push(i) }
            }
            for i in (1..wait.len()).rev() {
                let j = self.rng.below(i + 1);
                wait.swap(i, j);
            }
            order.extend(wait);
            let old = std::mem::take(&mut self.slots[si].tracks);
            self.slots[si].tracks = order.iter().map(|&i| old[i].clone()).collect();
            for n in self.now.iter_mut().chain(self.resume.iter_mut()) {
                if n.kind == Kind::Slot && n.id.as_deref() == Some(&id) {
                    // an index past the end stays so, for check() to drop
                    n.i = order.iter().position(|&i| i == n.i).unwrap_or(usize::MAX);
                }
            }
            self.pick_next(si);
        }
        self.toast = Some("Waiting tracks reshuffled".into());
    }

    pub fn set_next(&mut self, id: &str, i: usize) -> Result<(), String> {
        let si = self.slot_ix(id).ok_or_else(|| format!("no slot {id}"))?;
        if i >= self.slots[si].tracks.len() {
            return Err("no such track".into());
        }
        if self.is_now(Kind::Slot, Some(id), i) {
            self.toast = Some("That one is playing".into());
            return Ok(());
        }
        if self.is_held(id, i) {
            self.toast = Some("That one plays again after the goal song".into());
            return Ok(());
        }
        let s = &mut self.slots[si];
        if s.tracks[i].st == Played::X {
            s.tracks[i].st = Played::W;
            if s.next.is_none() {
                s.next = Some(i);
            }
            self.toast = Some(format!("{}: not played", s.tracks[i].t));
        } else {
            s.next = Some(i);
            self.toast = Some(format!("{} is next in {}", s.tracks[i].t, s.name));
        }
        Ok(())
    }

    pub fn queue_row(&mut self, i: usize) -> Result<(), String> {
        if i >= self.queue.len() {
            return Err("no such queue entry".into());
        }
        if self.is_now(Kind::Queue, None, i) {
            return Ok(());
        }
        if self.queue[i].st == Played::X {
            self.queue[i].st = Played::W;
            self.toast = Some(format!("{}: not played", self.queue[i].t));
        } else {
            self.play_queue(Some(i));
        }
        Ok(())
    }

    fn slot_track(&mut self, id: &str, i: usize) -> Result<&mut Track, String> {
        let si = self.slot_ix(id).ok_or_else(|| format!("no slot {id}"))?;
        self.slots[si].tracks.get_mut(i).ok_or_else(|| "no such track".to_string())
    }

    /// Apply a client's command.
    pub fn apply(&mut self, cmd: Command) -> Result<(), String> {
        match cmd {
            Command::PlaySlot { slot } => self.play_slot(&slot)?,
            Command::Next => self.next(),
            Command::Pause => self.pause(),
            Command::Fade => self.fade(),
            Command::Panic => self.panic(),
            Command::SetNext { slot, i } => self.set_next(&slot, i)?,
            Command::QueueRow { i } => self.queue_row(i)?,
            Command::Reshuffle => self.reshuffle(),
            Command::NewGame => self.new_game(),
            Command::Score { team, delta } => {
                let s = match team {
                    Team::Home => &mut self.score.home,
                    Team::Away => &mut self.score.away,
                };
                *s = (*s as i64 + delta as i64).max(0) as u32;
            }
            Command::ClockToggle => self.clock_run = !self.clock_run,
            Command::PeriodNext => {
                self.period = if self.period > 3 { 1 } else { self.period + 1 };
                self.clock = if self.period > 3 { 300.0 } else { 1200.0 };
                self.clock_run = false;
            }
            Command::Auto { on } => self.auto = on,
            Command::NudgeStart { slot, i, delta } => {
                let t = self.slot_track(&slot, i)?;
                t.start = (t.start + delta).clamp(0.0, (t.dur - 1.0).max(0.0));
            }
            Command::SetStart { slot, i, start } => {
                let t = self.slot_track(&slot, i)?;
                t.start = (start * 10.0).round() / 10.0;
                t.start = t.start.clamp(0.0, (t.dur - 1.0).max(0.0));
                let s = t.start;
                self.toast = Some(format!("Start set to {}:{:04.1}", (s / 60.0).floor(), s % 60.0));
            }
            Command::Preview { slot, i } => {
                self.slot_track(&slot, i)?;
                if let Some(n) = self.now.clone() {
                    self.mark_played(&n);
                }
                self.resume = None;
                let mut n = Now::slot(&slot, i);
                n.preview = true;
                self.begin(n, None);
            }
            Command::Teams { home, away } => {
                self.teams = Teams { home: home.clean(), away: away.clean() };
                if self.teams.home.name.is_empty() || self.teams.away.name.is_empty() {
                    return Err("Both teams need a name".into());
                }
            }
        }
        Ok(())
    }

    /// Let `dt` seconds pass. Returns true when more than the playhead and the clock changed.
    pub fn tick(&mut self, dt: f64) -> bool {
        let mut changed = false;
        if self.clock_run {
            self.clock = (self.clock - dt).max(0.0);
            if self.clock <= 0.0 {
                self.clock_run = false;
                changed = true;
            }
        }
        let Some(n) = self.now.clone() else { return changed };
        if n.fade > 0.0 {
            let left = n.fade - dt;
            if left <= 0.0 {
                self.now = None;
                self.mark_played(&n);
                self.resume = None;
                self.out.push(Effect::Stop);
                self.out.push(Effect::Volume(1.0));
                return true;
            }
            let Some(now) = self.now.as_mut() else { return changed };
            now.fade = left;
            now.pos += dt;
            self.out.push(Effect::Volume((left / FADE) as f32));
            return changed;
        }
        if n.paused {
            return changed;
        }
        let Some(end) = self.track(&n).map(Track::end) else {
            self.now = None;
            self.out.push(Effect::Stop);
            return true;
        };
        let Some(now) = self.now.as_mut() else { return changed };
        now.pos += dt;
        if now.pos >= end {
            self.finish();
            return true;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    fn game() -> Game {
        demo::game(None)
    }
    fn title(g: &Game) -> Option<String> {
        g.now.as_ref().and_then(|n| g.track(n)).map(|t| t.t.clone())
    }
    fn run(g: &mut Game, secs: f64) {
        for _ in 0..(secs * 10.0) as usize {
            g.tick(0.1);
        }
    }

    fn sp(id: &str) -> Track {
        Track {
            t: format!("Sp {id}"),
            a: "A".into(),
            src: Source::Spotify,
            path: Some(format!("spotify:track:{id}")),
            dur: 120.0,
            start: 0.0,
            len: 0.0,
            st: Played::W,
        }
    }

    #[test]
    fn tracks_from_a_link_go_to_a_slot_or_the_queue() {
        let mut g = game();
        let n = g.slots.iter().find(|s| s.id == "pause").unwrap().tracks.len();
        g.add_tracks(Some("pause"), vec![sp("a"), sp("b")]).unwrap();
        assert_eq!(g.slots.iter().find(|s| s.id == "pause").unwrap().tracks.len(), n + 2);
        assert_eq!(g.toast.take().as_deref(), Some("Added 2 tracks to Break music"));
        let q = g.queue.len();
        g.add_tracks(None, vec![sp("c")]).unwrap();
        assert_eq!(g.queue.len(), q + 1);
        assert_eq!(g.toast.take().as_deref(), Some("Added Sp c to the queue"));
        assert!(g.add_tracks(Some("nope"), vec![sp("d")]).is_err());
    }

    #[test]
    fn a_slot_whose_tracks_had_all_played_gets_a_next_track_when_one_is_added() {
        let mut g = game();
        g.panic();
        let si = g.slot_ix("away").unwrap();
        for t in &mut g.slots[si].tracks {
            t.st = Played::X;
        }
        g.slots[si].next = None;
        g.add_tracks(Some("away"), vec![sp("new")]).unwrap();
        let away = &g.slots[si];
        assert_eq!(away.next, Some(away.tracks.len() - 1));
    }

    #[test]
    fn a_track_that_cannot_play_is_not_marked_and_the_game_goes_on() {
        let mut g = game();
        g.add_tracks(None, vec![sp("bad")]).unwrap();
        g.auto = true;
        let i = g.queue.len() - 1;
        g.queue_row(i).unwrap();
        assert_eq!(title(&g).as_deref(), Some("Sp bad"));
        assert!(!g.track_failed("spotify:track:other", "x"), "only the track that plays");
        assert!(g.track_failed("spotify:track:bad", "could not be played: Spotify refused to stream it"));
        assert_eq!(g.queue[i].st, Played::W, "not marked as played");
        assert_eq!(g.toast.take().as_deref(), Some("Sp bad could not be played: Spotify refused to stream it"));
        assert!(g.now.is_none() || title(&g).is_some_and(|t| t != "Sp bad"), "it does not play the failed track again");
        g.add_tracks(None, vec![sp("bad2"), sp("good")]).unwrap();
        let j = g.queue.len() - 2;
        g.queue_row(j).unwrap();
        assert!(g.track_failed("spotify:track:bad2", "could not be played: Spotify refused to stream it"));
        assert_eq!(title(&g).as_deref(), Some("Sp good"), "auto-advance plays the entry after it");
    }

    #[test]
    fn a_goal_adds_to_the_score_interrupts_and_resumes() {
        let mut g = game();
        let before = title(&g).expect("demo starts playing");
        let home = g.score.home;
        g.play_slot("home").unwrap();
        assert_eq!(g.score.home, home + 1);
        assert_eq!(g.resume.as_ref().and_then(|r| g.track(r)).map(|t| t.t.clone()), Some(before.clone()));
        run(&mut g, 30.0);
        assert_eq!(title(&g), Some(before), "the interrupted track plays again");
        assert!(g.resume.is_none());
    }

    fn resume_title(g: &Game) -> Option<String> {
        g.resume.as_ref().and_then(|r| g.track(r)).map(|t| t.t.clone())
    }

    #[test]
    fn reshuffle_during_a_goal_song_brings_back_the_interrupted_track() {
        // #7: Break music (Shuffle) plays, a goal interrupts it, and the operator reshuffles.
        let mut g = game();
        g.rng = Rng(42);
        let before = title(&g).expect("demo starts playing break music");
        run(&mut g, 5.0);
        let pos = g.now.as_ref().unwrap().pos;
        g.play_slot("home").unwrap();
        let pause = g.slot_ix("pause").unwrap();
        for _ in 0..10 {
            g.reshuffle();
            assert_eq!(resume_title(&g), Some(before.clone()), "resume follows its track");
            assert_ne!(g.slots[pause].next, g.resume.as_ref().map(|r| r.i), "the waiting track is not also next");
        }
        while g.resume.is_some() {
            g.tick(0.1);
        }
        assert_eq!(title(&g), Some(before));
        assert_eq!(g.now.as_ref().unwrap().pos, pos, "at the position it had");
    }

    #[test]
    fn reshuffle_keeps_what_plays() {
        let mut g = game();
        g.rng = Rng(7);
        let before = title(&g).unwrap();
        for _ in 0..10 {
            g.reshuffle();
            assert_eq!(title(&g), Some(before.clone()));
        }
        let pause = &g.slots[g.slot_ix("pause").unwrap()];
        assert_eq!(pause.tracks.len(), 12, "every track is kept");
        assert_eq!(pause.tracks.iter().take_while(|t| t.st == Played::X).count(), 4, "played tracks first");
    }

    #[test]
    fn the_track_that_waits_to_resume_is_never_picked_as_next() {
        let mut g = game();
        g.rng = Rng(3);
        g.play_slot("home").unwrap();
        let pause = g.slot_ix("pause").unwrap();
        let held = g.resume.as_ref().unwrap().i;
        for _ in 0..50 {
            g.pick_next(pause);
            assert_ne!(g.slots[pause].next, Some(held));
        }
        g.set_next("pause", held).unwrap();
        assert_ne!(g.slots[pause].next, Some(held), "nor made next by hand");
        assert_eq!(g.toast.take().as_deref(), Some("That one plays again after the goal song"));
    }

    #[test]
    fn played_tracks_are_marked_and_a_slot_starts_over_when_all_have_played() {
        let mut g = game();
        g.panic();
        let waiting = g.slots.iter().find(|s| s.id == "away").unwrap().tracks.iter().filter(|t| t.st == Played::W).count();
        for _ in 0..waiting {
            g.play_slot("away").unwrap();
            run(&mut g, 30.0);
        }
        let away = g.slots.iter().find(|s| s.id == "away").unwrap();
        assert!(away.tracks.iter().all(|t| t.st == Played::X));
        assert_eq!(away.next, None);
        g.play_slot("away").unwrap();
        assert!(g.toast.as_deref().unwrap_or("").contains("starting from the top"));
    }

    #[test]
    fn fade_stops_after_three_seconds_and_marks_played() {
        let mut g = game();
        let n = g.now.clone().unwrap();
        g.fade();
        run(&mut g, 2.0);
        assert!(g.now.is_some());
        run(&mut g, 1.5);
        assert!(g.now.is_none());
        assert_eq!(g.track(&n).unwrap().st, Played::X);
        assert!(g.out.contains(&Effect::Stop));
    }

    #[test]
    fn a_game_pointing_at_nothing_is_checked_and_keeps_working() {
        // As from a hand-edited game.json or session file (#3).
        let mut g = game();
        let mut n = Now::queue(9_999);
        n.pos = 3.0;
        g.now = Some(n.clone());
        g.resume = Some(Now::slot("no-such-slot", 0));
        g.slots[0].next = Some(9_999);
        let dropped = g.check();
        assert_eq!(dropped.len(), 3, "{dropped:?}");
        assert!(g.now.is_none() && g.resume.is_none());
        assert!(g.slots[0].next.is_some_and(|i| i < g.slots[0].tracks.len()));
        assert!(g.check().is_empty());
        // Even unchecked, nothing panics: the bad entry is dropped as it is met.
        g.now = Some(n);
        assert!(g.tick(0.1));
        assert!(g.now.is_none());
        let id = g.slots[0].id.clone();
        g.apply(Command::PlaySlot { slot: id }).unwrap();
        run(&mut g, 1.0);
        assert!(title(&g).is_some());
    }

    #[test]
    fn next_plays_the_queue_and_new_game_clears_everything() {
        let mut g = game();
        g.next();
        assert_eq!(g.now.as_ref().map(|n| n.kind), Some(Kind::Queue));
        g.new_game();
        assert!(g.now.is_none());
        assert_eq!(g.score, Score::default());
        assert!(g.slots.iter().flat_map(|s| &s.tracks).all(|t| t.st == Played::W));
        assert!(g.slots.iter().all(|s| s.next.is_some()));
    }

    #[test]
    fn preview_marks_nothing_and_set_next_ungrays() {
        let mut g = game();
        g.panic();
        g.apply(Command::Preview { slot: "pp".into(), i: 2 }).unwrap();
        run(&mut g, 40.0);
        assert!(g.slots.iter().find(|s| s.id == "pp").unwrap().tracks.iter().all(|t| t.st == Played::W));
        let played = g.slots[0].tracks.iter().position(|t| t.st == Played::X).unwrap();
        g.apply(Command::SetNext { slot: g.slots[0].id.clone(), i: played }).unwrap();
        assert_eq!(g.slots[0].tracks[played].st, Played::W);
    }

    #[test]
    fn commands_parse_from_json() {
        let c: Command = serde_json::from_str(r#"{"cmd":"play_slot","slot":"home"}"#).unwrap();
        assert_eq!(c, Command::PlaySlot { slot: "home".into() });
        let c: Command = serde_json::from_str(r#"{"cmd":"score","team":"away","delta":-1}"#).unwrap();
        assert_eq!(c, Command::Score { team: Team::Away, delta: -1 });
    }

    #[test]
    fn team_names_are_cleaned() {
        let mut g = game();
        let t = |n: &str, s: &str| TeamInfo { name: n.into(), short: s.into() };
        g.apply(Command::Teams { home: t("  Norrby Lynx U16 ", ""), away: t("Sundby", "sun dby x") }).unwrap();
        assert_eq!(g.teams.home, t("Norrby Lynx U16", "NOR"));
        assert_eq!(g.teams.away.short, "SUND");
        assert!(g.apply(Command::Teams { home: t("", ""), away: t("A", "") }).is_err());
    }

    #[test]
    fn the_saved_game_loads_back() {
        let g = game();
        let json = serde_json::to_string(&g).unwrap();
        let back: Game = serde_json::from_str(&json).unwrap();
        assert_eq!(back.slots, g.slots);
        assert_eq!(back.now, g.now);
    }

    /// The game as a restart finds it: written to game.json and read back.
    fn restarted(g: &Game) -> Game {
        let mut back: Game = serde_json::from_str(&serde_json::to_string(g).unwrap()).unwrap();
        back.cue();
        back
    }

    #[test]
    fn a_restart_cues_what_played_and_plays_nothing() {
        // SE-17, #9: nothing plays by itself; the track waits, paused at its position.
        let mut g = game();
        run(&mut g, 5.0);
        let pos = g.now.as_ref().unwrap().pos;
        let mut g = restarted(&g);
        assert!(g.out.is_empty(), "nothing goes to the audio side: {:?}", g.out);
        let n = g.now.clone().unwrap();
        assert!(n.paused && n.cued);
        assert_eq!(n.pos, pos);
        assert!(!g.playing());
        run(&mut g, 3.0);
        assert!(g.out.is_empty(), "still nothing: {:?}", g.out);
        assert_eq!(g.now.as_ref().unwrap().pos, pos, "the playhead waits");
    }

    #[test]
    fn play_after_a_restart_starts_the_track_where_it_was() {
        // SE-17: the operator's Play (the pause key) starts it at the saved position, with no Resume of nothing.
        let mut g = game();
        run(&mut g, 5.0);
        let (pos, t) = (g.now.as_ref().unwrap().pos, title(&g).unwrap());
        let mut g = restarted(&g);
        g.apply(Command::Pause).unwrap();
        assert!(matches!(g.out.last(), Some(Effect::Play { title, start, .. }) if *title == t && *start == pos), "{:?}", g.out);
        assert!(!g.out.contains(&Effect::Resume));
        let n = g.now.clone().unwrap();
        assert!(!n.paused && !n.cued);
        g.out.clear();
        run(&mut g, 1.0);
        assert!(g.now.as_ref().unwrap().pos > pos, "it plays on");
        // and from then on Pause and Play are the usual pause and resume
        g.apply(Command::Pause).unwrap();
        g.apply(Command::Pause).unwrap();
        assert_eq!(g.out[g.out.len() - 2..], [Effect::Pause, Effect::Resume]);
    }

    #[test]
    fn a_track_paused_before_the_restart_sends_no_play_then_pause() {
        // #9: a paused Spotify track was sent Play then Pause, a short blip.
        let mut g = game();
        g.apply(Command::Pause).unwrap();
        let g = restarted(&g);
        assert!(g.out.is_empty());
        assert!(g.now.as_ref().unwrap().paused);
    }

    #[test]
    fn a_fade_cut_off_by_a_restart_comes_back_cued() {
        let mut g = game();
        g.apply(Command::Fade).unwrap();
        run(&mut g, 1.0);
        let mut g = restarted(&g);
        assert_eq!(g.now.as_ref().unwrap().fade, 0.0);
        run(&mut g, 10.0);
        assert!(g.now.is_some(), "it does not fade out by itself");
        assert!(g.out.is_empty());
        // Fade on a cued track starts it and fades it out
        g.apply(Command::Fade).unwrap();
        assert!(g.out.iter().any(|e| matches!(e, Effect::Play { .. })));
        run(&mut g, 10.0);
        assert!(g.now.is_none());
    }

    #[test]
    fn cued_is_never_saved() {
        let g = restarted(&game());
        let json = serde_json::to_string(&g).unwrap();
        assert!(!json.contains("cued"));
        assert!(g.now.as_ref().unwrap().paused, "paused is saved");
    }

    #[test]
    fn playing_is_a_track_whose_playhead_moves() {
        let mut g = game();
        assert!(g.playing());
        g.apply(Command::Pause).unwrap();
        assert!(!g.playing());
        g.apply(Command::Fade).unwrap();
        assert!(g.playing(), "a fade plays");
        g.apply(Command::Panic).unwrap();
        assert!(!g.playing());
    }
}
