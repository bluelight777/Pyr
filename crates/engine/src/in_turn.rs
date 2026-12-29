//! Answers, taken in in the order they were asked for (0.18).
//!
//! Whatever's asked of a server is waited for by a task of its own, so two answers that come together may be taken in the wrong way round. For most of what's asked that's all the same. The casino's hang on
//! each other: each brings the house's word for the next round and what my chips are, and with several games open there's more than one on its way. The older of two taken in last, and the next round was
//! out of step with the house.

use std::collections::HashMap;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::oneshot;

/// How long an answer that's here waits for one that was asked for before it. (That comes first, but if it's been lost.)
const LONG: Duration = Duration::from_secs(2);

/// For each server: who's last in the line, till their answer's been taken in.
#[derive(Default)]
pub(crate) struct InTurn(Mutex<HashMap<String, oneshot::Receiver<()>>>);

impl InTurn {
    /// Asks, and gets in line there: both at once, so that they stand in it as they were asked.
    pub(crate) fn asks<T>(&self, server: &str, ask: impl FnOnce() -> T) -> (T, Turn) {
        let mut last = self.0.lock();
        let (done, after) = oneshot::channel();
        (ask(), Turn { before: last.insert(server.into(), after), done })
    }
}

/// A place in the line.
pub(crate) struct Turn {
    before: Option<oneshot::Receiver<()>>,
    done: oneshot::Sender<()>,
}

impl Turn {
    /// Takes the answer in, once whoever's before it has done so; and then it's the next one's turn.
    pub(crate) async fn takes<R>(self, takes: impl FnOnce() -> R) -> R {
        if let Some(before) = self.before {
            let _ = tokio::time::timeout(LONG, before).await;
        }
        let taken = takes();
        let _ = self.done.send(());
        taken
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use super::*;

    /// (Dec 29) Fifty things asked one after another, whose answers come the wrong way round, and one of them not at all: they're taken in as they were asked for.
    #[tokio::test(flavor = "multi_thread")]
    async fn theyre_taken_in_as_they_were_asked_for() {
        let (line, taken) = (InTurn::default(), Arc::new(Mutex::new(Vec::new())));
        let (mut answers, mut all) = (Vec::new(), Vec::new());
        for i in 0..50u32 {
            let ((answer, comes), turn) = line.asks("here", oneshot::channel::<u32>);
            answers.push(answer);
            let taken = taken.clone();
            all.push(tokio::spawn(async move {
                let said = comes.await.ok();
                turn.takes(|| taken.lock().push((i, said))).await;
            }));
        }
        // (With a breath between them, as answers come; and no more than that in all, whatever a millisecond is on a PC that has its hands full: whoever isn't let in for two seconds gives up.)
        while let Some(answer) = answers.pop() {
            match answers.len() as u32 {
                17 => drop(answer),
                i => answer.send(i).unwrap(),
            }
            tokio::task::yield_now().await;
        }
        for t in all {
            t.await.unwrap();
        }
        assert_eq!(*taken.lock(), (0..50).map(|i| (i, (i != 17).then_some(i))).collect::<Vec<_>>());
    }

    /// One that's never answered holds the next one up for a moment and no longer, and nobody who asks somewhere else.
    #[tokio::test(flavor = "multi_thread")]
    async fn whats_lost_holds_nobody_up_for_long() {
        let line = InTurn::default();
        let (_, _never) = line.asks("here", || ());
        let (_, elsewhere) = line.asks("there", || ());
        let (_, next) = line.asks("here", || ());
        let t = Instant::now();
        elsewhere.takes(|| ()).await;
        assert!(t.elapsed() < LONG / 2);
        next.takes(|| ()).await;
        assert!(t.elapsed() >= LONG && t.elapsed() < LONG * 3);
    }
}
