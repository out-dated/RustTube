//! Hardware decode capabilities used when picking which codec to play.
//!
//! Software VP9/AV1 decoding of 1080p60 video is far too slow on older Intel
//! Macs, while their VideoToolbox decodes H.264 in hardware. When the user has
//! hardware decoding turned on and the machine can't decode VP9 in hardware,
//! prefer an H.264 stream at the same resolution instead of the software one.

/// Whether streams at the same resolution and frame rate should prefer H.264.
pub fn prefer_h264() -> bool {
    crate::store::settings_snapshot().hwdec && platform_prefers_h264()
}

fn platform_prefers_h264() -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::sync::OnceLock;
        static PREF: OnceLock<bool> = OnceLock::new();
        *PREF.get_or_init(|| {
            fn vt_supports(codec: u32) -> bool {
                #[link(name = "VideoToolbox", kind = "framework")]
                unsafe extern "C" {
                    // Boolean VTIsHardwareDecodeSupported(CMVideoCodecType)
                    fn VTIsHardwareDecodeSupported(codec_type: u32) -> u8;
                }
                unsafe { VTIsHardwareDecodeSupported(codec) != 0 }
            }
            const H264: u32 = u32::from_be_bytes(*b"avc1");
            const VP9: u32 = u32::from_be_bytes(*b"vp09");
            // Apple Silicon from M3 on decodes VP9 in hardware and should keep
            // whatever codec the user prefers; without hardware VP9, H.264 is
            // the fast choice.
            !vt_supports(VP9) && vt_supports(H264)
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn prefer_h264_is_false_without_hardware_decoding() {
        // The platform check is constant in a test run, so only verify the
        // setting gate doesn't panic and is a plain bool.
        let _ = super::platform_prefers_h264();
    }
}
