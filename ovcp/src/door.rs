//! What of the hub the edges and the scripts may see (#560): a turn on it, with a door for each kind of news, and the words of its
//! interface. They come here and never go to the hub itself; what is no door here, they cannot reach.

use std::sync::Arc;

use ovdj_names::Message;
use serde_json::Value;

use crate::feed;
use crate::grid::Grid;
use crate::hub::Hub;
use crate::line::Addr;
use crate::words::{Hearing, MediaChange, Source, Vitals};

pub use crate::hub::{Done, Follows, Id, Job, JobOp, LogFile, LogStore, Out, SessionFile, State, Store, slug, spotify_json};
pub use crate::ports::{Entry, Host, Led, Refused, Scripts};

/// One turn on the hub: nothing else comes between. Each of these is the hub's own, where it is told what it does.
pub struct Turn<'a>(&'a mut Hub);

impl Turn<'_> {
    #[cfg(feature = "server")]
    pub(crate) fn on(hub: &mut Hub) -> Turn<'_> {
        Turn(hub)
    }

    pub fn connect(&mut self) -> Id {
        self.0.connect()
    }

    pub fn connect_by(&mut self, trusted: bool, secure: bool, desk: bool, from: &str) -> Id {
        self.0.connect_by(trusted, secure, desk, from)
    }

    #[cfg(feature = "mcp")]
    pub fn connect_paired(&mut self, token: &str) -> Option<Id> {
        self.0.connect_paired(token)
    }

    pub fn disconnect(&mut self, id: Id) {
        self.0.disconnect(id)
    }

    pub fn allowed(&self, id: Id, text: &str) -> bool {
        self.0.allowed(id, text)
    }

    pub fn lanes_in_use(&self) -> Vec<Addr> {
        self.0.lanes_in_use()
    }

    pub fn awake(&self, now: u64) -> bool {
        self.0.awake(now)
    }

    pub fn line(&mut self, id: Id, text: &str, now: u64) -> Out {
        self.0.line(id, text, now)
    }

    pub fn garbled(&mut self, id: Id, text: &str, now: u64) -> Out {
        self.0.garbled(id, text, now)
    }

    pub fn tick(&mut self, now: u64) -> Out {
        self.0.tick(now)
    }

    pub fn flush(&mut self) {
        self.0.flush()
    }

    pub fn scripts(&mut self, texts: &[(String, String)], now: u64) -> Out {
        self.0.scripts(texts, now)
    }

    pub fn pin(&mut self, now: u64) -> (Option<String>, u64) {
        self.0.pin(now)
    }

    pub fn spoil_link(&mut self, code: &str) -> Out {
        self.0.spoil_link(code)
    }

    pub fn web_port(&mut self, port: u16, now: u64) -> Out {
        self.0.web_port(port, now)
    }

    pub fn talk_start(&mut self, who: &str, channel: Option<u32>, duck: f64, now: u64) -> (Out, Result<(), Option<String>>) {
        self.0.talk_start(who, channel, duck, now)
    }

    pub fn talk_end(&mut self, who: &str, now: u64) -> Out {
        self.0.talk_end(who, now)
    }

    pub fn network(&mut self, network: Value, now: u64) -> Out {
        self.0.network(network, now)
    }
    pub fn network_to(&mut self, venue: Option<&str>, now: u64) -> Out {
        self.0.network_to(venue, now)
    }

    pub fn output_level(&mut self, level: crate::line::OutputLevel, now: u64) -> Out {
        self.0.output_level(level, now)
    }

    pub fn update(&mut self, update: Value, now: u64) -> Out {
        self.0.update(update, now)
    }

    pub fn games_wanted(&mut self, date: &str, today: &str, now: u64) -> Option<Source> {
        self.0.games_wanted(date, today, now)
    }

    pub fn games(&mut self, site: Source, date: &str, games: &[feed::Listed], today: &str, time: &str, now: u64) {
        self.0.games(site, date, games, today, time, now)
    }

    pub fn scoreboard(&mut self, running: Option<bool>, now: u64) -> Out {
        self.0.scoreboard(running, now)
    }

    pub fn follows(&self) -> Follows {
        self.0.follows()
    }

    pub fn feed_roster(&mut self, site: Source, game: &str, roster: feed::Roster) {
        self.0.feed_roster(site, game, roster)
    }

    pub fn feed_page(&mut self, site: Source, game: &str, page: feed::Page) -> Out {
        self.0.feed_page(site, game, page)
    }

    pub fn feed_failed(&mut self, site: Source, game: &str) -> Out {
        self.0.feed_failed(site, game)
    }

    pub fn spotify_status(&mut self, status: Value, now: u64) -> Out {
        self.0.spotify_status(status, now)
    }

    pub fn spotify_failed(&mut self, clip: &str, now: u64) -> Out {
        self.0.spotify_failed(clip, now)
    }

    pub fn spotify_done(&mut self, job: Job, done: Done, now: u64) -> Out {
        self.0.spotify_done(job, done, now)
    }

    pub fn media(&mut self, change: &MediaChange, now: u64) -> Out {
        self.0.media(change, now)
    }

    pub fn media_read(&mut self, change: &MediaChange, now: u64) -> Out {
        self.0.media_read(change, now)
    }

    pub fn reading(&mut self, n: usize, of: usize, now: u64) -> Out {
        self.0.reading(n, of, now)
    }

    pub fn measured(&mut self, n: usize, of: usize, now: u64) -> Out {
        self.0.measured(n, of, now)
    }

    pub fn tempo(&mut self, clip: &str, tempo: u32, now: u64) -> Out {
        self.0.tempo(clip, tempo, now)
    }

    pub fn beats(&mut self, clip: &str, beats: Arc<Grid>) {
        self.0.beats(clip, beats)
    }

    pub fn sounds(&mut self, lane: Addr, clip: &str, now: u64) -> Out {
        self.0.sounds(lane, clip, now)
    }

    pub fn no_sound_of(&mut self, lane: Addr, clip: &str, now: u64) -> Out {
        self.0.no_sound_of(lane, clip, now)
    }

    pub fn failed_take(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        self.0.failed_take(lane, take, now)
    }
    pub fn waits_take(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        self.0.waits_take(lane, take, now)
    }
    pub fn stalled_take(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        self.0.stalled_take(lane, take, now)
    }

    pub fn position(&mut self, lane: Addr, take: u64, ms: u64, length: Option<u64>, now: u64) -> Out {
        self.0.position(lane, take, ms, length, now)
    }

    pub fn switched(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        self.0.switched(lane, take, now)
    }

    pub fn spectrum(&mut self, channel: u32, h: Hearing) -> Out {
        self.0.spectrum(channel, h)
    }

    pub fn vitals(&mut self, v: &Vitals, now: u64) -> Out {
        self.0.vitals(v, now)
    }

    pub fn no_ahead(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        self.0.no_ahead(lane, take, now)
    }

    pub fn ended(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        self.0.ended(lane, take, now)
    }

    pub fn dropouts(&mut self, channel: u32, n: usize, more: u32) -> Out {
        self.0.dropouts(channel, n, more)
    }

    pub fn output_of(&mut self, channel: u32, n: usize, state: &str, error: Option<Message>, name: Option<&str>, now: u64) -> Out {
        self.0.output_of(channel, n, state, error, name, now)
    }
}
