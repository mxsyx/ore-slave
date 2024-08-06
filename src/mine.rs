use std::time::Instant;

use drillx::{
    equix::{self},
    Hash, Solution,
};

use crate::Slave;

impl Slave {
    pub fn mine(
        &self,
        challenge: [u8; 32],
        min_difficulty: u32,
        nonce_start: u64,
        nonce_end: u64,
    ) -> Solution {
        tracing::info!("Mining with {} threads", self.threads);

        // Run drillx
        let solution = Self::find_hash_par(
            challenge,
            self.threads,
            min_difficulty,
            nonce_start,
            nonce_end,
        );

        solution
    }

    fn find_hash_par(
        challenge: [u8; 32],
        threads: u64,
        min_difficulty: u32,
        nonce_start: u64,
        nonce_end: u64,
    ) -> Solution {
        let handles: Vec<_> = (0..threads)
            .map(|i| {
                std::thread::spawn({
                    let mut memory = equix::SolverMemory::new();
                    move || {
                        let timer = Instant::now();
                        let mut nonce = (nonce_end - nonce_start)
                            .saturating_div(threads)
                            .saturating_mul(i)
                            + nonce_start;
                        let mut best_nonce = nonce;
                        let mut best_difficulty = 0;
                        let mut best_hash = Hash::default();
                        loop {
                            // Create hash
                            if let Ok(hx) = drillx::hash_with_memory(
                                &mut memory,
                                &challenge,
                                &nonce.to_le_bytes(),
                            ) {
                                let difficulty = hx.difficulty();
                                if difficulty.gt(&best_difficulty) {
                                    best_nonce = nonce;
                                    best_difficulty = difficulty;
                                    best_hash = hx;
                                }
                            }

                            // Exit if time has elapsed
                            if nonce % 100 == 0 {
                                if timer.elapsed().as_secs().ge(&55) {
                                    if best_difficulty.gt(&min_difficulty) {
                                        // Mine until min difficulty has been met
                                        break;
                                    }
                                } else if i == 0 {
                                    // progress_bar.set_message(format!(
                                    //     "Mining... ({} sec remaining)",
                                    //     cutoff_time.saturating_sub(timer.elapsed().as_secs()),
                                    // ));
                                }
                            }

                            // Increment nonce
                            nonce += 1;
                        }

                        // Return the best nonce
                        (best_nonce, best_difficulty, best_hash)
                    }
                })
            })
            .collect();

        // Join handles and return best nonce
        let mut best_nonce = 0;
        let mut best_difficulty = 0;
        let mut best_hash = Hash::default();
        for h in handles {
            if let Ok((nonce, difficulty, hash)) = h.join() {
                if difficulty > best_difficulty {
                    best_difficulty = difficulty;
                    best_nonce = nonce;
                    best_hash = hash;
                }
            }
        }

        // // Update log
        // progress_bar.finish_with_message(format!(
        //     "Best hash: {} (difficulty: {})",
        //     bs58::encode(best_hash.h).into_string(),
        //     best_difficulty
        // ));

        Solution::new(best_hash.d, best_nonce.to_le_bytes())
    }
}
