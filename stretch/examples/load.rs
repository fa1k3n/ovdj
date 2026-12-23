//! What one stretched song costs this computer: `cargo run --release -p ovdj-stretch --example load`. Asked for 10 ms at a
//! time, as a sound card does. The longest part says whether it would be heard: it must stay well under 10 ms.
use std::time::Instant;

use ovdj_stretch::{Knot, Warp};

fn main() {
    const RATE: u32 = 48_000;
    let mut seed = 1u32;
    let song: Vec<f32> = (0..RATE as usize * 2 * 70)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let t = (i / 2) as f32 / RATE as f32;
            let noise = (seed >> 8) as f32 / (1 << 23) as f32 - 1.0;
            0.3 * noise * (-(t % 0.48) * 20.0).exp() + 0.1 * (t * 1382.0).sin() + 0.1 * (t * 2073.0).sin()
        })
        .collect();
    for (what, wanted) in [("8 % faster", 0.92), ("8 % slower", 1.08)] {
        let last = 60 * RATE as u64;
        let t = Instant::now();
        let mut w = Warp::new(
            song.clone().into_iter(),
            2,
            RATE,
            0,
            vec![Knot { heard: 0, song: 0 }, Knot { heard: last, song: (last as f64 / wanted) as u64 }],
        );
        let ready = t.elapsed();
        let mut times: Vec<f64> = (0..50 * 100)
            .map(|_| {
                let t = Instant::now();
                let sum: f32 = w.by_ref().take(RATE as usize / 100 * 2).sum();
                std::hint::black_box(sum);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        let all: f64 = times.iter().sum();
        times.sort_by(f64::total_cmp);
        let at = |p: f64| times[((times.len() - 1) as f64 * p) as usize];
        println!(
            "{what}: {:.1} % of one core; 10 ms of sound take {:.2} ms, 1 in 100 over {:.2}, the longest {:.2}; made ready in {:.0} ms",
            all / 50_000.0 * 100.0,
            at(0.5),
            at(0.99),
            at(1.0),
            ready.as_secs_f64() * 1e3
        );
    }
}
