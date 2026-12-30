//! How large the Mac really shows a window. Stage Manager puts a window into a strip at the side as a small, tilted
//! picture, and neither "minimised" nor a new size is told to the app then.

use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowBounds, kCGWindowIsOnscreen,
};

/// Its place and size in points, and whether the list calls it "on the screen". Needs no permission.
pub fn shown(window: u32) -> Option<(CGRect, bool)> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, window)?;
    // SAFETY: Apple documents a list of dictionaries, and each has strings as its keys.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let one = list.get(0)?;
    // SAFETY: both names are constants of the system.
    let (bounds, on_screen) = unsafe { (kCGWindowBounds, kCGWindowIsOnscreen) };
    let bounds: CFRetained<CFDictionary> = one.get(bounds)?.downcast().ok()?;
    let mut rect = CGRect::default();
    // SAFETY: `rect` is ours, and lives longer than the call.
    unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut rect) }
        .then(|| (rect, one.get(on_screen).is_some()))
}
