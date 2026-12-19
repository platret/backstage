use backstage_control::Remembered;
use backstage_core::{files::Token, outcomes::Outcome, process::Group, transport::Transport};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::{Instant, sleep, timeout_at};

const PATIENCE: Duration = Duration::from_secs(2);

const AGAIN: Duration = Duration::from_millis(50);

pub(super) fn ask(services: &[Transport], generations: &[String]) -> Vec<Remembered> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map(|runtime| runtime.block_on(ask_each(services, generations)))
                    .unwrap_or_default()
            })
            .join()
            .unwrap_or_default()
    })
}

async fn ask_each(services: &[Transport], generations: &[String]) -> Vec<Remembered> {
    let until = Instant::now() + PATIENCE;
    let mut remembered = Vec::new();
    for generation in generations {
        for service in services {
            let Ok(Some(reply)) = timeout_at(until, outcome(service, generation)).await else {
                continue;
            };
            remembered.extend(settled(generation, &reply));
            break;
        }
    }
    remembered
}

async fn outcome(service: &Transport, generation: &str) -> Option<Value> {
    let change = Token::parse(generation)?;
    loop {
        let answer = service
            .call(&json!({"op": "outcome", "change": change}))
            .await
            .ok()?;
        if matches!(Outcome::deserialize(&answer), Ok(Outcome::Running)) {
            sleep(AGAIN).await;
            continue;
        }
        return Outcome::remembered(&answer);
    }
}

fn settled(generation: &str, reply: &Value) -> Option<Remembered> {
    let left = reply["boot"]
        .as_str()
        .map(str::to_owned)
        .zip(Group::deserialize(&reply["group"]).ok());
    let command = reply.get("timedOut").is_some();
    if reply["uncertain"] == true && reply["ended"] != true || command && left.is_none() {
        return None;
    }
    Some(Remembered {
        generation: generation.to_owned(),
        left,
    })
}

#[cfg(test)]
#[path = "remembered_tests.rs"]
mod tests;
