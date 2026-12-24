//! The pictures of the window straight from the graphics card, the moment before they are given to Windows. `PrintWindow` can only show
//! what Windows has put on the screen, some time later, and hardly ever while nobody looks at the screen; here the picture is there as
//! soon as it was drawn, whole, at any size of the window.
//!
//! gpui has no word for it (only for its tests), so its call `Present` is led through here: every program that films games does this.
//! It happens only when a film begins, inside of this process, and what is called then does what it did before.
use std::{cell::RefCell, ffi::c_void, sync::OnceLock};
use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect},
    },
    core::{HRESULT, Interface, Result},
};

type Present = unsafe extern "system" fn(*mut c_void, u32, DXGI_PRESENT) -> HRESULT;

/// What stood there before.
static USUAL: OnceLock<Present> = OnceLock::new();

/// A copy of the last picture that the processor can read.
struct Copy {
    context: ID3D11DeviceContext,
    texture: ID3D11Texture2D,
    w: usize,
    h: usize,
}

#[derive(Default)]
struct Tap {
    open: bool,
    last: Option<Copy>,
    /// Pictures that came through.
    count: u64,
}

thread_local! {
    static TAP: RefCell<Tap> = RefCell::default();
}

unsafe extern "system" fn present(chain: *mut c_void, interval: u32, flags: DXGI_PRESENT) -> HRESULT {
    TAP.with_borrow_mut(|tap| {
        if tap.open {
            // SAFETY: gpui calls this with its swap chain, which it holds all the while.
            match unsafe { copy(chain, tap.last.take()) } {
                Ok(copy) => (tap.last, tap.count) = (Some(copy), tap.count + 1),
                Err(error) => println!("record: the picture cannot be copied: {error}"),
            }
        }
    });
    match USUAL.get() {
        // SAFETY: the same call that was meant.
        Some(usual) => unsafe { usual(chain, interval, flags) },
        None => HRESULT(0),
    }
}

/// Copies what was just drawn; `last` lends its texture when the size is still the same.
unsafe fn copy(chain: *mut c_void, last: Option<Copy>) -> Result<Copy> {
    unsafe {
        let chain = IDXGISwapChain::from_raw_borrowed(&chain).ok_or_else(windows::core::Error::empty)?;
        let drawn: ID3D11Texture2D = chain.GetBuffer(0)?;
        let mut about = D3D11_TEXTURE2D_DESC::default();
        drawn.GetDesc(&mut about);
        let (w, h) = (about.Width as usize, about.Height as usize);
        let copy = match last.filter(|last| (last.w, last.h) == (w, h)) {
            Some(last) => last,
            None => {
                let device = drawn.GetDevice()?;
                let readable = D3D11_TEXTURE2D_DESC {
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    MiscFlags: 0,
                    ..about
                };
                let mut texture = None;
                device.CreateTexture2D(&readable, None, Some(&mut texture))?;
                Copy { context: device.GetImmediateContext()?, texture: texture.ok_or_else(windows::core::Error::empty)?, w, h }
            }
        };
        copy.context.CopyResource(&copy.texture, &drawn);
        Ok(copy)
    }
}

/// Leads the call through here. All swap chains of one kind share the table of their calls, so one of our own shows where it stands.
fn install() -> Result<()> {
    if USUAL.get().is_some() {
        return Ok(());
    }
    // SAFETY: a device and a swap chain of the kind that gpui makes, used only to find the table; the one entry that is changed has the
    // type of what is written into it, and its page is writable while that happens.
    unsafe {
        let mut device = None;
        let kind = D3D_DRIVER_TYPE_HARDWARE;
        D3D11CreateDevice(
            None,
            kind,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
        let device: ID3D11Device = device.ok_or_else(windows::core::Error::empty)?;
        let about = DXGI_SWAP_CHAIN_DESC1 {
            Width: 8,
            Height: 8,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 3,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let chain = factory.CreateSwapChainForComposition(&device, &about, None)?;
        let entry = (&raw const Interface::vtable(&chain).base__.Present).cast_mut();
        let mut before = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(entry.cast(), size_of::<Present>(), PAGE_READWRITE, &mut before)?;
        let _ = USUAL.set(entry.read());
        entry.write(present);
        VirtualProtect(entry.cast(), size_of::<Present>(), before, &mut before)
    }
}

/// From now on every picture of the window is kept until the next one; `false` ends it.
pub fn open(on: bool) -> std::result::Result<(), String> {
    if on {
        install().map_err(|error| format!("the pictures of the window cannot be reached: {error}"))?;
    }
    TAP.with_borrow_mut(|tap| *tap = Tap { open: on, ..Default::default() });
    Ok(())
}

/// Pictures that came through since it was opened.
pub fn count() -> u64 {
    TAP.with_borrow(|tap| tap.count)
}

/// Writes the last picture into this buffer, blue first, and says how large it is. Waits until the card has drawn it.
pub fn read(into: &mut Vec<u8>) -> std::result::Result<(usize, usize), String> {
    TAP.with_borrow(|tap| {
        let copy = tap.last.as_ref().ok_or("the window has drawn nothing")?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        into.clear();
        into.reserve(copy.w * copy.h * 4);
        // SAFETY: the texture is one that the processor may read; every row has at least w * 4 bytes until it is given back.
        unsafe {
            copy.context.Map(&copy.texture, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).map_err(|error| error.to_string())?;
            for y in 0..copy.h {
                let row = mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize);
                into.extend_from_slice(std::slice::from_raw_parts(row, copy.w * 4));
            }
            copy.context.Unmap(&copy.texture, 0);
        }
        Ok((copy.w, copy.h))
    })
}
