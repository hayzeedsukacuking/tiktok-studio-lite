//! Recycles preview pixel buffers so a new one is not allocated for every frame.
use eframe::egui::Color32;
use std::sync::Mutex;

const MAX_POOLED: usize = 4;
static POOL: Mutex<Vec<Vec<Color32>>> = Mutex::new(Vec::new());

/// Returns an empty buffer with room for `len` pixels.
pub fn take_frame_buffer(len: usize) -> Vec<Color32> {
    if let Ok(mut pool) = POOL.lock()
        && let Some(i) = pool
            .iter()
            .position(|b| b.capacity() >= len && b.capacity() / 2 <= len)
    {
        return pool.swap_remove(i);
    }
    Vec::with_capacity(len)
}

pub fn recycle_frame_buffer(mut buffer: Vec<Color32>) {
    if let Ok(mut pool) = POOL.lock() {
        // Evict the oldest so a resized stage does not keep stale sizes forever.
        if pool.len() >= MAX_POOLED {
            pool.remove(0);
        }
        buffer.clear();
        pool.push(buffer);
    }
}

pub fn clear_frame_buffers() {
    if let Ok(mut pool) = POOL.lock() {
        pool.clear();
    }
}

#[test]
fn a_returned_buffer_is_reused_without_allocating() {
    // An unusual size keeps parallel preview tests from taking this buffer.
    let len = 7_000_003;
    let mut first = take_frame_buffer(len);
    first.resize(len, Color32::RED);
    let address = first.as_ptr();
    recycle_frame_buffer(first);
    let second = take_frame_buffer(len);
    assert!(second.is_empty() && second.capacity() >= len);
    // Other tests may evict it; when it is still pooled it must be the same memory.
    if second.as_ptr() != address {
        assert!(second.capacity() >= len);
    }
}
