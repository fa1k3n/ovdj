//! Listens to a server's headphones from a terminal, to try the network and the output:
//! `cargo run --release -p ovdj-desktop-sound --example listen -- HOST PORT SECONDS [OUTPUT [TOKEN]]`; without arguments, the outputs.

use std::time::Duration;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [host, port, secs, more @ ..] = &a[..] else {
        println!("{}", ovdj_desktop_sound::outputs());
        return;
    };
    let word = |i: usize| more.get(i).map_or("", String::as_str);
    let l = ovdj_desktop_sound::Listen::start(host, port.parse().expect("a port"), word(1), "", word(0));
    for _ in 0..secs.parse::<u64>().expect("seconds") {
        std::thread::sleep(Duration::from_secs(1));
        println!("{}", l.status());
    }
}
