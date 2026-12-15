use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows_core::{HSTRING, factory};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtcAction {
    Play,
    Pause,
    Next,
    Previous,
}

pub struct SmtcController {
    controls: SystemMediaTransportControls,
}

impl SmtcController {
    /// Attaches Windows 11/10 System Media Transport Controls (SMTC) to the given HWND.
    /// Returns `None` gracefully if WinRT SMTC is unavailable (e.g., off-screen headless runs).
    pub fn attach<F>(hwnd_raw: isize, on_action: F) -> Option<Self>
    where
        F: Fn(SmtcAction) + Send + Sync + 'static,
    {
        if hwnd_raw == 0 {
            return None;
        }
        let interop: ISystemMediaTransportControlsInterop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>().ok()?;
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd).ok()? };

        let _ = controls.SetIsEnabled(true);
        let _ = controls.SetIsPlayEnabled(true);
        let _ = controls.SetIsPauseEnabled(true);
        let _ = controls.SetIsNextEnabled(true);
        let _ = controls.SetIsPreviousEnabled(true);
        let _ = controls.SetPlaybackStatus(MediaPlaybackStatus::Paused);

        let handler = TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            if let Some(a) = args.as_ref()
                && let Ok(btn) = a.Button()
            {
                let act = match btn {
                    SystemMediaTransportControlsButton::Play => Some(SmtcAction::Play),
                    SystemMediaTransportControlsButton::Pause => Some(SmtcAction::Pause),
                    SystemMediaTransportControlsButton::Next => Some(SmtcAction::Next),
                    SystemMediaTransportControlsButton::Previous => Some(SmtcAction::Previous),
                    _ => None,
                };
                if let Some(action) = act {
                    on_action(action);
                }
            }
            Ok(())
        });
        let _ = controls.ButtonPressed(&handler);

        Some(Self { controls })
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.controls.SetIsEnabled(enabled);
        if !enabled {
            let _ = self.controls.SetPlaybackStatus(MediaPlaybackStatus::Stopped);
        }
    }

    pub fn update_now_playing(&self, title: &str, author: &str, playing: bool) {
        let status = if playing {
            MediaPlaybackStatus::Playing
        } else {
            MediaPlaybackStatus::Paused
        };
        let _ = self.controls.SetPlaybackStatus(status);

        if let Ok(updater) = self.controls.DisplayUpdater() {
            let _ = updater.SetType(MediaPlaybackType::Music);
            if let Ok(props) = updater.MusicProperties() {
                let clean_title: String = if title.trim().is_empty() {
                    "TikTok".to_string()
                } else {
                    title.trim().chars().take(120).collect()
                };
                let clean_author: String = if author.trim().is_empty() {
                    "TikTok Rust Launcher".to_string()
                } else {
                    author.trim().chars().take(80).collect()
                };
                let _ = props.SetTitle(&HSTRING::from(clean_title));
                let _ = props.SetArtist(&HSTRING::from(clean_author));
            }
            let _ = updater.Update();
        }
    }
}
