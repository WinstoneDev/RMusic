//! Windows 11 System Media Transport Controls (SMTC) integration.

use crate::provider::PlaybackStatus;
use std::sync::Arc;
use windows::{
    core::HSTRING,
    Foundation::TypedEventHandler,
    Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    },
    Win32::{Foundation::HWND, System::WinRT::ISystemMediaTransportControlsInterop},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaAction {
    Play,
    Pause,
    Next,
    Previous,
}

pub struct WindowsMediaControls {
    smtc: SystemMediaTransportControls,
    token: i64,
}

impl WindowsMediaControls {
    pub fn attach(
        hwnd_raw: isize,
        on_action: Arc<dyn Fn(MediaAction) + Send + Sync + 'static>,
    ) -> Option<Self> {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let interop: ISystemMediaTransportControlsInterop = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >()
        .ok()?;
        // SAFETY: `hwnd` belongs to the live top-level Studio window.
        let smtc: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd) }.ok()?;
        let _ = smtc.SetIsEnabled(true);
        let _ = smtc.SetIsPlayEnabled(true);
        let _ = smtc.SetIsPauseEnabled(true);
        let _ = smtc.SetIsNextEnabled(true);
        let _ = smtc.SetIsPreviousEnabled(true);

        let handler = TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                if let Ok(button) = args.Button() {
                    let action = match button {
                        SystemMediaTransportControlsButton::Play => Some(MediaAction::Play),
                        SystemMediaTransportControlsButton::Pause => Some(MediaAction::Pause),
                        SystemMediaTransportControlsButton::Next => Some(MediaAction::Next),
                        SystemMediaTransportControlsButton::Previous => Some(MediaAction::Previous),
                        _ => None,
                    };
                    if let Some(action) = action {
                        on_action(action);
                    }
                }
            }
            Ok(())
        });

        let token = smtc.ButtonPressed(&handler).ok()?;
        Some(Self { smtc, token })
    }

    pub fn update_metadata(&self, title: &str, artist: &str, album: &str) {
        if let Ok(updater) = self.smtc.DisplayUpdater() {
            let _ = updater.SetType(MediaPlaybackType::Music);
            if let Ok(props) = updater.MusicProperties() {
                let _ = props.SetTitle(&HSTRING::from(title));
                let _ = props.SetArtist(&HSTRING::from(artist));
                let _ = props.SetAlbumTitle(&HSTRING::from(album));
            }
            let _ = updater.Update();
        }
    }

    pub fn update_status(&self, status: PlaybackStatus) {
        let mapped = match status {
            PlaybackStatus::Playing => MediaPlaybackStatus::Playing,
            PlaybackStatus::Paused => MediaPlaybackStatus::Paused,
            PlaybackStatus::Loading => MediaPlaybackStatus::Changing,
            PlaybackStatus::Stopped => MediaPlaybackStatus::Stopped,
        };
        let _ = self.smtc.SetPlaybackStatus(mapped);
    }
}

impl Drop for WindowsMediaControls {
    fn drop(&mut self) {
        let _ = self.smtc.RemoveButtonPressed(self.token);
    }
}
