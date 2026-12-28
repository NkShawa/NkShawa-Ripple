use std::ffi::c_void;
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
pub(crate) struct Msg {
    hwnd: *mut c_void,
    pub(crate) message: u32,
    w_param: usize,
    pub(crate) l_param: isize,
    time: u32,
    pt: Point,
    private: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(hwnd: *mut c_void, id: i32, fs_modifiers: u32, vk: u32) -> i32;
    pub(crate) fn GetMessageW(lp_msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
}

pub fn listen(tx: std::sync::mpsc::Sender<String>, wake: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        const MOD_ALT: u32 = 0x0001;
        const MOD_CONTROL: u32 = 0x0002;
        const MOD_NOREPEAT: u32 = 0x4000;
        const WM_HOTKEY: u32 = 0x0312;

        let base_mod = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        let rep_mod = MOD_CONTROL | MOD_ALT;

        unsafe {
            let _ = RegisterHotKey(std::ptr::null_mut(), 1, base_mod, 0x20); // Ctrl+Alt+Space -> Play/Pause
            let _ = RegisterHotKey(std::ptr::null_mut(), 2, base_mod, 0x27); // Ctrl+Alt+Right -> Next
            let _ = RegisterHotKey(std::ptr::null_mut(), 3, base_mod, 0x25); // Ctrl+Alt+Left  -> Prev
            let _ = RegisterHotKey(std::ptr::null_mut(), 4, rep_mod, 0x26); // Ctrl+Alt+Up    -> Vol +
            let _ = RegisterHotKey(std::ptr::null_mut(), 5, rep_mod, 0x28); // Ctrl+Alt+Down  -> Vol -
            let _ = RegisterHotKey(std::ptr::null_mut(), 6, base_mod, 0x4C); // Ctrl+Alt+L     -> Desktop Karaoke HUD
            let _ = RegisterHotKey(std::ptr::null_mut(), 7, base_mod, 0x4B); // Ctrl+Alt+K     -> Lock/Unlock HUD Click-Through
            let _ = RegisterHotKey(std::ptr::null_mut(), 8, base_mod, 0x4D); // Ctrl+Alt+M     -> Toggle Mini-Player

            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message != WM_HOTKEY {
                    continue;
                }
                if let Some(op) = [
                    "",
                    "play-pause",
                    "next",
                    "prev",
                    "vol-up",
                    "vol-down",
                    "hud-toggle",
                    "hud-lock",
                    "mini",
                ]
                .get(msg.w_param)
                {
                    if tx.send((*op).to_owned()).is_err() {
                        break;
                    }
                    wake();
                }
            }
        }
    });
}
