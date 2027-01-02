//! Liquid Glass on the graphics card: a Direct3D 11 pixel shader bends the full-resolution
//! picture behind a panel. Without a usable card the same material is computed in `gfx.rs`.
use crate::gfx::{Backdrop, Lens};
use std::cell::RefCell;
use std::sync::mpsc;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// `Lens::at` and `Lens::mix`, line for line.
const GLASS: &str = r#"
cbuffer P : register(b0) {
    float2 c; float2 half_; float rad; float k; float bevel; float depth;
    float2 off; float lens; float rim;
    float4 tint;
    float sat; float frost; float2 at;
    float4 clearMap; float4 blurMap;
    float side; float soft; float minds; float rest;
};
Texture2D clearTex : register(t0);
Texture2D blurTex : register(t1);
Texture2D nearTex : register(t2);
SamplerState smp : register(s0);
float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1); }
float sdf(float2 p) {
    float2 q = abs(p) - half_ + rad;
    return length(max(q, 0)) + min(max(q.x, q.y), 0) - rad;
}
float3 clearAt(float2 s) { return clearTex.SampleLevel(smp, (s - clearMap.xy) * clearMap.zw, 0).rgb; }
float3 blurAt(float2 s) { return blurTex.SampleLevel(smp, (s - blurMap.xy) * blurMap.zw, 0).rgb; }
float3 nearAt(float2 s) { return nearTex.SampleLevel(smp, (s - blurMap.xy) * blurMap.zw, 0).rgb; }
float3 frosted(float3 c, float2 s, float w) {
    float3 n = nearAt(s);
    return w < 0.5 ? lerp(c, n, w * 2) : lerp(n, blurAt(s), saturate(w * 2 - 1));
}
float4 ps(float4 pos : SV_Position) : SV_Target {
    float2 px = pos.xy + at;
    float2 p = px - c;
    float2 s = px + off;
    float ta = tint.a, tk = ta, add = 0, shade = 0;
    float3 col, glow = 1;
    float m = max(bevel, rad);
    bool edge = half_.x - abs(p.x) < m || half_.y - abs(p.y) < m;
    float d = edge ? -sdf(p) : bevel;
    if (d < bevel) {
        float2 e = abs(p) - half_ + soft, a = max(e, 0);
        float2 n = (e.x > 0 || e.y > 0) ? a / max(length(a), 1e-4) : (e.x > e.y ? float2(1, 0) : float2(0, 1));
        n *= float2(p.x < 0 ? -1 : 1, p.y < 0 ? -1 : 1);
        float u = 1 - saturate(d / bevel);
        float q = depth * (side >= 1 ? exp(-max(d, 0) / (4.35 * k)) * (1 - pow(1 - u, 4)) : 1 - sqrt(max(1 - u * u, 0)));
        float2 at2 = s - n * q;
        col = frosted(clearAt(at2), at2, frost);
        float far = q * rest;
        if (far > 0.6) {
            float2 a2 = at2 + n * far, z2 = at2 - n * far;
            col.r = frosted(clearAt(a2), a2, frost).r;
            col.b = frosted(clearAt(z2), z2, frost).b;
        }
        glow = nearAt(s + n * 9 * k);
        glow = 1 + (glow * lerp(1, 1 / max(max(glow.r, max(glow.g, glow.b)), 0.118), side) - 1) * (0.46 + 0.24 * side);
        float lit = abs(n.y);
        lit = lit * lit * (3 - 2 * lit);
        float e2 = max(d, 0) / k, l2 = dot(n, float2(0.77, 0.64));
        float fresh = lit * (0.43 * max(1.08 - e2, 0) + 0.11 * exp(-e2 / 2.3));
        float first = (0.50 + 0.50 * l2 * l2) * (0.20 * saturate(1.6 - e2) + 0.13 * exp(-e2 / 2.6));
        add = rim * lerp(first, fresh, side);
        shade = rim * saturate(1 - max(e2 - 0.35, 0) / 0.3) * 0.10 * (1 - lit) * side;
    } else {
        col = frosted(clearAt(s), s, frost);
    }
    const float3 w = float3(0.299, 0.587, 0.114);
    float l = dot(col, w);
    if (rim > 0 && minds > 0) {
        float clash = dot(tint.rgb, w) > 0.5 ? 1 - l : l;
        tk = min(tk + (1 - tk) * 0.42 * max(clash - 0.45, 0), 1);
    }
    float3 v = l + (col - l) * sat;
    v = lerp(v, tint.rgb, tk) * (1 - shade);
    return float4(saturate(v + glow * add), 1);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Params([f32; 32]);

struct Target {
    tex: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
    read: ID3D11Texture2D,
    w: u32,
    h: u32,
}
struct Gpu {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    buf: ID3D11Buffer,
    smp: Option<ID3D11SamplerState>,
    target: Option<Target>,
    /// Backdrops already on the card, newest last
    pics: Vec<(u64, [ID3D11ShaderResourceView; 3])>,
    calls: u32,
    /// Running mean, milliseconds
    pace: f32,
}
// SAFETY: made on a helper thread, then handed over whole; only one thread ever uses it at a time.
struct Parcel(Option<Box<Gpu>>);
unsafe impl Send for Parcel {}

/// A driver takes a hundred megabytes and more just to be there, so the card is called in when
/// there is real work, such as an animation, and sent home soon after. Until it is ready the
/// processor draws, and nobody can tell: both make the same picture.
enum State {
    Resting,
    Coming(mpsc::Receiver<Parcel>),
    On(Box<Gpu>),
    Off,
}
struct Desk {
    state: State,
    /// Milliseconds the processor spent on glass lately, and since when
    load: f32,
    since: Instant,
}
thread_local! { static GPU: RefCell<Desk> = RefCell::new(Desk { state: State::Resting, load: 0., since: Instant::now() }); }

fn wish() -> &'static str {
    static W: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    W.get_or_init(|| std::env::var("SS_GPU").unwrap_or_default())
}
/// Name of the main graphics card, for About.
pub fn name() -> Option<String> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    static N: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    N.get_or_init(|| unsafe {
        let d = CreateDXGIFactory1::<IDXGIFactory1>().ok()?.EnumAdapters(0).ok()?.GetDesc().ok()?;
        let n = d.Description.iter().position(|c| *c == 0).unwrap_or(d.Description.len());
        Some(String::from_utf16_lossy(&d.Description[..n]).trim().to_string())
    })
    .clone()
}
/// The main card and its own memory in megabytes.
pub fn card() -> Option<(String, u32)> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    unsafe {
        let d = CreateDXGIFactory1::<IDXGIFactory1>().ok()?.EnumAdapters(0).ok()?.GetDesc().ok()?;
        Some((name()?, (d.DedicatedVideoMemory >> 20) as u32))
    }
}
/// The processor drew some glass in `ms`. Enough of that within a moment calls the card.
pub fn took(ms: f32) {
    GPU.with(|g| {
        let mut g = g.borrow_mut();
        if !matches!(g.state, State::Resting) || wish() == "off" {
            return;
        }
        if g.since.elapsed().as_secs_f32() > 1. {
            g.load = 0.;
            g.since = Instant::now()
        }
        g.load += ms;
        if g.load > if wish() == "eager" { 45. } else { 300. } {
            g.load = 0.;
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(Parcel(Gpu::new().ok().map(Box::new)));
            });
            g.state = State::Coming(rx)
        }
    })
}
/// Shades `w` x `h` pixels of a panel starting at canvas pixel (`x`, `y`), or None when the processor should.
pub fn glass(bd: &Backdrop, p: &Lens, x: i32, y: i32, w: u32, h: u32) -> Option<Vec<u32>> {
    // For a slider's thumb the trip to the card costs more than it saves. Judged by the whole
    // panel, so that redrawing a corner of it never switches painters.
    // The processor does whole rows at once now, so only a really large panel is worth the trip.
    // the measured material is the processor's for now
    if p.real.is_some() { return None }
    if p.hw * p.hh * 4. < if wish() == "eager" { 3000. } else { 500_000. } {
        return None;
    }
    GPU.with(|g| {
        let mut g = g.borrow_mut();
        if let State::Coming(rx) = &g.state {
            match rx.try_recv() {
                Ok(Parcel(Some(n))) => g.state = State::On(n),
                Ok(Parcel(None)) | Err(mpsc::TryRecvError::Disconnected) => g.state = State::Off,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let State::On(n) = &mut g.state else { return None };
        let t = Instant::now();
        let r = n.draw(bd, p, x, y, w, h);
        let ms = t.elapsed().as_secs_f32() * 1000.;
        n.calls += 1;
        n.pace += (ms - n.pace) * 0.08;
        if super::trace_on() {
            eprintln!("    glass {w}x{h} {ms:.2} ms")
        }
        // a card this busy, say with a game, would make the shell wait
        let slow = n.calls > 40 && n.pace > 6.;
        let calls = n.calls;
        match r {
            Ok(v) => {
                if slow {
                    g.state = State::Off
                }
                Some(v)
            }
            Err(_) => {
                // the driver restarted: call again another time, unless it never worked
                g.state = if calls > 1 { State::Resting } else { State::Off };
                None
            }
        }
    })
}
/// Sends the card home, and its driver's memory with it.
pub fn rest() {
    GPU.with(|g| {
        let mut g = g.borrow_mut();
        if let State::On(n) = &g.state {
            unsafe {
                n.ctx.ClearState();
                n.ctx.Flush()
            }
        }
        if !matches!(g.state, State::Off) {
            g.state = State::Resting
        }
    })
}
fn compile(entry: PCSTR, kind: PCSTR) -> Result<ID3DBlob> {
    let (mut code, mut log) = (None, None);
    unsafe {
        let r = D3DCompile(GLASS.as_ptr() as *const _, GLASS.len(), None, None, None, entry, kind, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut log));
        if let (Err(_), Some(l)) = (&r, &log) {
            let l: &ID3DBlob = l;
            eprintln!("{}", String::from_utf8_lossy(std::slice::from_raw_parts(l.GetBufferPointer() as *const u8, l.GetBufferSize())));
        }
        r?;
    }
    code.ok_or_else(Error::empty)
}
impl Gpu {
    fn new() -> Result<Gpu> {
        let how = wish();
        if how == "off" {
            return Err(Error::empty());
        }
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            let kind = if how == "warp" { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE };
            D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx) = (dev.ok_or_else(Error::empty)?, ctx.ok_or_else(Error::empty)?);
            let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize());
            let (mut vs, mut ps, mut buf, mut smp) = (None, None, None, None);
            dev.CreateVertexShader(bytes(&compile(s!("vs"), s!("vs_4_0"))?), None, Some(&mut vs))?;
            dev.CreatePixelShader(bytes(&compile(s!("ps"), s!("ps_4_0"))?), None, Some(&mut ps))?;
            let d = D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Params>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&d, None, Some(&mut buf))?;
            let d = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: f32::MAX,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                ..Default::default()
            };
            dev.CreateSamplerState(&d, Some(&mut smp))?;
            Ok(Gpu { smp, dev, ctx, vs: vs.ok_or_else(Error::empty)?, ps: ps.ok_or_else(Error::empty)?, buf: buf.ok_or_else(Error::empty)?, target: None, pics: vec![], calls: 0, pace: 0. })
        }
    }
    fn texture(&self, w: u32, h: u32, f: DXGI_FORMAT, usage: D3D11_USAGE, bind: u32, cpu: u32, data: Option<(*const u8, u32)>) -> Result<ID3D11Texture2D> {
        let d = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: f,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: cpu,
            MiscFlags: 0,
        };
        let init = data.map(|(p, pitch)| D3D11_SUBRESOURCE_DATA { pSysMem: p as *const _, SysMemPitch: pitch, SysMemSlicePitch: 0 });
        let mut t = None;
        unsafe { self.dev.CreateTexture2D(&d, init.as_ref().map(|i| i as *const _), Some(&mut t))? };
        t.ok_or_else(Error::empty)
    }
    fn picture(&mut self, bd: &Backdrop) -> Result<[ID3D11ShaderResourceView; 3]> {
        if let Some(i) = self.pics.iter().position(|p| p.0 == bd.id) {
            let p = self.pics.remove(i);
            self.pics.push(p);
            return Ok(self.pics.last().unwrap().1.clone());
        }
        let (px, _) = bd.full.as_ref().ok_or_else(Error::empty)?;
        let (w, h, px) = (&px.width(), &px.height(), px.data());
        let view = |t: ID3D11Texture2D| -> Result<ID3D11ShaderResourceView> {
            let mut v = None;
            unsafe { self.dev.CreateShaderResourceView(&t, None, Some(&mut v))? };
            v.ok_or_else(Error::empty)
        };
        let shader = D3D11_BIND_SHADER_RESOURCE.0 as u32;
        let a = view(self.texture(*w, *h, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_IMMUTABLE, shader, 0, Some((px.as_ptr(), w * 4)))?)?;
        // sixteen bits a channel, or wide blurs show steps
        let send = |px: &[[f32; 3]]| {
            let soft: Vec<[u16; 4]> = px.iter().map(|c| [(c[0] * 257.) as u16, (c[1] * 257.) as u16, (c[2] * 257.) as u16, 65535]).collect();
            view(self.texture(bd.w as u32, bd.h as u32, DXGI_FORMAT_R16G16B16A16_UNORM, D3D11_USAGE_IMMUTABLE, shader, 0, Some((soft.as_ptr() as *const u8, bd.w as u32 * 8)))?)
        };
        let b = send(&bd.px)?;
        let n = if bd.mid.is_empty() { b.clone() } else { send(&bd.mid)? };
        // the wallpaper and what a panel covers; more would only fill the card's memory
        if self.pics.len() > 2 {
            self.pics.remove(0);
        }
        self.pics.push((bd.id, [a.clone(), b.clone(), n.clone()]));
        Ok([a, b, n])
    }
    fn draw(&mut self, bd: &Backdrop, p: &Lens, x: i32, y: i32, w: u32, h: u32) -> Result<Vec<u32>> {
        let pics = self.picture(bd)?;
        if self.target.as_ref().map_or(true, |t| t.w < w || t.h < h) {
            let (tw, th) = self.target.as_ref().map_or((0, 0), |t| (t.w, t.h));
            let (tw, th) = (tw.max(w.next_multiple_of(256)), th.max(h.next_multiple_of(128)));
            let tex = self.texture(tw, th, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0, None)?;
            let read = self.texture(tw, th, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, None)?;
            let mut view = None;
            unsafe { self.dev.CreateRenderTargetView(&tex, None, Some(&mut view))? };
            self.target = Some(Target { tex, view: view.ok_or_else(Error::empty)?, read, w: tw, h: th });
        }
        let t = self.target.as_ref().unwrap();
        let f = bd.full.as_ref().ok_or_else(Error::empty)?;
        let c = 1. / 255.;
        #[rustfmt::skip]
        let v = Params([
            p.cx, p.cy, p.hw, p.hh,
            p.rad, p.k, p.bevel, p.depth,
            p.off.0, p.off.1, p.lens, p.rim,
            p.tint[0] * c, p.tint[1] * c, p.tint[2] * c, p.tint[3],
            p.sat, p.frost, x as f32, y as f32,
            bd.x, bd.y, 1. / (f.0.width() as f32 * f.1), 1. / (f.0.height() as f32 * f.1),
            bd.x, bd.y, 1. / (bd.w as f32 * bd.ds), 1. / (bd.h as f32 * bd.ds),
            p.side, p.soft, p.minds as u8 as f32, p.fringe,
        ]);
        unsafe {
            let x = &self.ctx;
            x.UpdateSubresource(&self.buf, 0, None, &v as *const _ as *const _, 0, 0);
            x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            x.PSSetSamplers(0, Some(&[self.smp.clone()]));
            x.VSSetShader(&self.vs, None);
            x.PSSetShader(&self.ps, None);
            x.PSSetConstantBuffers(0, Some(&[Some(self.buf.clone())]));
            x.PSSetShaderResources(0, Some(&[Some(pics[0].clone()), Some(pics[1].clone()), Some(pics[2].clone())]));
            x.OMSetRenderTargets(Some(&[Some(t.view.clone())]), None);
            x.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0., TopLeftY: 0., Width: w as f32, Height: h as f32, MinDepth: 0., MaxDepth: 1. }]));
            x.Draw(3, 0);
            let part = D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
            x.CopySubresourceRegion(&t.read, 0, 0, 0, 0, &t.tex, 0, Some(&part));
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            x.Map(&t.read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut out = Vec::with_capacity((w * h) as usize);
            for j in 0..h as usize {
                out.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(j * m.RowPitch as usize) as *const u32, w as usize));
            }
            x.Unmap(&t.read, 0);
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::*;
    /// The card and the processor must agree, or panels would change look between machines.
    #[test]
    fn the_card_draws_the_same_glass() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        SOFT.store(false, std::sync::atomic::Ordering::Relaxed);
        let n = match Gpu::new() {
            Ok(n) => n,
            Err(e) => {
                assert!(std::env::var_os("CI").is_none(), "no Direct3D here: {e}");
                return eprintln!("skipped: no Direct3D here ({e})");
            }
        };
        GPU.with(|g| g.borrow_mut().state = State::On(Box::new(n)));
        let mut src = Canvas::new(1500, 900, 1.);
        src.rr_grad(r(0., 0., 1500., 900.), 0., rgb(0xf08040), rgb(0x2040c0), true);
        src.circle(450., 300., 180., rgb(0x40c080));
        let bd = Backdrop::new(&std::sync::Arc::new(src.px.clone()), 0., 0., 12.);
        let g = Glass { tint: Col::WHITE.a(0.2), lens: 1., rim: 1., sat: 1.3, frost: 0.3, side: 0.5 };
        let run = |bd: &std::sync::Arc<Backdrop>| {
            let mut c = Canvas::new(1300, 700, 1.);
            c.origin(100., 150.);
            c.glass(r(120., 170., 1240., 640.), 60., bd, g);
            c.px
        };
        let gpu = run(&bd);
        GPU.with(|g| assert!(matches!(&g.borrow().state, State::On(n) if n.calls == 1), "the card was not used"));
        eprintln!("drawn by {:?}", name());
        rest();
        let cpu = run(&bd);
        GPU.with(|g| assert!(matches!(&g.borrow().state, State::Resting)));
        // steady work calls the card back
        for _ in 0..200 {
            took(12.);
            glass(&bd, &Lens { cx: 620., cy: 420., hw: 600., hh: 400., rad: 20., k: 1., bevel: 20., depth: 30., off: (0., 0.), tint: [255., 255., 255., 0.2], lens: 1., rim: 1., sat: 1., frost: 0., side: 0., fringe: 0., soft: 0., minds: false, real: None }, 20, 20, 1200, 800);
            if GPU.with(|g| matches!(g.borrow().state, State::On(_))) { break }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        GPU.with(|g| assert!(matches!(&g.borrow().state, State::On(_)), "the card never came"));
        let (mut sum, mut far) = (0u64, 0);
        for (a, b) in gpu.data().iter().zip(cpu.data()) {
            let d = a.abs_diff(*b) as u64;
            sum += d;
            far += (d > 24) as u64;
        }
        let n = gpu.data().len() as f32;
        eprintln!("mean difference {:.3}, far off {:.4}%", sum as f32 / n, far as f32 / n * 100.);
        // the circle's edge is sharper on the card, which works at full resolution
        assert!(sum as f32 / n < 1.0 && far as f32 / n < 0.02);
    }
}
