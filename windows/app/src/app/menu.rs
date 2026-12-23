//! 화면에서 오른쪽 단추를 눌렀을 때의 메뉴. 브라우저의 것(뒤로, 새로 고침, 인쇄 …)을 빼고 글을 다루는 것만 남긴다.
use super::view::read;
use webview2_com::ContextMenuRequestedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{Interface, Result};

const KEEP: [&str; 11] =
    ["undo", "redo", "cut", "copy", "paste", "pasteAndMatchStyle", "selectAll", "copyLinkLocation", "copyImage", "saveImageAs", "openLinkInNewWindow"];

/// SAFETY: main 스레드에서 살아 있는 화면을 준다.
pub unsafe fn trim(web: &ICoreWebView2, token: &mut i64) -> Result<()> {
    let web: ICoreWebView2_11 = web.cast()?;
    web.add_ContextMenuRequested(&ContextMenuRequestedEventHandler::create(Box::new(|_, a| a.map_or(Ok(()), |a| keep_words(&a)))), token)
}

unsafe fn keep_words(a: &ICoreWebView2ContextMenuRequestedEventArgs) -> Result<()> {
    let items = a.MenuItems()?;
    let mut n = 0;
    items.Count(&mut n)?;
    let mut left = 0;
    for i in (0..n).rev() {
        let it = items.GetValueAtIndex(i)?;
        let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND;
        it.Kind(&mut kind)?;
        // 가름줄은 모두 뺀다. 남는 것이 몇 안 된다
        if kind != COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR && KEEP.contains(&read(|p| it.Name(p)).as_str()) {
            left += 1;
        } else {
            items.RemoveValueAtIndex(i)?;
        }
    }
    a.SetHandled(left == 0)
}
