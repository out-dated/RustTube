use crate::{DevicePixels, Pixels, Result, SharedString, Size, size};
use smallvec::SmallVec;

use image::{Delay, Frame};
use std::{
    alloc::{Layout, alloc, dealloc, handle_alloc_error},
    borrow::Cow,
    fmt,
    hash::Hash,
    ptr::NonNull,
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
};

static NEXT_IMAGE_ID: AtomicUsize = AtomicUsize::new(0);

const VIDEO_ALIGN: usize = 64;

/// A byte buffer whose allocation is aligned to 64 bytes.
///
/// libswscale (through libmpv's software renderer) needs 32-byte aligned
/// pointers and strides for its fast SIMD paths, and falls back to copying the
/// whole frame through a temporary buffer when they aren't. Decoded video
/// frames are written straight into one of these and handed to [`RenderImage`]
/// without another copy.
pub struct AlignedBytes {
    ptr: NonNull<u8>,
    len: usize,
    cap: usize,
}

// SAFETY: like `Vec<u8>`, an `AlignedBytes` exclusively owns its allocation.
unsafe impl Send for AlignedBytes {}
unsafe impl Sync for AlignedBytes {}

impl Default for AlignedBytes {
    fn default() -> Self {
        Self::new()
    }
}

impl AlignedBytes {
    /// Creates an empty buffer without allocating.
    pub fn new() -> Self {
        Self { ptr: NonNull::dangling(), len: 0, cap: 0 }
    }

    /// Creates a buffer with room for `capacity` bytes.
    pub fn with_capacity(capacity: usize) -> Self {
        let mut bytes = Self::new();
        bytes.reserve_exact(capacity);
        bytes
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn as_ptr(&self) -> *const u8 {
        self.ptr.as_ptr()
    }

    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        self.ptr.as_ptr()
    }

    /// The initialized bytes of the buffer.
    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: `len` bytes are initialized (set_len's contract, or zero).
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    /// Mutable access to the initialized bytes of the buffer.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `len` bytes are initialized.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }

    /// Makes room for at least `needed` bytes, keeping the existing contents.
    pub fn reserve_exact(&mut self, needed: usize) {
        if needed <= self.cap {
            return;
        }
        let layout = Layout::from_size_align(needed.max(1), VIDEO_ALIGN).expect("video frame buffer is too large");
        let new_ptr = unsafe { alloc(layout) };
        let Some(new_ptr) = NonNull::new(new_ptr) else {
            handle_alloc_error(layout);
        };
        if self.cap > 0 {
            // SAFETY: `ptr` was allocated with this capacity and alignment.
            unsafe {
                std::ptr::copy_nonoverlapping(self.ptr.as_ptr(), new_ptr.as_ptr(), self.len);
                dealloc(self.ptr.as_ptr(), Layout::from_size_align_unchecked(self.cap.max(1), VIDEO_ALIGN));
            }
        }
        self.ptr = new_ptr;
        self.cap = needed;
    }

    /// Sets the number of initialized bytes.
    ///
    /// # Safety
    ///
    /// `new_len` must not exceed [`capacity`](Self::capacity), and the first
    /// `new_len` bytes must have been initialized.
    pub unsafe fn set_len(&mut self, new_len: usize) {
        debug_assert!(new_len <= self.cap);
        self.len = new_len;
    }
}

impl Drop for AlignedBytes {
    fn drop(&mut self) {
        if self.cap > 0 {
            // SAFETY: `ptr` was allocated with this capacity and alignment.
            unsafe { dealloc(self.ptr.as_ptr(), Layout::from_size_align_unchecked(self.cap.max(1), VIDEO_ALIGN)) }
        }
    }
}

struct VideoFrameData {
    width: u32,
    height: u32,
    bytes: AlignedBytes,
}

/// A source of assets for this app to use.
pub trait AssetSource: 'static + Send + Sync {
    /// Load the given asset from the source path.
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>>;

    /// List the assets at the given path.
    fn list(&self, path: &str) -> Result<Vec<SharedString>>;
}

impl AssetSource for () {
    fn load(&self, _path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(None)
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

/// A unique identifier for the image cache
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ImageId(pub usize);

#[derive(PartialEq, Eq, Hash, Clone)]
#[expect(missing_docs)]
pub struct RenderImageParams {
    pub image_id: ImageId,
    pub frame_index: usize,
}

/// A cached and processed image, in BGRA format
pub struct RenderImage {
    /// The ID associated with this image
    pub id: ImageId,
    /// The scale factor of this image on render.
    pub(crate) scale_factor: f32,
    data: SmallVec<[Frame; 1]>,
    /// A single raw video frame written by the software video renderer.
    video: Option<VideoFrameData>,
}

impl PartialEq for RenderImage {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for RenderImage {}

impl RenderImage {
    /// Create a new image from the given data.
    pub fn new(data: impl Into<SmallVec<[Frame; 1]>>) -> Self {
        Self {
            id: ImageId(NEXT_IMAGE_ID.fetch_add(1, SeqCst)),
            scale_factor: 1.0,
            data: data.into(),
            video: None,
        }
    }

    /// Creates a single-frame BGRA image from an aligned pixel buffer, without
    /// copying it into an `image::Frame`.
    pub fn from_video_frame(width: u32, height: u32, bytes: AlignedBytes) -> Option<Self> {
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        if bytes.len() != expected {
            return None;
        }
        Some(Self {
            id: ImageId(NEXT_IMAGE_ID.fetch_add(1, SeqCst)),
            scale_factor: 1.0,
            data: SmallVec::new(),
            video: Some(VideoFrameData { width, height, bytes }),
        })
    }

    /// Takes the aligned pixel buffer of a video frame back, leaving an empty
    /// placeholder frame behind so the image id keeps its atlas entry count.
    pub fn take_video_bytes(&mut self) -> Option<AlignedBytes> {
        let video = self.video.as_mut()?;
        video.width = 0;
        video.height = 0;
        Some(std::mem::take(&mut video.bytes))
    }

    /// Convert this image into a byte slice.
    pub fn as_bytes(&self, frame_index: usize) -> Option<&[u8]> {
        if let Some(video) = &self.video {
            return (frame_index == 0).then(|| video.bytes.as_slice());
        }
        self.data
            .get(frame_index)
            .map(|frame| frame.buffer().as_raw().as_slice())
    }

    /// Get the size of this image, in pixels.
    pub fn size(&self, frame_index: usize) -> Size<DevicePixels> {
        if let Some(video) = &self.video {
            return if frame_index == 0 {
                size(video.width.into(), video.height.into())
            } else {
                Size::default()
            };
        }
        self.data
            .get(frame_index)
            .map(|frame| {
                let (width, height) = frame.buffer().dimensions();
                size(width.into(), height.into())
            })
            .unwrap_or_default()
    }

    /// Get the size of this image, in pixels for display, adjusted for the scale factor.
    pub(crate) fn render_size(&self, frame_index: usize) -> Size<Pixels> {
        self.size(frame_index)
            .map(|v| (v.0 as f32 / self.scale_factor).into())
    }

    /// Get the delay of this frame from the previous
    pub fn delay(&self, frame_index: usize) -> Delay {
        if self.video.is_some() {
            return Delay::from_numer_denom_ms(100, 1);
        }
        self.data
            .get(frame_index)
            .map(|frame| frame.delay())
            .unwrap_or(Delay::from_numer_denom_ms(100, 1))
    }

    /// Get the number of frames for this image.
    pub fn frame_count(&self) -> usize {
        if self.video.is_some() {
            1
        } else {
            self.data.len()
        }
    }
}

impl fmt::Debug for RenderImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageData")
            .field("id", &self.id)
            .field(
                "size",
                &self
                    .video
                    .as_ref()
                    .map(|v| (v.width, v.height))
                    .or_else(|| self.data.first().map(|f| f.buffer().dimensions())),
            )
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smallvec::SmallVec;

    #[test]
    fn empty_render_image_does_not_panic() {
        let image = RenderImage::new(SmallVec::new());
        assert_eq!(image.frame_count(), 0);
        assert_eq!(image.size(0), Size::default());
        assert_eq!(image.as_bytes(0), None);
        assert_eq!(image.render_size(0), Size::default());
        assert_eq!(image.delay(0), Delay::from_numer_denom_ms(100, 1));
        let _ = format!("{image:?}");
    }
}
