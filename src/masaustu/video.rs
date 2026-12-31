//! Çalan şeyin görüntüsü: çalan parça şeridinde küçük canlı ekran ve ekrana sabitlenen yüzer pencere.
//! Görüntü, çalan programın penceresinin DWM küçük görüntüsüdür (Chromium tarayıcılarda yalnız sayfa, sekme çubuğu dışarıda):
//! pencere küçültülürse ya da başka sekmeye geçilirse görüntü de onu gösterir. Müzik programlarının penceresi gösterilmez.
use super::{gorulur, pencereler as masadakiler};
use crate::{bar::onizleme::{Kucuk, kayit}, cekirdek::*, sistem::{medya::{self, MedyaDurum}, pencereler::{self, PencereBilgi}}};
use std::cell::RefCell;
use windows::{Win32::{Foundation::{HWND, POINT, RECT}, Graphics::{Dwm::*, Gdi::ClientToScreen}, UI::WindowsAndMessaging::{FindWindowExW, GetWindowRect}}, core::w};

/// Yalnız ses çalan programlar.
const MUZIK: [&str; 12] = ["spotify", "zunemusic", "applemusic", "itunes", "aimp", "foobar2000", "musicbee", "winamp", "deezer", "tidal", "amazon music", "youtube music"];
thread_local! { static ACIK: RefCell<Vec<PencereBilgi>> = const { RefCell::new(Vec::new()) }; }

/// Çalan şeyin penceresi: kaynağın (uygulama kimliği ya da exe adı) küçültülmemiş pencerelerinden başlığında parçanın adı geçen, yoksa en son kullanılan.
pub fn pencere(m: &MedyaDurum, l: &[PencereBilgi]) -> Option<PencereBilgi> {
    let k = m.kaynak.to_lowercase();
    if k.is_empty() || MUZIK.iter().any(|a| k.contains(a)) { return None }
    let govde = k.trim_end_matches(".exe");
    let l: Vec<&PencereBilgi> = l.iter().filter(|p| !p.kucuk && (!p.kimlik.is_empty() && p.kimlik.to_lowercase().starts_with(govde) || std::path::Path::new(&p.exe).file_stem().is_some_and(|e| e.to_string_lossy().to_lowercase() == govde))).collect();
    l.iter().find(|p| !m.baslik.is_empty() && p.baslik.contains(&m.baslik)).or(l.first()).map(|p| (*p).clone())
}
pub fn kaynak(m: &MedyaDurum) -> Option<PencereBilgi> { ACIK.with_borrow(|l| pencere(m, l)) }

/// Chromium'da sayfanın pencere içindeki yeri (istemci alanı koordinatı). Pencereye ileti gitmez. Arka planda çağrılır.
fn sayfa_esz(h: isize) -> Option<RECT> {
    unsafe {
        let c = FindWindowExW(Some(HWND(h as _)), None, w!("Chrome_RenderWidgetHostHWND"), None).ok()?;
        let (mut r, mut o) = (RECT::default(), POINT::default());
        GetWindowRect(c, &mut r).ok()?;
        if !ClientToScreen(HWND(h as _), &mut o).as_bool() { return None }
        (r.right > r.left && r.bottom > r.top).then(|| RECT { left: r.left - o.x, top: r.top - o.y, right: r.right - o.x, bottom: r.bottom - o.y })
    }
}

/// Bir pencerenin canlı görüntüsü: kendi penceremize kayıtlı küçük görüntü ve kaynağın gösterilen bölümü.
#[derive(Default)]
pub struct Canli { pub h: isize, k: Option<Kucuk>, kirp: Option<RECT>, soruldu: bool }
impl Canli {
    pub fn kur(&mut self, h: isize) { if self.h != h { *self = Canli { h, ..Default::default() } } }
    /// Görüntüyü kaldırır; kayıt silinir.
    pub fn birak(&mut self) { self.k = None }
    /// Kaynak pencere boyut değiştirmiş olabilir: sayfanın yeri yeniden sorulur.
    pub fn tazele(&mut self) { self.soruldu = false }
    /// `yer`e oranını koruyarak sığdırır; dönen: görüntünün yeri. Görüntü yoksa (kaynak yok, kayıt olmadı) None.
    pub fn ciz<V: Gorunum>(&mut self, c: &mut Ciz, yer: Kutu, opak: f32, al: fn(&mut V) -> &mut Canli) -> Option<Kutu> {
        let h = self.h;
        if h == 0 { return None }
        if !std::mem::replace(&mut self.soruldu, true) && !sinamada() { let posta = c.p.posta::<V>(); is(move || { let r = sayfa_esz(h); posta.gonder(move |v, _| { let k = al(v); if k.h == h { k.kirp = r } }) }) }
        let k = self.k.get_or_insert_with(|| kayit(c.p, h));
        if k.no == 0 { return None }
        let (w, b) = match self.kirp { Some(r) => (r.right - r.left, r.bottom - r.top), None => { let s = unsafe { DwmQueryThumbnailSourceSize(k.no) }.unwrap_or_default(); (s.cx, s.cy) } };
        if w <= 0 || b <= 0 { return None }
        let q = (yer.w / w as f32).min(yer.h / b as f32);
        let g = c.px_kutu(yer.ortala(w as f32 * q, b as f32 * q));
        let px = |v: f32| (v * c.olcek).round() as i32;
        let mut o = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY, rcDestination: RECT { left: px(g.x), top: px(g.y), right: px(g.sag_x()), bottom: px(g.alt_y()) }, opacity: (opak.clamp(0.0, 1.0) * 255.0) as u8, fVisible: (opak > 0.01).into(), fSourceClientAreaOnly: self.kirp.is_some().into(), ..Default::default() };
        if let Some(r) = self.kirp { o.dwFlags |= DWM_TNP_RECTSOURCE; o.rcSource = r }
        unsafe { let _ = DwmUpdateThumbnailProperties(k.no, &o); }
        Some(g)
    }
}
/// Görüntü gelene kadar (ve sınamada) yerini tutan kutu.
pub fn yer_tutucu(c: &Ciz, k: Kutu, yazi: &str, opak: f32) {
    c.dolgu(k, 8.0, Renk::SIYAH.alfa(0.42 * opak));
    let mut i = k.ortala(k.w - 24.0, 58.0);
    c.simge(i.ust(30.0).ortala(26.0, 26.0), simge::FILM, t().soluk.alfa(opak)); i.ust(6.0);
    c.yazi(i, yazi, yz(12.0).orta().renk(t().soluk.alfa(opak)));
}

// ---------- ekrana sabitlenen video
const BASLIK: f32 = 34.0;
const PAY: f32 = 6.0;
const EN: f32 = 480.0;
#[derive(Default)]
pub struct Sabit { canli: Canli, p: Option<PencereBilgi>, m: Option<MedyaDurum>, /** farenin ve pencerenin sürükleme başındaki yeri */ tut: Option<((i32, i32), (i32, i32))>, /** görüntünün oranı (en / boy) */ oran: f32 }
impl Sabit { fn al(&mut self) -> &mut Canli { &mut self.canli } }

/// Bu pencere ekrana sabitlenmiş mi (şerit aynı görüntüyü ikinci kez göstermesin).
pub fn sabit_mi(h: isize) -> bool { masadakiler().is_some_and(|p| p.video.ile::<Sabit, _>(|v, _| v.canli.h == h) == Some(true)) }
fn serit_tazele() { if let Some(p) = masadakiler() { let once = p.parca.ile::<super::parca::Parca, _>(|v, _| { let o = v.video(); v.pencereler_degisti(); o != v.video() }); if once == Some(true) { super::parca::denetle() } p.parca.yenile() } }
/// Videoyu ekrana sabitler: çalışma alanının sağ alt köşesinde açılır, sonra taşınır.
pub fn sabitle(k: PencereBilgi, m: MedyaDurum) {
    let Some(p) = masadakiler() else { return };
    p.video.ile::<Sabit, _>(|v, _| { v.canli.kur(k.h); (v.p, v.m, v.oran) = (Some(k), Some(m), 16.0 / 9.0) });
    let (o, a) = (p.video.olcek(), pencere::ekran(HWND::default()).1);
    let (w, h) = ((EN * o) as i32, ((BASLIK + PAY + (EN - 2.0 * PAY) * 9.0 / 16.0) * o) as i32);
    let b = (24.0 * o) as i32;
    p.video.yerlestir(a.2 - w - b, a.3 - h - b, w, h);
    if !p.video.gorunur() { p.video.belir(0.0, 10.0, 180) }
    p.video.yenile(); serit_tazele();
}
// tam ekranda gizliyken kaynağı kapanırsa da kayıt bırakılır
pub fn kapat() { if let Some(p) = masadakiler() { p.video.ile::<Sabit, _>(|v, _| { v.canli = Canli::default(); v.p = None }); if p.video.gorunur() { p.video.kaybol(0.0, 10.0, 130) } serit_tazele() } }
/// Çalan parça değişti.
pub fn medya_geldi(m: &Option<MedyaDurum>) { if let Some(p) = masadakiler() { if p.video.gorunur() { p.video.ile::<Sabit, _>(|v, _| v.m = m.clone()); p.video.yenile() } } }
/// Açık pencereler değişti: kaynağı kapanan video kapanır, küçültülen yerini tutar; tam ekranda gizlenir.
pub fn pencereler_geldi(l: &[PencereBilgi]) {
    ACIK.with_borrow_mut(|a| *a = l.to_vec());
    serit_tazele();
    let Some(p) = masadakiler() else { return };
    let Some(h) = p.video.ile::<Sabit, _>(|v, _| v.canli.h).filter(|h| *h != 0) else { return };
    match l.iter().find(|x| x.h == h) {
        None => kapat(),
        Some(x) => { p.video.ile::<Sabit, _>(|v, _| { if x.kucuk { v.canli.birak() } v.canli.tazele(); v.p = Some(x.clone()) }); if gorulur() != p.video.gorunur() { if gorulur() { p.video.goster() } else { p.video.gizle() } } p.video.yenile() }
    }
}
impl Gorunum for Sabit {
    fn ciz(&mut self, c: &mut Ciz) {
        let (tm, k) = (t(), c.alan);
        c.p.govde(&[(k, 12.0)]);
        c.dolgu(k, 12.0, tm.panel);
        let Some(p) = self.p.clone() else { return };
        c.bolge_ayrinti(kimlik("video"), k, Imlec::Tasi, false, "Sabitlenen video", Rol::Bilgi);
        let mut b = kutu(k.x, k.y, k.w, BASLIK).ic2(8.0, 0.0);
        let caliyor = self.m.as_ref().is_some_and(|m| m.caliyor);
        let mut d = b.sag(102.0);
        if c.simge_dugme(d.sol(34.0).ortala(28.0, 28.0), if caliyor { simge::DURAKLAT } else { simge::OYNAT }, if caliyor { "Duraklat" } else { "Oynat" }).tik { medya::komut(0) }
        if c.simge_dugme(d.sol(34.0).ortala(28.0, 28.0), simge::DIS_BAG, "Pencereye git").tik { pencereler::one_getir(p.h, p.pid) }
        if c.simge_dugme(d.ortala(28.0, 28.0), simge::KAPAT, "Sabitlemeyi kaldır").tik { return birazdan(kapat) }
        c.yazi(b.ic2(4.0, 0.0), self.m.as_ref().map_or(&p.baslik, |m| &m.baslik), yz(13.0).kalin(600).renk(tm.yazi));
        let yer = kutu(k.x + PAY, k.y + BASLIK, k.w - 2.0 * PAY, k.h - BASLIK - PAY);
        let g = if p.kucuk { None } else { self.canli.ciz::<Sabit>(c, yer, 1.0, Sabit::al) };
        match g {
            // pencerenin boyu görüntünün oranına uyar (kenarda boş şerit kalmasın)
            Some(g) => { let o = g.w / g.h.max(1.0); if (o - self.oran).abs() > 0.01 { self.oran = o; let (p, (x, y), (w, _), s) = (c.p.clone(), c.p.yer(), c.p.boyut_px(), c.olcek); let h = ((BASLIK + PAY) * s + (w as f32 - 2.0 * PAY * s) / o).round() as i32; birazdan(move || p.yerlestir(x, y, w, h)) } }
            None => yer_tutucu(c, yer, if p.kucuk { "Pencere küçültülmüş" } else { "Canlı görüntü" }, 1.0),
        }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        let ekranda = |x: f32, y: f32| { let (a, b) = p.yer(); (a + (x * p.olcek()).round() as i32, b + (y * p.olcek()).round() as i32) };
        match o {
            Olay::Bas { d: Dugme::Sol, x, y, adet } => {
                if *y < BASLIK && *x > p.boyut().0 - 112.0 { return false } // düğmeler
                if *adet == 2 { if let Some(k) = &self.p { pencereler::one_getir(k.h, k.pid) } } else { self.tut = Some((ekranda(*x, *y), p.yer())) }
                true
            }
            Olay::FareGit { x, y } => { let Some((m, b)) = self.tut else { return false }; let f = ekranda(*x, *y); let (w, h) = p.boyut_px(); p.yerlestir(b.0 + f.0 - m.0, b.1 + f.1 - m.1, w, h); self.tut = Some((m, b)); true }
            Olay::Birak { d: Dugme::Sol, .. } => self.tut.take().is_some(),
            Olay::Birak { d: Dugme::Orta, .. } => { birazdan(kapat); true }
            Olay::Odak(false) => { self.tut = None; false }
            // teker: ortası yerinde kalarak büyür, küçülür
            Olay::Teker { dikey, .. } if *dikey != 0.0 => {
                let (s, (x, y), (w, h), e) = (p.olcek(), p.yer(), p.boyut_px(), pencere::ekran(p.hwnd()).1);
                let yw = (w as f32 * 1.1f32.powf(*dikey)).clamp(260.0 * s, (e.2 - e.0) as f32 * 0.9).round() as i32;
                let yh = ((BASLIK + PAY) * s + (yw as f32 - 2.0 * PAY * s) / self.oran.max(0.2)).round() as i32;
                let p = p.clone();
                birazdan(move || p.yerlestir(x + (w - yw) / 2, y + (h - yh) / 2, yw, yh));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn kaynak_penceresi() {
        let p = |h: isize, exe: &str, kimlik: &str, baslik: &str, kucuk: bool| PencereBilgi { h, exe: exe.into(), kimlik: kimlik.into(), baslik: baslik.into(), kucuk, ..Default::default() };
        let l = [p(1, r"C:\Program Files\Not\notepad.exe", "", "Adsız", false), p(2, r"C:\P\Google\Chrome\Application\chrome.exe", "Chrome", "Haberler - Google Chrome", false), p(3, r"C:\P\chrome.exe", "Chrome.UserData.Profile1", "Kıyıda akşam - YouTube - Google Chrome", false), p(4, r"C:\P\Spotify.exe", "", "Spotify", false), p(5, r"C:\P\vlc.exe", "", "film.mkv - VLC", true), p(6, r"C:\P\firefox.exe", "308046B0AF4A39CB", "Mozilla Firefox", false)];
        let m = |kaynak: &str, baslik: &str| MedyaDurum { kaynak: kaynak.into(), baslik: baslik.into(), ..Default::default() };
        let h = |m: MedyaDurum| pencere(&m, &l).map(|p| p.h);
        assert_eq!(h(m("Chrome", "Kıyıda akşam")), Some(3), "başlığında parça adı geçen pencere");
        assert_eq!(h(m("Chrome", "Başka bir şey")), Some(2), "yoksa en son kullanılan");
        assert_eq!(h(m("chrome.exe", "")), Some(2)); assert_eq!(h(m("308046B0AF4A39CB", "x")), Some(6));
        assert_eq!(h(m("Spotify.exe", "Şarkı")), None, "müzik programı gösterilmez"); assert_eq!(h(m("vlc.exe", "film")), None, "küçültülmüş pencerenin canlı görüntüsü olmaz");
        assert_eq!(h(m("", "x")), None); assert_eq!(h(m("Bilinmeyen", "x")), None);
    }
}
