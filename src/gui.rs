// ============================================================================
//  markov_chinese GUI —— 纯 Win32 原生窗口（仅用 std，无任何第三方 crate）
//
//  界面：一个文本框输入/粘贴语料，两个框设置「阶数 N」「句数」，一个按钮生成，
//  下方只读文本框显示生成结果。所有控件用「微软雅黑」中文渲染。
//
//  技术上通过 FFI 直接调用 user32/gdi32/kernel32，无需链接任何外部库。
// ============================================================================

#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use markov_chinese::*;

// ---- Win32 类型别名 ----
type HWND = *mut c_void;
type HMODULE = *mut c_void;
type HINSTANCE = *mut c_void;
type HCURSOR = *mut c_void;
type HICON = *mut c_void;
type HBRUSH = *mut c_void;
type HFONT = *mut c_void;
type WNDPROC = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

// ---- 消息 ----
const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_COMMAND: u32 = 0x0111;
const WM_SETFONT: u32 = 0x0030;
const WM_GETTEXTLENGTH: u32 = 0x000E;

// ---- 控件 ID ----
const IDC_CORPUS: usize = 101;
const IDC_ORDER: usize = 102;
const IDC_COUNT: usize = 103;
const IDC_GEN: usize = 200;
const IDC_RESULT: usize = 201;
const IDC_OPEN: usize = 210;
const BN_CLICKED: u32 = 0;

// ---- 窗口 / 控件样式 ----
const WS_CHILD: u32 = 0x40000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_VSCROLL: u32 = 0x00200000;
const WS_TABSTOP: u32 = 0x00010000;
// 固定大小窗口：标题栏 + 系统菜单 + 最小化，但不可缩放、无最大化
const WS_FIXEDSIZE: u32 = 0x00CA0000; // WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
const WS_EX_CLIENTEDGE: u32 = 0x00000200;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_READONLY: u32 = 0x0800;
const COLOR_WINDOW: isize = 5;
const CW_USEDEFAULT: i32 = i32::MIN; // 0x80000000
const SW_SHOW: i32 = 5;
const GB2312_CHARSET: u32 = 134;

// ---- 子控件句柄（全局）----
static mut g_main: HWND = null_mut();
static mut g_corpus: HWND = null_mut();
static mut g_order: HWND = null_mut();
static mut g_count: HWND = null_mut();
static mut g_result: HWND = null_mut();
static mut g_font: HFONT = null_mut();

// ---- 字符串转换辅助 ----
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---- Win32 FFI ----
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(lpWndClass: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        hWndParent: HWND,
        hMenu: *mut c_void,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: u32, wParam: usize, lParam: isize) -> isize;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
    fn TranslateMessage(lpMsg: *const MSG);
    fn DispatchMessageW(lpMsg: *const MSG) -> isize;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32);
    fn UpdateWindow(hWnd: HWND);
    fn PostQuitMessage(nExitCode: i32);
    fn SetWindowTextW(hWnd: HWND, lpString: *const u16);
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn SendMessageW(hWnd: HWND, Msg: u32, wParam: usize, lParam: isize) -> isize;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: u32,
        bUnderline: u32,
        bStrikeOut: u32,
        iCharSet: u32,
        iOutPrecision: u32,
        iClipPrecision: u32,
        iQuality: u32,
        iPitchAndFamily: u32,
        lpszFace: *const u16,
    ) -> HFONT;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> i32;
}

const MB_OK: u32 = 0x0;

// 打开文件对话框选项
const OFN_FILEMUSTEXIST: u32 = 0x00001000;
const OFN_PATHMUSTEXIST: u32 = 0x00000800;
const OFN_HIDEREADONLY: u32 = 0x00000004;
const OFN_EXPLORER: u32 = 0x00080000;
const OFN_LONGNAMES: u32 = 0x00200000;

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wParam: usize,
    lParam: isize,
    time: u32,
    pt: POINT,
}

#[repr(C)]
struct WNDCLASSW {
    style: u32,
    lpfnWndProc: WNDPROC,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
}

#[repr(C)]
struct OPENFILENAMEW {
    lStructSize: u32,
    hwndOwner: HWND,
    hInstance: HINSTANCE,
    lpstrFilter: *const u16,
    lpstrCustomFilter: *mut u16,
    nMaxCustFilter: u32,
    nFilterIndex: u32,
    lpstrFile: *mut u16,
    nMaxFile: u32,
    lpstrFileTitle: *mut u16,
    nMaxFileTitle: u32,
    lpstrInitialDir: *const u16,
    lpstrTitle: *const u16,
    Flags: u32,
    nFileOffset: u16,
    nFileExtension: u16,
    lpstrDefExt: *const u16,
    lCustData: isize,
    lpfnHook: *mut c_void,
    lpTemplateName: *const u16,
}

// 弹出一个“打开文件”对话框，返回选中的路径（用户取消则返回 None）
unsafe fn pick_file() -> Option<String> {
    let filter = wide("文本文件 (*.txt)\0*.txt\0所有文件 (*.*)\0*.*\0\0");
    let title = wide("选择语料文件");
    let mut file_buf = vec![0u16; 32768];

    // 初始目录：当前目录，方便直接选到项目里的 corpus.txt
    let mut ofn: OPENFILENAMEW = std::mem::zeroed();
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = g_main;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_LONGNAMES | OFN_HIDEREADONLY | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;

    if GetOpenFileNameW(&mut ofn) == 0 {
        return None; // 用户取消
    }

    // 文件名为首个 NUL 之前的内容
    let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    file_buf.truncate(end);
    Some(String::from_utf16_lossy(&file_buf))
}

// 读取所选语料文件并写入“语料”编辑框
unsafe fn open_corpus_file() {
    match pick_file() {
        Some(path) => match std::fs::read_to_string(&path) {
            Ok(text) => {
                let w = wide(&text);
                SetWindowTextW(g_corpus, w.as_ptr());
            }
            Err(e) => {
                let msg = format!("无法读取文件：\n{}", e);
                let w = wide(&msg);
                MessageBoxW(g_main, w.as_ptr(), wide("提示").as_ptr(), MB_OK);
            }
        },
        None => {} // 用户取消，什么都不做
    }
}

// 读取一个编辑框里的文本
unsafe fn get_edit_text(h: HWND) -> String {
    if h.is_null() {
        return String::new();
    }
    let len = SendMessageW(h, WM_GETTEXTLENGTH, 0, 0) as usize;
    let mut buf = vec![0u16; len + 1];
    let copied = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    let copied = if copied < 0 { 0 } else { copied as usize };
    buf.truncate(copied.min(buf.len()));
    String::from_utf16_lossy(&buf)
}

unsafe fn do_generate() {
    let corpus = get_edit_text(g_corpus);
    if corpus.trim().is_empty() {
        let w = wide("还没有语料：请在上方「语料」框输入内容，或用「打开语料文件…」选择一个 txt 文件。");
        SetWindowTextW(g_result, w.as_ptr());
        return;
    }
    let order = get_edit_text(g_order).trim().parse().unwrap_or(2);
    let count = get_edit_text(g_count).trim().parse().unwrap_or(1);
    if order < 1 {
        let w = wide("阶数必须是 ≥ 1 的整数");
        SetWindowTextW(g_result, w.as_ptr());
        return;
    }
    let seed = seed_from_now();
    let dict = Dict::builtin();
    let lines = generate_word(&corpus, order, 120, count, seed, &dict);
    let text = lines.join("\n");
    let w = wide(&text);
    SetWindowTextW(g_result, w.as_ptr());
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        WM_CREATE => {
            let hinst = GetModuleHandleW(null());
            g_main = hwnd;
            let font = CreateFontW(
                -16, 0, 0, 0, 400, 0, 0, 0, GB2312_CHARSET, 0, 0, 0, 0, wide("Microsoft YaHei").as_ptr(),
            );
            g_font = font;

            // 标题标签
            let make_label = |text: &str, x: i32, y: i32, w: i32, h: i32| -> HWND {
                CreateWindowExW(
                    0,
                    wide("STATIC").as_ptr(),
                    wide(text).as_ptr(),
                    WS_CHILD | WS_VISIBLE,
                    x, y, w, h,
                    hwnd,
                    null_mut(),
                    hinst,
                    null_mut(),
                )
            };

            let l1 = make_label("语料：", 10, 15, 60, 22);
            let l2 = make_label("阶数：", 140, 118, 55, 20);
            let l3 = make_label("句数：", 250, 118, 55, 20);
            let l4 = make_label("结果：", 10, 150, 60, 20);
            SendMessageW(l1, WM_SETFONT, g_font as usize, 1);
            SendMessageW(l2, WM_SETFONT, g_font as usize, 1);
            SendMessageW(l3, WM_SETFONT, g_font as usize, 1);
            SendMessageW(l4, WM_SETFONT, g_font as usize, 1);

            // 语料编辑框（多行）
            g_corpus = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                wide("EDIT").as_ptr(),
                wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL,
                10, 12, 480, 95,
                hwnd,
                IDC_CORPUS as *mut c_void,
                hinst,
                null_mut(),
            );
            // 不再预填内置语料：由用户粘贴，或用「打开语料文件…」按钮载入
            SendMessageW(g_corpus, WM_SETFONT, g_font as usize, 1);

            // 打开语料文件按钮
            let open_btn = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("打开语料文件…").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                10, 115, 118, 24,
                hwnd,
                IDC_OPEN as *mut c_void,
                hinst,
                null_mut(),
            );
            SendMessageW(open_btn, WM_SETFONT, g_font as usize, 1);

            // 阶数
            g_order = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                wide("EDIT").as_ptr(),
                wide("2").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                196, 115, 42, 22,
                hwnd,
                IDC_ORDER as *mut c_void,
                hinst,
                null_mut(),
            );
            SendMessageW(g_order, WM_SETFONT, g_font as usize, 1);

            // 句数
            g_count = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                wide("EDIT").as_ptr(),
                wide("3").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                296, 115, 42, 22,
                hwnd,
                IDC_COUNT as *mut c_void,
                hinst,
                null_mut(),
            );
            SendMessageW(g_count, WM_SETFONT, g_font as usize, 1);

            // 生成按钮
            let btn = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("生成").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                348, 115, 56, 24,
                hwnd,
                IDC_GEN as *mut c_void,
                hinst,
                null_mut(),
            );
            SendMessageW(btn, WM_SETFONT, g_font as usize, 1);

            // 结果编辑框（只读多行）
            g_result = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                wide("EDIT").as_ptr(),
                wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                10, 170, 480, 220,
                hwnd,
                IDC_RESULT as *mut c_void,
                hinst,
                null_mut(),
            );
            SendMessageW(g_result, WM_SETFONT, g_font as usize, 1);

            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;
            let code = (wparam >> 16) as u32;
            if code == BN_CLICKED {
                if id == IDC_GEN {
                    do_generate();
                } else if id == IDC_OPEN {
                    open_corpus_file();
                }
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run_gui() {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class_name = wide("MarkovChineseGuiWnd");

        let wc: WNDCLASSW = WNDCLASSW {
            style: 0,
            lpfnWndProc: wndproc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), 32512 as *const u16), // IDC_ARROW
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
        };

        if RegisterClassW(&wc) == 0 {
            let m = wide("窗口类注册失败");
            MessageBoxW(null_mut(), m.as_ptr(), wide("错误").as_ptr(), MB_OK);
            return;
        }

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            wide("马尔科夫链中文生成 (词级)").as_ptr(),
            WS_FIXEDSIZE | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            510,
            440,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );

        if hwnd.is_null() {
            return;
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
