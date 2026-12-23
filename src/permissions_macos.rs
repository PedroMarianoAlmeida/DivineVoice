use block2::RcBlock;
use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::CFString;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use tracing::{info, warn};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
}

/// Ask macOS for the permissions the desktop app needs before starting its
/// workers. Each system dialog is shown only while its permission is undecided.
pub fn request() {
    request_accessibility();
    request_microphone();
}

fn request_accessibility() {
    if unsafe { AXIsProcessTrusted() } {
        return;
    }

    let key = CFString::new("AXTrustedCheckOptionPrompt");
    let value = CFBoolean::true_value();
    let options = CFDictionary::from_CFType_pairs(&[(key, value)]);
    if !unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) } {
        warn!("Accessibility permission is needed to paste dictated text");
    }
}

fn request_microphone() {
    let Some(media_type) = (unsafe { AVMediaTypeAudio }) else {
        warn!("macOS did not provide the audio media type for microphone permission");
        return;
    };
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(media_type) };
    if status == AVAuthorizationStatus::Authorized {
        return;
    }
    if status != AVAuthorizationStatus::NotDetermined {
        warn!("Microphone permission is not granted");
        return;
    }

    let completion = RcBlock::new(|granted: Bool| {
        if granted.as_bool() {
            info!("Microphone permission granted");
        } else {
            warn!("Microphone permission was not granted");
        }
    });
    unsafe {
        AVCaptureDevice::requestAccessForMediaType_completionHandler(media_type, &completion);
    }
}
