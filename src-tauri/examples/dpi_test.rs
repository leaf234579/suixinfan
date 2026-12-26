use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN,
};

fn main() {
    unsafe {
        let ok = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        println!(
            "SetProcessDpiAwarenessContext(PMv2) = {:?}",
            ok.map(|()| "OK").unwrap_or("FAILED")
        );
        let cx = GetSystemMetrics(SM_CXSCREEN);
        let cy = GetSystemMetrics(SM_CYSCREEN);
        let vx = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        println!(
            "SM_CXSCREEN={cx} SM_CYSCREEN={cy} SM_CXVIRTUAL={vx} SM_CYVIRTUAL={vy}"
        );
    }
}
