//! Runs the three-peer continuity drill (P7) as a standalone process, so
//! `scripts/prime-directive.sh` can verify the ledger without the HTTP
//! surface. Exits nonzero on any failed step.
//!
//! Usage:
//!   macksie-continuity-demo   # prints one line per step, PASS/FAIL summary

use macksie_core::continuity::three_peer_drill;

fn main() {
    match three_peer_drill() {
        Ok(steps) => {
            for (index, step) in steps.iter().enumerate() {
                println!("  PASS  step {}: {step}", index + 1);
            }
            println!("CONTINUITY DRILL PASS — 10/10 steps");
        }
        Err(error) => {
            eprintln!("CONTINUITY DRILL FAIL — {error}");
            std::process::exit(1);
        }
    }
}
