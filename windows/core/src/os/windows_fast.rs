//! 바뀐 자리만 받아 화면을 잡는 길(DXGI Desktop Duplication). 화면이 그대로면 아무 일도 하지 않아 PC 가 쉰다.
//! 돌려 둔 모니터가 있거나, 그림을 내주지 않는 그래픽(원격 데스크톱, 일부 노트북)이면 열리지 않는다.
use super::Gone;
use std::time::Duration;
use windows::core::Interface;
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::*;

/// 바뀐 네모를 이만큼까지만 따로 받는다. 더 많으면 통째로 받는 것이 빠르다
const RECTS: usize = 256;

pub struct Fast(Vec<Monitor>);

struct Monitor {
    /// 모니터들을 이은 그림에서의 자리
    x: usize,
    y: usize,
    context: ID3D11DeviceContext,
    screen: IDXGIOutputDuplication,
    /// 우리가 읽을 수 있는 사본
    copy: ID3D11Texture2D,
    whole: RECT,
    /// 이번에 바뀐 자리
    dirty: Vec<RECT>,
}

impl Fast {
    /// left, top 은 이은 그림의 왼쪽 위. 모니터 count 개를 모두 열 수 없으면 None.
    pub fn open((left, top): (i32, i32), count: usize) -> Option<Fast> {
        let mut out = vec![];
        // SAFETY: 받은 것은 모두 이 스레드에서만 쓰고, 놓을 때 저절로 돌려준다
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            for adapter in (0..).map_while(|n| factory.EnumAdapters1(n).ok()) {
                let screens: Vec<_> =
                    (0..).map_while(|n| adapter.EnumOutputs(n).ok()).filter(|o| o.GetDesc().is_ok_and(|d| d.AttachedToDesktop.as_bool())).collect();
                if screens.is_empty() {
                    continue;
                }
                let (mut device, mut context) = (None, None);
                D3D11CreateDevice(
                    &adapter,
                    D3D_DRIVER_TYPE_UNKNOWN,
                    HMODULE::default(),
                    Default::default(),
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )
                .ok()?;
                let (device, context) = (device?, context?);
                for screen in screens {
                    out.push(Monitor::open(&device, &context, &screen, (left, top))?);
                }
            }
        }
        (out.len() == count).then_some(Fast(out))
    }

    pub fn wait(&mut self, wait: Duration) -> Result<bool, Gone> {
        let mut is_new = false;
        let last = self.0.len().saturating_sub(1);
        for (i, monitor) in self.0.iter_mut().enumerate() {
            // 앞의 모니터들은 들여다보기만 하고, 마지막에서 기다린다
            let wait = if i == last && !is_new { (wait.as_millis() as u32) / (last as u32 + 1) } else { 0 };
            is_new |= monitor.take(wait)?;
        }
        Ok(is_new)
    }

    pub fn show(&self, put: &mut dyn FnMut(usize, usize, &[u32])) {
        self.0.iter().filter(|m| !m.dirty.is_empty()).for_each(|m| m.show(put));
    }
}

impl Monitor {
    unsafe fn open(device: &ID3D11Device, context: &ID3D11DeviceContext, output: &IDXGIOutput, (left, top): (i32, i32)) -> Option<Monitor> {
        // SAFETY: 부른 쪽과 같다. 구조체들은 부르는 동안 살아 있다
        unsafe {
            let at = output.GetDesc().ok()?.DesktopCoordinates;
            let screen = output.cast::<IDXGIOutput1>().ok()?.DuplicateOutput(device).ok()?;
            let about = screen.GetDesc();
            if ![DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED].contains(&about.Rotation) {
                return None;
            }
            let shape = D3D11_TEXTURE2D_DESC {
                Width: about.ModeDesc.Width,
                Height: about.ModeDesc.Height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let mut copy = None;
            device.CreateTexture2D(&shape, None, Some(&mut copy)).ok()?;
            let whole = RECT { left: 0, top: 0, right: shape.Width as i32, bottom: shape.Height as i32 };
            let same = at.right - at.left == whole.right && at.bottom - at.top == whole.bottom;
            let (x, y) = (usize::try_from(at.left - left).ok()?, usize::try_from(at.top - top).ok()?);
            same.then_some(Monitor { x, y, context: context.clone(), screen, copy: copy?, whole, dirty: vec![] })
        }
    }

    fn take(&mut self, wait: u32) -> Result<bool, Gone> {
        self.dirty.clear();
        let (mut about, mut got) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        // SAFETY: 받은 그림은 놓기(ReleaseFrame) 앞에만 쓴다
        unsafe {
            match self.screen.AcquireNextFrame(wait, &mut about, &mut got) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                Err(_) => return Err(Gone),
            }
            // 0 이면 마우스만 움직인 것이다
            if about.LastPresentTime != 0 {
                self.dirty = self.changed(&about);
                if let Some(from) = got.and_then(|g| g.cast::<ID3D11Texture2D>().ok()) {
                    self.fetch(&from);
                }
            }
            self.screen.ReleaseFrame().map_err(|_| Gone)?;
        }
        Ok(!self.dirty.is_empty())
    }

    unsafe fn changed(&self, about: &DXGI_OUTDUPL_FRAME_INFO) -> Vec<RECT> {
        if about.TotalMetadataBufferSize == 0 {
            return vec![self.whole];
        }
        let (mut dirty, mut moved, mut size) = (vec![RECT::default(); RECTS], vec![DXGI_OUTDUPL_MOVE_RECT::default(); RECTS], 0);
        // SAFETY: 마련한 자리의 크기를 바이트로 준다. 모자라면 오류가 와서 통째로 받는다
        unsafe {
            if self.screen.GetFrameMoveRects((RECTS * size_of::<DXGI_OUTDUPL_MOVE_RECT>()) as u32, moved.as_mut_ptr(), &mut size).is_err() {
                return vec![self.whole];
            }
            moved.truncate(size as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>());
            if self.screen.GetFrameDirtyRects((RECTS * size_of::<RECT>()) as u32, dirty.as_mut_ptr(), &mut size).is_err() {
                return vec![self.whole];
            }
            dirty.truncate(size as usize / size_of::<RECT>());
        }
        dirty.extend(moved.iter().map(|m| m.DestinationRect));
        let fit = |r: &RECT| RECT { left: r.left.max(0), top: r.top.max(0), right: r.right.min(self.whole.right), bottom: r.bottom.min(self.whole.bottom) };
        dirty.iter().map(fit).filter(|r| r.left < r.right && r.top < r.bottom).collect()
    }

    unsafe fn fetch(&self, from: &ID3D11Texture2D) {
        for r in &self.dirty {
            let part = D3D11_BOX { left: r.left as u32, top: r.top as u32, front: 0, right: r.right as u32, bottom: r.bottom as u32, back: 1 };
            // SAFETY: 두 그림은 크기와 꼴이 같고, 네모는 그 안으로 맞춰 두었다
            unsafe { self.context.CopySubresourceRegion(&self.copy, 0, part.left, part.top, 0, from, 0, Some(&part)) };
        }
    }

    fn show(&self, put: &mut dyn FnMut(usize, usize, &[u32])) {
        let mut at = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: 열린 동안(Map 과 Unmap 사이)에만, 줄의 폭(RowPitch)을 따라 그림 안쪽만 읽는다. 점은 네 바이트에 맞춰져 있다
        unsafe {
            if self.context.Map(&self.copy, 0, D3D11_MAP_READ, 0, Some(&mut at)).is_err() {
                return;
            }
            for r in &self.dirty {
                for y in r.top..r.bottom {
                    let from = at.pData.cast::<u8>().add(y as usize * at.RowPitch as usize).cast::<u32>().add(r.left as usize);
                    put(self.x + r.left as usize, self.y + y as usize, std::slice::from_raw_parts(from, (r.right - r.left) as usize));
                }
            }
            self.context.Unmap(&self.copy, 0);
        }
    }
}
