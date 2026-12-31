// The states of a library, and who may change them. One test, as the state is
// that of the whole process
use super::*;

fn elsewhere<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(work).join().unwrap()
}

#[test]
fn the_states_of_a_library() {
    assert_eq!(change(READY, ACTIVE), Err(NOT_INITIALIZED));
    assert_eq!(change(READY, SHUTTING_DOWN), Err(NOT_INITIALIZED));

    // Many threads at once: one starts, the others are told it is not theirs
    let gate = std::sync::Arc::new(std::sync::Barrier::new(8));
    let all: Vec<_> = (0..8)
        .map(|_| {
            let gate = gate.clone();
            std::thread::spawn(move || {
                gate.wait();
                begin()
            })
        })
        .collect();
    let answers: Vec<i32> = all.into_iter().map(|one| one.join().unwrap()).collect();
    assert_eq!(answers.iter().filter(|&&a| a == PROCEED).count(), 1, "{answers:?}");
    assert_eq!(answers.iter().filter(|&&a| a == WRONG_THREAD).count(), 7, "{answers:?}");

    // The owner ended: no later thread becomes it, whatever identifier the
    // system gives that thread
    for _ in 0..20 {
        assert_eq!(elsewhere(begin), WRONG_THREAD);
    }

    STATE.store(UNINITIALIZED, SeqCst);
    assert_eq!(begin(), PROCEED);
    assert_eq!(begin(), REENTRANT); // While it starts
    assert_eq!(change(READY, ACTIVE), Err(REENTRANT));
    assert_eq!(change(INITIALIZING, READY), Ok(()));
    assert_eq!(begin(), ALREADY_INITIALIZED);
    assert_eq!(elsewhere(begin), WRONG_THREAD);
    assert_eq!(elsewhere(|| change(READY, ACTIVE)), Err(WRONG_THREAD));
    assert_eq!(elsewhere(|| change(READY, SHUTTING_DOWN)), Err(WRONG_THREAD));

    assert_eq!(change(READY, ACTIVE), Ok(()));
    assert_eq!(begin(), REENTRANT);
    assert_eq!(change(READY, ACTIVE), Err(REENTRANT));
    assert_eq!(change(READY, SHUTTING_DOWN), Err(REENTRANT));
    assert_eq!(change(ACTIVE, READY), Ok(()));

    assert_eq!(change(READY, SHUTTING_DOWN), Ok(()));
    assert_eq!(change(SHUTTING_DOWN, SHUT), Ok(()));
    assert_eq!(begin(), SHUT_DOWN);
    assert_eq!(change(READY, ACTIVE), Err(SHUT_DOWN));
    assert_eq!(change(READY, SHUTTING_DOWN), Err(SHUT_DOWN));
    assert_eq!(elsewhere(begin), SHUT_DOWN);

    // This thread's stack has room to start on
    assert!(stack_floor().is_some());
}
