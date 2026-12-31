//! How large a Mac really shows a window.
//!
//! With Stage Manager, a window becomes a small, tilted picture at the side when another app comes to the front. The app is
//! told neither "minimised" nor a new size, but the Mac's own list of windows knows it. Tried on 2026-12-30: 75x109
//! instead of 864x677.

use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowBounds,
};

/// Its width and height in points. This needs no permission, and works on every thread.
#[expect(
    unsafe_code,
    reason = "the list comes from the system, and Rust cannot know what is in it"
)]
pub(crate) fn size_in_list(window: isize) -> Option<(f64, f64)> {
    let window = u32::try_from(window).ok()?;
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, window)?;
    // SAFETY: Apple documents a list of dictionaries, and that their keys are strings.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    // SAFETY: a constant of the system.
    let name = unsafe { kCGWindowBounds };
    let bounds: CFRetained<CFDictionary> = list.get(0)?.get(name)?.downcast().ok()?;
    let mut rect = CGRect::default();
    // SAFETY: `rect` is ours, and lives longer than the call.
    let read = unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut rect) };
    read.then_some((rect.size.width, rect.size.height))
}
