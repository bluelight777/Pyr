//! A shortcut that's a key on its own only types in Pyr's own boxes: in its own window while that's in front, and in a
//! share's that's out in a window of its own (0.17.3), which has the keys when Pyr's own hasn't.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pyr_engine::{Engine, EngineOptions};

#[test]
fn whats_typed_in_any_of_pyrs_windows_is_typed() {
    let dir = std::env::temp_dir().join(format!("pyr-typing-{}", pyr_proto::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let e = Engine::start(EngineOptions { config_dir: Some(dir), push_to_talk: false, ..Default::default() }).unwrap();
    let front = Arc::new(AtomicBool::new(true));
    let f = front.clone();
    e.set_focus_probe(move || Some(f.load(Ordering::Relaxed)));
    assert!(!e.shared.typing_now());
    // Pyr's own box has the keys while its window's in front, and no longer.
    e.set_typing(true);
    assert!(e.shared.typing_now());
    front.store(false, Ordering::Relaxed);
    assert!(!e.shared.typing_now(), "a game has them");
    // Words on a share that's out: its window's in front, not Pyr's own.
    e.set_typing_aside(3, true);
    assert!(e.shared.typing_now());
    e.set_typing(false);
    assert!(e.shared.typing_now());
    // On to another's before the first one says it has them no more, and out of that.
    e.set_typing_aside(4, true);
    e.set_typing_aside(3, false);
    assert!(e.shared.typing_now(), "the fourth has them");
    e.set_typing_aside(4, false);
    assert!(!e.shared.typing_now());
    e.shutdown();
}
