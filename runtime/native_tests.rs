// The rules for foreign ranges, on addresses that stand for nothing: only the
// tables are asked, and no address is ever read. One test, as the tables are
// those of the whole runtime
use super::*;

fn live(at: usize, size: usize) {
    blocks().insert(at, Block { size, align: 1, line: 0 });
}

fn says(found: Option<String>, part: &str) {
    assert!(found.as_deref().is_some_and(|s| s.contains(part)), "{part}: {found:?}");
}

#[test]
fn foreign_ranges_and_what_nawa_knows() {
    TRACKING.store(true, Ordering::Relaxed);
    live(1000, 100);
    live(2000, 1);                                   // Memory.allocate of T(0)
    owned_ranges().insert(3000, 16);                 // 9 items: 16 bytes of storage
    freed().blocks.insert(4000, (64, 8, 0));

    // Starts outside and overlaps the beginning
    says(refused(990, 11), "runs into memory of NAWA");
    // Ends exactly where the block starts
    assert_eq!(refused(990, 10), None);
    // Starts inside, at the base, in the middle and at the last byte
    for start in [1000, 1050, 1099] {
        says(refused(start, 1), "Memory.allocate");
        says(refused(start, 0), "Memory.allocate");
    }
    // Covers it completely
    says(refused(900, 500), "runs into memory of NAWA");
    // One past the end is outside, with or without bytes
    assert_eq!(refused(1100, 0), None);
    assert_eq!(refused(1100, 8), None);
    // A block of no items is still a block
    says(refused(2000, 0), "Memory.allocate");
    // Owned storage, its items and its padding
    says(refused(3000, 0), "owned buffer");
    says(refused(3009, 1), "owned buffer");
    says(refused(3015, 4), "owned buffer");
    says(refused(2990, 20), "runs into memory of NAWA");
    assert_eq!(refused(3016, 8), None);
    // Freed and still held: from inside and from outside
    says(refused(4000, 0), "use after free");
    says(refused(4063, 8), "use after free");
    says(refused(3990, 11), "runs into memory of NAWA");
    assert_eq!(refused(4064, 8), None);
    // Arithmetic that leaves memory
    says(refused(usize::MAX - 4, 8), "runs into memory of NAWA");

    // What Nawa.FFI may read
    assert_eq!(unreadable(1000, 100), None);
    says(unreadable(1000, 101), "past the end of their block");
    says(unreadable(3000, 4), "for one call only");
    says(unreadable(4000, 4), "use after free");
    says(unreadable(3990, 20), "into memory of NAWA");
    assert_eq!(unreadable(5000, 20), None);
    assert_eq!(unreadable(3000, 0), None);

    // A foreign address that NAWA takes later is refused from then on
    assert_eq!(refused(6000, 0), None);
    live(6000, 8);
    says(refused(6000, 0), "Memory.allocate");
}
