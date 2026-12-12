#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Exit,
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use std::sync::mpsc;
    use std::thread::{self, JoinHandle};

    use super::TrayAction;

    type Hwnd = *mut c_void;
    type Hinstance = *mut c_void;
    type Hicon = *mut c_void;
    type Hmenu = *mut c_void;
    type Bool = i32;

    const WM_NULL: u32 = 0x0000;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_TRAY: u32 = 0x8001;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_SEPARATOR: u32 = 0x0000_0800;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_NONOTIFY: u32 = 0x0080;
    const TPM_RETURNCMD: u32 = 0x0100;

    const IMAGE_ICON: u32 = 1;
    const LR_DEFAULTSIZE: u32 = 0x0000_0040;
    const IDI_APPLICATION: usize = 32512;
    const GWLP_USERDATA: i32 = -21;

    const ID_SHOW: usize = 1001;
    const ID_EXIT: usize = 1002;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: Point,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hinstance,
        h_icon: Hicon,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        h_wnd: Hwnd,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: Hicon,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_timeout_or_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: [u8; 16],
        h_balloon_icon: Hicon,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, name: *const u16) -> Hwnd;
        fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
        fn RegisterWindowMessageW(lp_string: *const u16) -> u32;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: Hwnd,
            h_menu: Hmenu,
            h_instance: Hinstance,
            lp_param: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(h_wnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn DestroyWindow(h_wnd: Hwnd) -> Bool;
        fn PostQuitMessage(n_exit_code: i32);
        fn GetMessageW(
            lp_msg: *mut Msg,
            h_wnd: Hwnd,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
        ) -> Bool;
        fn TranslateMessage(lp_msg: *const Msg) -> Bool;
        fn DispatchMessageW(lp_msg: *const Msg) -> isize;
        fn PostMessageW(h_wnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> Bool;
        fn SetWindowLongPtrW(h_wnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
        fn GetWindowLongPtrW(h_wnd: Hwnd, n_index: i32) -> isize;
        fn LoadImageW(
            h_inst: Hinstance,
            name: *const u16,
            img_type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> Hicon;
        fn LoadIconW(h_instance: Hinstance, lp_icon_name: *const u16) -> Hicon;
        fn DestroyIcon(h_icon: Hicon) -> Bool;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(
            h_menu: Hmenu,
            u_flags: u32,
            u_id_new_item: usize,
            lp_new_item: *const u16,
        ) -> Bool;
        fn SetMenuDefaultItem(h_menu: Hmenu, u_item: u32, f_by_pos: u32) -> Bool;
        fn TrackPopupMenu(
            h_menu: Hmenu,
            u_flags: u32,
            x: i32,
            y: i32,
            n_reserved: i32,
            h_wnd: Hwnd,
            prc_rect: *const c_void,
        ) -> i32;
        fn DestroyMenu(h_menu: Hmenu) -> Bool;
        fn GetCursorPos(lp_point: *mut Point) -> Bool;
        fn SetForegroundWindow(h_wnd: Hwnd) -> Bool;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> Bool;
    }

    struct TrayState {
        callback: Box<dyn Fn(TrayAction) + Send>,
        icon: Hicon,
        owns_icon: bool,
        taskbar_created: u32,
    }

    pub fn show_existing() -> bool {
        let class = wide("YtReflectTrayWindowClass");
        let name = wide("Youtube Reflect Tray");
        unsafe {
            let hwnd = FindWindowW(class.as_ptr(), name.as_ptr());
            !hwnd.is_null() && PostMessageW(hwnd, WM_TRAY, 0, WM_LBUTTONUP as isize) != 0
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn make_nid(hwnd: Hwnd, icon: Hicon) -> NotifyIconDataW {
        let mut nid: NotifyIconDataW = unsafe { zeroed() };
        nid.cb_size = size_of::<NotifyIconDataW>() as u32;
        nid.h_wnd = hwnd;
        nid.u_id = 1;
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_TRAY;
        nid.h_icon = icon;
        let tip = wide("Youtube Reflect");
        let len = tip.len().min(nid.sz_tip.len());
        nid.sz_tip[..len].copy_from_slice(&tip[..len]);
        nid
    }

    unsafe fn show_context_menu(hwnd: Hwnd, state: &TrayState) {
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return;
        }
        let open_label = wide("Open Youtube Reflect");
        let exit_label = wide("Exit");
        unsafe {
            AppendMenuW(menu, MF_STRING, ID_SHOW, open_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, ID_EXIT, exit_label.as_ptr());
            SetMenuDefaultItem(menu, ID_SHOW as u32, 0);
            let mut pt = Point { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            ) as usize;
            DestroyMenu(menu);
            PostMessageW(hwnd, WM_NULL, 0, 0);
            match cmd {
                ID_SHOW => (state.callback)(TrayAction::Show),
                ID_EXIT => (state.callback)(TrayAction::Exit),
                _ => {}
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: Hwnd,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut TrayState;
        if !ptr.is_null() {
            let state = unsafe { &*ptr };
            if msg == WM_TRAY {
                let event = (l_param as u32) & 0xFFFF;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        (state.callback)(TrayAction::Show);
                        return 0;
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        unsafe { show_context_menu(hwnd, state) };
                        return 0;
                    }
                    _ => {}
                }
            } else if state.taskbar_created != 0 && msg == state.taskbar_created {
                let nid = make_nid(hwnd, state.icon);
                unsafe {
                    Shell_NotifyIconW(NIM_ADD, &nid);
                }
                return 0;
            }
        }
        match msg {
            WM_CLOSE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                if !ptr.is_null() {
                    let state = unsafe { Box::from_raw(ptr) };
                    unsafe {
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                        let nid = make_nid(hwnd, state.icon);
                        Shell_NotifyIconW(NIM_DELETE, &nid);
                        if state.owns_icon && !state.icon.is_null() {
                            DestroyIcon(state.icon);
                        }
                    }
                }
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
        }
    }

    pub struct SystemTray {
        hwnd: usize,
        thread: Option<JoinHandle<()>>,
    }

    impl SystemTray {
        pub fn spawn(callback: impl Fn(TrayAction) + Send + 'static) -> Option<Self> {
            let (tx, rx) = mpsc::channel::<usize>();
            let handle = thread::Builder::new()
                .name(String::from("yt-reflect-tray"))
                .spawn(move || unsafe {
                    let h_instance = GetModuleHandleW(null());
                    let class_name = wide("YtReflectTrayWindowClass");
                    let wc = WndClassW {
                        style: 0,
                        lpfn_wnd_proc: wnd_proc,
                        cb_cls_extra: 0,
                        cb_wnd_extra: 0,
                        h_instance,
                        h_icon: null_mut(),
                        h_cursor: null_mut(),
                        hbr_background: null_mut(),
                        lpsz_menu_name: null(),
                        lpsz_class_name: class_name.as_ptr(),
                    };
                    RegisterClassW(&wc);
                    let window_name = wide("Youtube Reflect Tray");
                    let hwnd = CreateWindowExW(
                        0,
                        class_name.as_ptr(),
                        window_name.as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        null_mut(),
                        null_mut(),
                        h_instance,
                        null_mut(),
                    );
                    if hwnd.is_null() {
                        let _ = tx.send(0);
                        return;
                    }
                    let mut icon = LoadImageW(
                        h_instance,
                        1usize as *const u16,
                        IMAGE_ICON,
                        0,
                        0,
                        LR_DEFAULTSIZE,
                    );
                    let owns_icon = !icon.is_null();
                    if icon.is_null() {
                        icon = LoadIconW(null_mut(), IDI_APPLICATION as *const u16);
                    }
                    let taskbar_msg = wide("TaskbarCreated");
                    let taskbar_created = RegisterWindowMessageW(taskbar_msg.as_ptr());
                    let state = Box::new(TrayState {
                        callback: Box::new(callback),
                        icon,
                        owns_icon,
                        taskbar_created,
                    });
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
                    let nid = make_nid(hwnd, icon);
                    Shell_NotifyIconW(NIM_ADD, &nid);
                    let _ = tx.send(hwnd as usize);
                    let mut msg: Msg = zeroed();
                    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                })
                .ok()?;
            let hwnd = rx.recv().ok()?;
            if hwnd == 0 {
                let _ = handle.join();
                return None;
            }
            Some(Self {
                hwnd,
                thread: Some(handle),
            })
        }
    }

    impl Drop for SystemTray {
        fn drop(&mut self) {
            if self.hwnd != 0 {
                unsafe {
                    PostMessageW(self.hwnd as Hwnd, WM_CLOSE, 0, 0);
                }
                self.hwnd = 0;
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::TrayAction;

    pub fn show_existing() -> bool {
        false
    }

    pub struct SystemTray;

    impl SystemTray {
        pub fn spawn(_callback: impl Fn(TrayAction) + Send + 'static) -> Option<Self> {
            None
        }
    }
}

pub use imp::{SystemTray, show_existing};
