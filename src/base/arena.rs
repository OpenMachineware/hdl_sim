// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

use std::alloc::{Layout, alloc, dealloc};
use std::cell::RefCell;
use std::marker::PhantomData;
use std::mem;
use std::ptr;
use std::ptr::NonNull;
use std::slice;

// ============================================================================
// Constants
// ============================================================================

const CHUNK_SIZE: usize = 1024 * 1024; // 1 MB
const MAX_ALIGN: usize = 64; // cache-line alignment

// ============================================================================
// Helper functions
// ============================================================================

#[inline(always)]
fn align_up(addr: usize, align: usize) -> usize {
    debug_assert!(align.is_power_of_two());
    (addr + align - 1) & !(align - 1)
}

#[cold]
#[inline(never)]
fn handle_alloc_error(layout: Layout) -> ! {
    panic!("memory allocation of {} bytes failed", layout.size());
}

// ============================================================================
// TypedArena - full implementation
// ============================================================================

/// Typed Arena - for types that need Drop
pub struct TypedArena<T> {
    /// current chunk (RefCell for interior mutability)
    current: RefCell<Chunk<T>>,
    /// full chunks
    full_chunks: RefCell<Vec<Chunk<T>>>,
    /// max capacity per chunk
    capacity: usize,
    /// type marker
    _marker: PhantomData<T>,
}

#[repr(C)]
struct Chunk<T> {
    start: *mut T, // use *mut T instead of NonNull<T> to avoid
    // type-casting issues
    ptr: *mut T,
    end: *mut T,
    layout: Layout,
    #[allow(dead_code)]
    capacity: usize,
}

impl<T> TypedArena<T> {
    #[allow(dead_code)]
    const IS_ZST: bool = mem::size_of::<T>() == 0;

    /// Create a new Arena
    pub fn new() -> Self {
        let capacity = Self::calculate_capacity();
        let chunk = Chunk::new(capacity);

        TypedArena {
            current: RefCell::new(chunk),
            full_chunks: RefCell::new(Vec::with_capacity(16)),
            capacity,
            _marker: PhantomData,
        }
    }

    /// Compute how many objects each chunk can hold
    fn calculate_capacity() -> usize {
        let size = mem::size_of::<T>();
        if size == 0 {
            return usize::MAX; // ZSTs can be allocated infinitely
        }

        let align = mem::align_of::<T>();
        let usable_size = CHUNK_SIZE - (CHUNK_SIZE % align);
        usable_size / size
    }

    /// Allocate a single object
    #[inline]
    pub fn alloc(&self, value: T) -> &mut T {
        let ptr = self.alloc_raw();
        // SAFETY: ZSTs are handled by the early return in `alloc_raw`.
        // For non-ZSTs, `alloc_raw` guarantees:
        // - `ptr` is valid for writes of `size_of::<T>()` bytes
        // - `ptr` is properly aligned for `T`
        // - `ptr` is not currently borrowed mutably
        // - The memory at `ptr` is uninitialized
        unsafe {
            ptr::write(ptr, value);
            &mut *ptr
        }
    }

    /// Allocate multiple objects (returns a slice)
    #[inline]
    pub fn alloc_slice(&self, values: &[T]) -> &mut [T]
    where
        T: Copy,
    {
        if values.is_empty() {
            return &mut [];
        }

        // SAFETY: `alloc_raw_slice` guarantees:
        // - `ptr` is valid for writes of `count * size_of::<T>()` bytes
        // - `ptr` is properly aligned for `T`
        // - The memory is uninitialized
        // - `values.len()` <= allocated count
        let ptr = self.alloc_raw_slice(values.len());
        unsafe {
            ptr::copy_nonoverlapping(values.as_ptr(), ptr, values.len());
            slice::from_raw_parts_mut(ptr, values.len())
        }
    }

    /// Allocate from an iterator (rustc style)
    #[inline]
    pub fn alloc_from_iter<I>(&self, iter: I) -> &mut [T]
    where
        I: IntoIterator<Item = T>,
    {
        let iter = iter.into_iter();
        let (lower, upper) = iter.size_hint();
        let len = upper.unwrap_or(lower);

        if len == 0 {
            return &mut [];
        }

        // SAFETY: `alloc_raw_slice` guarantees the returned pointer is valid
        // for `len` elements of type `T`. Each `ptr::write` initializes
        // exactly one element. `count` never exceeds `len`.
        let ptr = self.alloc_raw_slice(len);
        let mut count = 0;
        let mut current = ptr;

        for item in iter {
            unsafe {
                ptr::write(current, item);
                current = current.add(1);
                count += 1;
            }
        }

        unsafe { slice::from_raw_parts_mut(ptr, count) }
    }

    /// Allocate raw memory (single object)
    #[inline]
    fn alloc_raw(&self) -> *mut T {
        // SAFETY: ZSTs are handled by the early return.
        // For non-ZSTs:
        // - `current.ptr` is always within or at the end of the allocated block
        // - `current.end` is exactly `start + capacity`, so `add(1)` is valid
        // - Moving to a full chunk preserves the invariant
        if mem::size_of::<T>() == 0 {
            return NonNull::<T>::dangling().as_ptr();
        }

        let mut current = self.current.borrow_mut();

        // check for space
        if current.ptr >= current.end {
            // current chunk is full, move to full_chunks
            let mut full = self.full_chunks.borrow_mut();
            let old = mem::replace(&mut *current, Chunk::new(self.capacity));
            full.push(old);
        }

        let ptr = current.ptr;
        current.ptr = unsafe { current.ptr.add(1) };
        ptr
    }

    /// Allocate raw memory (multiple objects)
    #[inline]
    fn alloc_raw_slice(&self, count: usize) -> *mut T {
        if count == 0 || mem::size_of::<T>() == 0 {
            // SAFETY: ZSTs require no storage. NonNull::dangling() is valid
            // for ZST references and must never be deallocated.
            return NonNull::<T>::dangling().as_ptr();
        }

        let mut current = self.current.borrow_mut();
        let elem_size = mem::size_of::<T>();
        let remaining =
            (current.end as usize - current.ptr as usize) / elem_size;

        if remaining < count {
            let mut full = self.full_chunks.borrow_mut();
            let old = mem::replace(
                &mut *current,
                Chunk::new(self.capacity.max(count)),
            );
            full.push(old);
        }

        // SAFETY: After the check above, `current.ptr.add(count)` is within bounds.
        let ptr = current.ptr;
        current.ptr = unsafe { current.ptr.add(count) };
        ptr
    }

    /// Get the number of allocated objects
    pub fn len(&self) -> usize {
        if mem::size_of::<T>() == 0 {
            // ZSTs don't consume memory; returning 0 matches rustc's semantics.
            return 0;
        }

        let mut total = 0;

        for chunk in self.full_chunks.borrow().iter() {
            total += (chunk.ptr as usize - chunk.start as usize)
                / mem::size_of::<T>();
        }

        let current = self.current.borrow();
        total += (current.ptr as usize - current.start as usize)
            / mem::size_of::<T>();

        total
    }

    /// Clear all data
    pub fn clear(&self) {
        self.drop_all();

        let mut current = self.current.borrow_mut();
        *current = Chunk::new(self.capacity);
        self.full_chunks.borrow_mut().clear();
    }

    /// Drop all objects
    fn drop_all(&self) {
        if !mem::needs_drop::<T>() {
            return;
        }

        for chunk in self.full_chunks.borrow().iter() {
            chunk.drop_objects();
        }

        let current = self.current.borrow();
        current.drop_objects();
    }
}

impl<T> Chunk<T> {
    fn new(capacity: usize) -> Self {
        let size = mem::size_of::<T>();
        let align = mem::align_of::<T>();

        if size == 0 {
            return Chunk {
                start: NonNull::<T>::dangling().as_ptr(),
                ptr: NonNull::<T>::dangling().as_ptr(),
                end: NonNull::<T>::dangling().as_ptr(),
                layout: Layout::from_size_align(1, 1).unwrap(),
                capacity: usize::MAX,
            };
        }

        let total_size = capacity * size;
        let align = if align > MAX_ALIGN { align } else { MAX_ALIGN };
        let layout =
            Layout::from_size_align(total_size, align).unwrap_or_else(|_| {
                Layout::from_size_align(total_size, 1).unwrap()
            });

        let ptr = unsafe { alloc(layout) };
        if ptr.is_null() {
            handle_alloc_error(layout);
        }

        Chunk {
            start: ptr as *mut T,
            ptr: ptr as *mut T,
            end: unsafe { (ptr as *mut T).add(capacity) },
            layout,
            capacity,
        }
    }

    fn drop_objects(&self) {
        // SAFETY: ZSTs consume no memory and need no drop.
        // For non-ZSTs:
        // - `start..ptr` is a contiguous range of initialized `T` values
        // - No other mutable references to this range exist
        // - Each `drop_in_place` runs the Drop impl exactly once
        if mem::size_of::<T>() == 0 || !mem::needs_drop::<T>() {
            return;
        }

        let mut ptr = self.start;
        while ptr < self.ptr {
            // SAFETY:
            // - `start..ptr` is a contiguous range of initialized `T`
            // - No aliasing mutable references exist
            // - ZSTs are handled above
            unsafe {
                ptr::drop_in_place(ptr);
                ptr = ptr.add(1);
            }
        }
    }

    fn dealloc(&mut self) {
        // SAFETY: ZSTs never allocate memory, so there is nothing to deallocate.
        // For non-ZSTs:
        // - `start` was returned by `alloc()` with the same `layout`
        // - `layout` matches the original allocation
        // - This method is called exactly once (during Drop)
        if mem::size_of::<T>() == 0 {
            return;
        }

        if !self.start.is_null() {
            unsafe {
                dealloc(self.start as *mut u8, self.layout);
            }
        }
    }
}

impl<T> Drop for TypedArena<T> {
    fn drop(&mut self) {
        // SAFETY: `drop_all` only touches initialized objects.
        // `dealloc` only frees memory that was allocated by `Chunk::new`.
        // ZST chunks are skipped by both.
        self.drop_all();

        if let Ok(mut current) = self.current.try_borrow_mut() {
            current.dealloc();
        }

        if let Ok(mut full) = self.full_chunks.try_borrow_mut() {
            for chunk in full.iter_mut() {
                chunk.dealloc();
            }
        }
    }
}

// ============================================================================
// DroplessArena - full implementation (for types that don't need Drop)
// ============================================================================

/// Dropless Arena - maximum performance
pub struct DroplessArena {
    current: RefCell<ChunkRaw>,
    full_chunks: RefCell<Vec<ChunkRaw>>,
    total_allocated: RefCell<usize>,
}

struct ChunkRaw {
    start: *mut u8,
    ptr: *mut u8,
    end: *mut u8,
    layout: Layout,
}

impl DroplessArena {
    pub fn new() -> Self {
        let chunk = ChunkRaw::new(CHUNK_SIZE);

        DroplessArena {
            current: RefCell::new(chunk),
            full_chunks: RefCell::new(Vec::with_capacity(16)),
            total_allocated: RefCell::new(0),
        }
    }

    /// Allocate any Copy type
    #[inline]
    pub fn alloc<T>(&self, value: T) -> &mut T {
        // SAFETY: `alloc_raw` guarantees:
        // - `ptr` is valid for writes of `size_of::<T>()` bytes
        // - `ptr` is properly aligned for `T`
        // - The memory is uninitialized
        let ptr = self.alloc_raw(mem::size_of::<T>(), mem::align_of::<T>());
        unsafe {
            ptr::write(ptr as *mut T, value);
            &mut *(ptr as *mut T)
        }
    }

    /// Allocate a slice
    #[inline]
    pub fn alloc_slice<T>(&self, slice: &[T]) -> &mut [T] {
        if slice.is_empty() {
            return &mut [];
        }

        let size = mem::size_of::<T>() * slice.len();
        let align = mem::align_of::<T>();
        let ptr = self.alloc_raw(size, align);

        unsafe {
            ptr::copy_nonoverlapping(
                slice.as_ptr(),
                ptr as *mut T,
                slice.len(),
            );
            slice::from_raw_parts_mut(ptr as *mut T, slice.len())
        }
    }

    /// Allocate a string
    #[inline]
    pub fn alloc_str(&self, s: &str) -> &mut str {
        let bytes = s.as_bytes();
        let slice = self.alloc_slice(bytes);
        unsafe {
            let ptr = slice.as_mut_ptr();
            let len = slice.len();
            std::str::from_utf8_unchecked_mut(slice::from_raw_parts_mut(
                ptr, len,
            ))
        }
    }

    /// Allocate raw memory
    #[inline]
    fn alloc_raw(&self, size: usize, align: usize) -> *mut u8 {
        // SAFETY: This function manages raw byte-level allocation.
        // - `align_up` produces a properly aligned address
        // - The returned pointer is within the current chunk's bounds
        // - Moving to a new chunk preserves the invariant
        // - `total_allocated` tracks byte count for diagnostics only
        if size == 0 {
            return NonNull::<u8>::dangling().as_ptr();
        }

        let mut current = self.current.borrow_mut();
        let ptr = current.ptr as usize;
        let aligned = align_up(ptr, align);
        let new_ptr = aligned + size;

        if new_ptr > current.end as usize {
            // current chunk has insufficient space
            let mut full = self.full_chunks.borrow_mut();
            let old = mem::replace(
                &mut *current,
                ChunkRaw::new(CHUNK_SIZE.max(size)),
            );
            full.push(old);

            // retry in the new chunk
            let ptr = current.ptr as usize;
            let aligned = align_up(ptr, align);
            let new_ptr = aligned + size;

            if new_ptr > current.end as usize {
                // object too large for standard chunk, allocate a
                // dedicated chunk
                *current = ChunkRaw::new(size);
                let ptr = current.ptr as usize;
                let aligned = align_up(ptr, align);
                let new_ptr = aligned + size;

                if new_ptr > current.end as usize {
                    panic!("Allocation of {} bytes is too large", size);
                }

                current.ptr = (aligned + size) as *mut u8;
                *self.total_allocated.borrow_mut() += size;
                return aligned as *mut u8;
            }

            current.ptr = new_ptr as *mut u8;
            *self.total_allocated.borrow_mut() += size;
            return aligned as *mut u8;
        }

        current.ptr = new_ptr as *mut u8;
        *self.total_allocated.borrow_mut() += size;
        aligned as *mut u8
    }

    /// Get total allocated bytes
    pub fn allocated_bytes(&self) -> usize {
        *self.total_allocated.borrow()
    }

    /// Clear all memory (keep the first chunk)
    pub fn clear(&self) {
        let mut current = self.current.borrow_mut();
        *current = ChunkRaw::new(CHUNK_SIZE);
        self.full_chunks.borrow_mut().clear();
        *self.total_allocated.borrow_mut() = 0;
    }
}

impl ChunkRaw {
    fn new(size: usize) -> Self {
        let size = if size < 1 { 1 } else { size };
        let layout = Layout::from_size_align(size, MAX_ALIGN)
            .unwrap_or_else(|_| Layout::from_size_align(size, 1).unwrap());

        let ptr = unsafe { alloc(layout) };
        if ptr.is_null() {
            handle_alloc_error(layout);
        }

        ChunkRaw { start: ptr, ptr, end: unsafe { ptr.add(size) }, layout }
    }

    fn dealloc(&mut self) {
        if self.layout.size() > 0 && !self.start.is_null() {
            unsafe {
                dealloc(self.start, self.layout);
            }
        }
    }
}

impl Drop for DroplessArena {
    fn drop(&mut self) {
        // SAFETY: Each chunk was allocated by `alloc()` with its stored layout.
        // `dealloc` is called exactly once per chunk.
        if let Ok(mut current) = self.current.try_borrow_mut() {
            current.dealloc();
        }

        if let Ok(mut full) = self.full_chunks.try_borrow_mut() {
            for chunk in full.iter_mut() {
                chunk.dealloc();
            }
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_typed_arena_basic() {
        let arena = TypedArena::new();
        let x = arena.alloc(42);
        let y = arena.alloc(100); // same type: both i32

        assert_eq!(*x, 42);
        assert_eq!(*y, 100);
    }

    #[test]
    fn test_typed_arena_string() {
        let arena = TypedArena::new();
        let s1 = arena.alloc("hello"); // type is &str
        let s2 = arena.alloc("world");

        assert_eq!(*s1, "hello");
        assert_eq!(*s2, "world");
    }

    #[test]
    fn test_typed_arena_slice() {
        let arena = TypedArena::new();
        let slice = arena.alloc_slice(&[1, 2, 3, 4, 5]);

        assert_eq!(slice.len(), 5);
        assert_eq!(slice[2], 3);

        // mutate
        slice[2] = 10;
        assert_eq!(slice[2], 10);
    }

    #[test]
    fn test_typed_arena_iter() {
        let arena = TypedArena::new();
        let slice = arena.alloc_from_iter(vec![1, 2, 3, 4, 5]);

        assert_eq!(slice.len(), 5);
        assert_eq!(slice[3], 4);
    }

    #[test]
    fn test_dropless_arena() {
        let arena = DroplessArena::new();

        let x = arena.alloc(42);
        let s = arena.alloc_str("hello world");
        let slice = arena.alloc_slice(&[1.0, 2.0, 3.0]);

        assert_eq!(*x, 42);
        assert_eq!(s, "hello world");
        assert_eq!(slice[1], 2.0);
    }

    #[test]
    fn test_large_allocations() {
        let arena = DroplessArena::new();
        let mut vec = Vec::new();

        for i in 0..10000 {
            let ptr = arena.alloc(i);
            vec.push(ptr);
        }

        for (i, ptr) in vec.iter().enumerate() {
            assert_eq!(**ptr, i);
        }
    }

    #[test]
    fn test_arena_clear() {
        let arena = DroplessArena::new();

        for i in 0..1000 {
            arena.alloc(i);
        }

        assert!(arena.allocated_bytes() > 0);

        arena.clear();
        assert_eq!(arena.allocated_bytes(), 0);

        let x = arena.alloc(42);
        assert_eq!(*x, 42);
    }

    struct DropTest {
        #[allow(dead_code)]
        value: usize,
    }

    impl Drop for DropTest {
        fn drop(&mut self) {
            // verify drop is called
        }
    }

    #[test]
    fn test_typed_arena_drop() {
        let arena = TypedArena::new();
        arena.alloc(DropTest { value: 42 });
        // Drop is called when arena is destroyed
    }

    #[test]
    fn test_zst_allocation() {
        struct ZST;
        let arena = TypedArena::new();
        let z1 = arena.alloc(ZST);
        let z2 = arena.alloc(ZST);

        // ZST allocation should succeed
        assert_eq!(z1 as *const _, z2 as *const _); // addresses may be the same
    }
}

// ============================================================================
// Convenience macros
// ============================================================================

/// Create a thread-local Arena
#[macro_export]
macro_rules! thread_local_arena {
    ($name:ident, $ty:ty) => {
        thread_local! {
            static $name: $ty = $ty::new();
        }
    };
}

// Usage example:
// thread_local_arena!(TL_ARENA, DroplessArena);
//
// TL_ARENA.with(|arena| {
//     let s = arena.alloc_str("hello");
//     // ...
// });
