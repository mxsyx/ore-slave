use std::sync::Arc;

use async_trait::async_trait;
use ezsockets::Error;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::JoinHandle;

use crate::mine::resolve;

pub enum Call {}

pub type Session = Arc<ezsockets::Client<SlaveSession>>;

pub struct SlaveSession {
    pub ws: Session,
    pub threads: u64,
}

#[derive(Serialize, Deserialize)]
pub struct Message {
    pub event: String,
    pub payload: serde_json::Value,
}

#[derive(Deserialize)]
struct MinePayload {
    challenge: String,
    min_difficulty: u32,
    nonce_start: String,
    nonce_end: String,
}

fn mine(slave_session: &SlaveSession, message: Message) -> Result<JoinHandle<()>, Error> {
    tracing::info!("Received mine task");

    let ws = Arc::clone(&slave_session.ws);
    let threads = slave_session.threads;

    let payload = serde_json::from_value::<MinePayload>(message.payload)?;
    match hex::decode(payload.challenge.clone()) {
        Ok(vec) => {
            let challenge: [u8; 32] = match vec.try_into() {
                Ok(bytes) => bytes,
                Err(_) => return Err(Error::from("Failed to convert Vec<u8> to [u8; 32]")),
            };

            let min_difficulty = payload.min_difficulty;
            let nonce_start = payload.nonce_start.parse::<u64>()?;
            let nonce_end = payload.nonce_end.parse::<u64>()?;

            tracing::info!(
                "challenge: {}, min_difficulty: {}, nonce_start: {}, nonce_end: {}",
                payload.challenge,
                min_difficulty,
                nonce_start,
                nonce_end
            );

            Ok(tokio::task::spawn_blocking(move || {
                tracing::info!("Mining with {} threads", threads);
                let solution = resolve(challenge, threads, min_difficulty, nonce_start, nonce_end);
                tracing::info!(
                    "Solution found, difficulty {}, submitting...",
                    solution.to_hash().difficulty()
                );
                ws.send(
                    "submit",
                    json!({
                        "challenge": payload.challenge,
                        "digest": hex::encode(solution.d),
                        "nonce": hex::encode(solution.n),
                    }),
                )
            }))
        }
        Err(_) => {
            return Err(Error::from("Failed to decode hex"));
        }
    }
}

#[async_trait]
impl ezsockets::ClientExt for SlaveSession {
    type Call = Call;

    async fn on_text(&mut self, text: String) -> Result<(), Error> {
        let message = serde_json::from_str::<Message>(&text)?;

        match message.event.as_str() {
            "mine" => {
                mine(self, message)?;
            }
            "submit_ok" => {
                tracing::info!("Submit accepted");
            }
            "error" => {
                tracing::error!("{}", message.payload);
            }
            _ => {}
        }

        Ok(())
    }

    async fn on_binary(&mut self, _: Vec<u8>) -> Result<(), Error> {
        Ok(())
    }

    async fn on_call(&mut self, _: Self::Call) -> Result<(), Error> {
        Ok(())
    }
}

pub trait SendTrait {
    fn send<T: Serialize>(&self, event: &str, payload: T);
}

impl SendTrait for Session {
    fn send<T: Serialize>(&self, event: &str, payload: T) {
        let message = Message {
            event: event.to_string(),
            payload: serde_json::to_value(payload).unwrap(),
        };
        self.text(serde_json::to_string(&message).unwrap()).unwrap();
    }
}
