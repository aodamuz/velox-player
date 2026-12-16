use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerAction {
    TogglePlayPause,
    SeekRelative(f64),
    SeekPercent(u8),
    FrameStep(bool),
    AdjustVolume(f64),
    ToggleMute,
    ToggleCompressor,
    ToggleHistory,
    ToggleFullscreen,
    ExitFullscreen,
    AdjustSpeed(f64),
    ResetSpeed,
    NextTrack,
    PrevTrack,
    ToggleLoop,
    ToggleAlwaysOnTop,
    OpenFile,
    Quit,
}

pub fn map_keydown(vk: u16, ctrl: bool, shift: bool, alt: bool) -> Option<PlayerAction> {
    if alt && vk == VK_RETURN.0 {
        return Some(PlayerAction::ToggleFullscreen);
    }

    if ctrl && vk == b'O' as u16 {
        return Some(PlayerAction::OpenFile);
    }

    if ctrl && vk == b'Q' as u16 {
        return Some(PlayerAction::Quit);
    }

    match VIRTUAL_KEY(vk) {
        VK_SPACE => Some(PlayerAction::TogglePlayPause),
        VK_LEFT => {
            let step = if ctrl && shift {
                -60.0
            } else if ctrl {
                -10.0
            } else if shift {
                -30.0
            } else {
                -5.0
            };
            Some(PlayerAction::SeekRelative(step))
        }
        VK_RIGHT => {
            let step = if ctrl && shift {
                60.0
            } else if ctrl {
                10.0
            } else if shift {
                30.0
            } else {
                5.0
            };
            Some(PlayerAction::SeekRelative(step))
        }
        VK_UP => Some(PlayerAction::AdjustVolume(0.05)),
        VK_DOWN => Some(PlayerAction::AdjustVolume(-0.05)),
        VK_ESCAPE => Some(PlayerAction::ExitFullscreen),
        VK_F11 => Some(PlayerAction::ToggleFullscreen),
        VK_NEXT => Some(PlayerAction::NextTrack),   // PageDown
        VK_PRIOR => Some(PlayerAction::PrevTrack),  // PageUp
        VK_BACK => Some(PlayerAction::ResetSpeed),
        VK_OEM_COMMA => Some(PlayerAction::FrameStep(false)),  // ','
        VK_OEM_PERIOD => Some(PlayerAction::FrameStep(true)),  // '.'
        VK_OEM_4 => Some(PlayerAction::AdjustSpeed(-0.25)),    // '['
        VK_OEM_6 => Some(PlayerAction::AdjustSpeed(0.25)),     // ']'
        _ => match vk as u8 as char {
            'K' => Some(PlayerAction::TogglePlayPause),
            'J' => Some(PlayerAction::SeekRelative(-10.0)),
            'L' => Some(PlayerAction::SeekRelative(10.0)),
            'M' => Some(PlayerAction::ToggleMute),
            'C' => Some(PlayerAction::ToggleCompressor),
            'H' => Some(PlayerAction::ToggleHistory),
            'F' => Some(PlayerAction::ToggleFullscreen),
            'N' => Some(PlayerAction::NextTrack),
            'P' => Some(PlayerAction::PrevTrack),
            'R' => Some(PlayerAction::ToggleLoop),
            'T' => Some(PlayerAction::ToggleAlwaysOnTop),
            'O' => Some(PlayerAction::OpenFile),
            'Q' => Some(PlayerAction::Quit),
            '0'..='9' => {
                let pct = (vk as u8 - b'0') * 10;
                Some(PlayerAction::SeekPercent(pct))
            }
            _ => None,
        },
    }
}

pub fn format_duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "00:00".to_string();
    }
    let total = seconds.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}
