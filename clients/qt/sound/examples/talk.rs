//! Talks to the arena from a terminal, to measure the delay:
//! `cargo run --release -p ovdj-desktop-sound --example talk -- HOST PORT SECONDS [MICROPHONE [TOKEN]]`; without arguments, the
//! microphones.

use std::time::Duration;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [host, port, secs, more @ ..] = &a[..] else {
        println!("{}", ovdj_desktop_sound::inputs());
        return;
    };
    let word = |i: usize| more.get(i).map_or("", String::as_str);
    let v = ovdj_desktop_sound::voice::Voice::start(host, port.parse().expect("a port"), word(1), "", "terminal", word(0));
    std::thread::sleep(Duration::from_millis(500));
    v.hold(true, 0.2, 0);
    for _ in 0..secs.parse::<u64>().expect("seconds") * 2 {
        std::thread::sleep(Duration::from_millis(500));
        println!("{}", v.status());
    }
    v.hold(false, 0.2, 0);
    std::thread::sleep(Duration::from_millis(300));
}
