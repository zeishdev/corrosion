//! An array bound to a statement must be freed with it. This has its own binary
//! to count allocations.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};

use corro_types::sqlite::unnest_param;
use rusqlite::{params, Connection};

static LIVE: AtomicIsize = AtomicIsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as isize, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Ordering::SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn bound_arrays_are_freed() -> rusqlite::Result<()> {
    let conn = Connection::open_in_memory()?;
    let bind = || -> rusqlite::Result<()> {
        let array = unnest_param((0..100).map(|_| "x".repeat(100)));
        conn.prepare("SELECT ?1")?
            .query_row(params![array], |_| Ok(()))
    };
    bind()?;
    let before = LIVE.load(Ordering::SeqCst);
    for _ in 0..100 {
        bind()?;
    }
    let grew = LIVE.load(Ordering::SeqCst) - before;
    assert!(grew < 100_000, "{grew} bytes were not freed");
    Ok(())
}
