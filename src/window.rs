// Launchpad's window-class strategy, narrowed to one Java descendant of HMCL.
use windows_sys::Win32::{Foundation::{BOOL, HWND, LPARAM}, UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible,
}};

struct Search {
    pid: u32,
    found: bool,
}

fn matches(wanted: u32, owner: u32, class: &str) -> bool {
    wanted == owner && matches!(class, "GLFW30" | "LWJGL")
}

unsafe extern "system" fn inspect(hwnd: HWND, context: LPARAM) -> BOOL {
    // EnumWindows invokes us synchronously while the stack value in has_game is live.
    let search = &mut *(context as *mut Search);
    let mut owner = 0;
    GetWindowThreadProcessId(hwnd, &mut owner);
    if owner == search.pid && IsWindowVisible(hwnd) != 0 {
        let mut buffer = [0u16; 64];
        let len = GetClassNameW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
        if len > 0 && matches(search.pid, owner, &String::from_utf16_lossy(&buffer[..len as usize])) {
            search.found = true;
            return 0;
        }
    }
    1
}

pub fn has_game(pid: u32) -> bool {
    let mut search = Search { pid, found: false };
    unsafe { EnumWindows(Some(inspect), &mut search as *mut Search as LPARAM); }
    search.found
}

#[test]
fn only_the_candidate_jvm_can_supply_the_window() {
    assert!(matches(3, 3, "GLFW30"));
    assert!(matches(3, 3, "LWJGL"));
    assert!(!matches(3, 4, "GLFW30"));
    assert!(!matches(3, 3, "GlassWndClass-GlassWindowClass-2"));
}
