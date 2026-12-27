// Green threads: which task runs next. One runs at a time, and it gives way
// only by asking to, so the order is the same on every run. The VM and the
// runtime of "nawa build" share this; "T" is what each keeps of a task.
use std::collections::VecDeque;

/// Why the running task stops
pub enum Why {
    Done,
    Pause,      // Lets the others run first
    Park(i64),  // Until "wake" of this number
    Sleep(i64), // Milliseconds
    WaitAll,    // The main task, ended: until no other is left
}

pub const DEADLOCK: &str = "deadlock: every task is waiting for another";

pub struct Tasks<T> {
    ready: VecDeque<T>,
    parked: Vec<(i64, T)>,
    sleeping: Vec<(i64, T)>, // With the time each wakes, in the order they slept
    main: Option<T>,         // Waiting for all the others
    clock: i64,              // Moves only when every task is waiting
    numbers: i64,
}

impl<T> Default for Tasks<T> {
    fn default() -> Self {
        Tasks {
            ready: VecDeque::new(),
            parked: Vec::new(),
            sleeping: Vec::new(),
            main: None,
            clock: 0,
            numbers: 0,
        }
    }
}

impl<T> Tasks<T> {
    pub fn start(&mut self, task: T) {
        self.ready.push_back(task);
    }

    /// A number to park on, not given before
    pub fn number(&mut self) -> i64 {
        self.numbers += 1;
        self.numbers
    }

    pub fn wake(&mut self, number: i64) {
        for (on, task) in std::mem::take(&mut self.parked) {
            if on == number {
                self.ready.push_back(task);
            } else {
                self.parked.push((on, task));
            }
        }
    }

    /// Whether any task besides the running one is left
    pub fn others(&self) -> bool {
        !self.ready.is_empty() || !self.parked.is_empty() || !self.sleeping.is_empty()
    }

    /// Takes out a waiting task, when the program ends with an error
    pub fn take(&mut self, is: impl Fn(&T) -> bool) -> Option<T> {
        if let Some(at) = self.ready.iter().position(&is) {
            return self.ready.remove(at);
        }
        for list in [&mut self.parked, &mut self.sleeping] {
            if let Some(at) = list.iter().position(|(_, t)| is(t)) {
                return Some(list.remove(at).1);
            }
        }
        self.main.take().filter(|t| is(t))
    }

    /// The tasks that are not running
    pub fn waiting(&self) -> impl Iterator<Item = &T> {
        self.ready.iter()
            .chain(self.parked.iter().map(|(_, t)| t))
            .chain(self.sleeping.iter().map(|(_, t)| t))
            .chain(self.main.iter())
    }

    /// Puts the running task away ("None" when it is done), and gives the one
    /// to run now, which may be itself. "None": nothing is left to run
    pub fn switch(&mut self, current: Option<T>, why: Why) -> Result<Option<T>, &'static str> {
        if let Some(task) = current {
            match why {
                Why::Done => {}
                Why::Pause => self.ready.push_back(task),
                Why::Park(number) => self.parked.push((number, task)),
                Why::Sleep(time) => {
                    self.sleeping.push((self.clock.saturating_add(time.max(0)), task));
                }
                Why::WaitAll => self.main = Some(task),
            }
        }
        loop {
            if let Some(task) = self.ready.pop_front() {
                return Ok(Some(task));
            }
            if let Some(first) = self.sleeping.iter().map(|(at, _)| *at).min() {
                let time = u64::try_from(first - self.clock).unwrap_or(0);
                std::thread::sleep(std::time::Duration::from_millis(time));
                self.clock = first;
                for (at, task) in std::mem::take(&mut self.sleeping) {
                    if at <= first {
                        self.ready.push_back(task);
                    } else {
                        self.sleeping.push((at, task));
                    }
                }
                continue;
            }
            if !self.parked.is_empty() {
                return Err(DEADLOCK);
            }
            return Ok(self.main.take());
        }
    }
}
