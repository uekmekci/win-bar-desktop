//! Çalan şeyin görüntüsü: çalan parça şeridinde küçük canlı ekran ve ekrana sabitlenen yüzer pencere.
//! Görüntü, çalan programın penceresinin DWM küçük görüntüsüdür (Chromium tarayıcılarda yalnız sayfa, sekme çubuğu dışarıda):
//! pencere küçültülürse ya da başka sekmeye geçilirse görüntü de onu gösterir. Müzik programlarının penceresi gösterilmez.
use super::pencereler as masadakiler;
use crate::{bar::onizleme::{Kucuk, kayit}, cekirdek::*, sistem::{medya::MedyaDurum, pencereler::PencereBilgi}};
use std::cell::RefCell;
use windows::{Win32::{Foundation::{HWND, POINT, RECT}, Graphics::{Dwm::*, Gdi::ClientToScreen}, UI::WindowsAndMessaging::*}, core::w};

/// Yalnız ses çalan programlar.
const MUZIK: [&str; 12] = ["spotify", "zunemusic", "applemusic", "itunes", "aimp", "foobar2000", "musicbee", "winamp", "deezer", "tidal", "amazon music", "youtube music"];
thread_local! { static ACIK: RefCell<Vec<PencereBilgi>> = const { RefCell::new(Vec::new()) }; }

/// Çalan şeyin penceresi: kaynağın (uygulama kimliği ya da exe adı) pencerelerinden başlığında parçanın adı geçen, yoksa en son kullanılan. Küçültülmüş de olabilir.
pub fn pencere(m: &MedyaDurum, l: &[PencereBilgi]) -> Option<PencereBilgi> {
    let k = m.kaynak.to_lowercase();
    if k.is_empty() || MUZIK.iter().any(|a| k.contains(a)) { return None }
    let govde = k.trim_end_matches(".exe");
    let l: Vec<&PencereBilgi> = l.iter().filter(|p| !p.kimlik.is_empty() && p.kimlik.to_lowercase().starts_with(govde) || std::path::Path::new(&p.exe).file_stem().is_some_and(|e| e.to_string_lossy().to_lowercase() == govde)).collect();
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
// Arkada kalan ya da küçültülen tarayıcı kare üretmez (ölçüldü: örtülünce ve küçültülünce küçük görüntü donuyor).
// Bu yüzden sabitlenen, oynatıcının kendi penceresidir: küçük ve hep üstte durur, gerçekten oynar. Sabitleme kalkınca eski yerine döner.
thread_local! { /** sabitlenen pencere ve sabitlenmeden önceki yerleşimi */ static YUZEN: RefCell<Option<(isize, WINDOWPLACEMENT)>> = const { RefCell::new(None) }; }
/// Yüzen pencerenin boyu (DIP): tarayıcının çubuklarıyla birlikte 16:9 video sığar.
const YUZEN_BOY: (f32, f32) = (640.0, 480.0);

pub fn sabit_mi(h: isize) -> bool { YUZEN.with_borrow(|y| y.is_some_and(|y| y.0 == h)) }
fn serit_tazele() { if let Some(p) = masadakiler() { p.parca.ile::<super::parca::Parca, _>(|v, _| v.pencereler_degisti()); super::parca::denetle(); p.parca.yenile() } }
/// Oynatıcının penceresini ekrana sabitler: çalışma alanının sağ alt köşesinde, etkinleştirmeden (klavye kullanıcının penceresinde kalır).
/// Pencereye yalnız beklemeyen çağrılar gider.
pub fn sabitle(k: &PencereBilgi) {
    kapat();
    let Some(p) = masadakiler() else { return };
    let mut yer = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if !sinamada() {
        let (o, (e, a), h, konum) = (p.parca.olcek(), pencere::ekran(HWND::default()), HWND(k.h as _), crate::ayarlar::al().konum);
        let px = |v: f32| (v * o) as i32;
        // bar alttaysa ya da sağdaysa onun üstüne binmesin
        let (w, b) = (px(YUZEN_BOY.0).min(a.2 - px(48.0)), px(YUZEN_BOY.1).min(a.3 - px(48.0)));
        let (x, y) = (a.0 + a.2 - w - px(if konum == 3 { 100.0 } else { 24.0 }), a.1 + a.3 - b - px(if konum == 0 { 100.0 } else { 24.0 }));
        unsafe {
            if GetWindowPlacement(h, &mut yer).is_err() { return }
            // yerleşimle: kaplanmışken küçültülen pencere "göster" ile yine kaplanmış açılırdı (denendi). Yer, çalışma alanına göredir.
            let (cx, cy) = (x - (a.0 - e.0), y - (a.1 - e.1));
            let yeni = WINDOWPLACEMENT { showCmd: SW_SHOWNOACTIVATE.0 as u32, flags: WPF_ASYNCWINDOWPLACEMENT, rcNormalPosition: RECT { left: cx, top: cy, right: cx + w, bottom: cy + b }, ..yer };
            let _ = SetWindowPlacement(h, &yeni);
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
    YUZEN.set(Some((k.h, yer)));
    serit_tazele();
}
/// Sabitlemeyi kaldırır: pencere eski yerine döner. Kaplanmış ya da küçültülmüşse görev çubuğuna iner (kaplamak pencereyi öne alırdı).
pub fn kapat() {
    let Some((h, mut yer)) = YUZEN.take() else { return };
    if !sinamada() {
        unsafe {
            let _ = SetWindowPos(HWND(h as _), Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            let kapliydi = yer.showCmd == SW_SHOWMAXIMIZED.0 as u32;
            if kapliydi || yer.showCmd == SW_SHOWMINIMIZED.0 as u32 { yer.showCmd = SW_SHOWMINNOACTIVE.0 as u32; if kapliydi { yer.flags |= WPF_RESTORETOMAXIMIZED } } else { yer.showCmd = SW_SHOWNOACTIVATE.0 as u32 }
            yer.flags |= WPF_ASYNCWINDOWPLACEMENT;
            let _ = SetWindowPlacement(HWND(h as _), &yer);
        }
    }
    serit_tazele();
}
/// Açık pencereler değişti: kapanan pencerenin sabitlemesi düşer.
pub fn pencereler_geldi(l: &[PencereBilgi]) {
    ACIK.with_borrow_mut(|a| *a = l.to_vec());
    if YUZEN.with_borrow(|y| y.is_some_and(|y| !l.iter().any(|x| x.h == y.0))) { YUZEN.set(None) }
    serit_tazele();
}
/// Pencere ekranda görünüyor mu: küçültülmemiş ve üstündeki pencerelerden biri onu bütünüyle örtmüyor. Örtülen tarayıcı kare üretmez.
/// Pencerelere ileti gitmez. `l` en son kullanılandan başlar.
pub fn gorunuyor(p: &PencereBilgi) -> bool {
    if p.kucuk { return false }
    if sinamada() { return true }
    let yer = |h: isize| { let mut r = RECT::default(); unsafe { GetWindowRect(HWND(h as _), &mut r) }.ok().map(|_| r) };
    let Some(r) = yer(p.h) else { return false };
    ACIK.with_borrow(|l| !l.iter().take_while(|x| x.h != p.h).filter(|x| !x.kucuk).filter_map(|x| yer(x.h)).any(|u| u.left <= r.left && u.top <= r.top && u.right >= r.right && u.bottom >= r.bottom))
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn kaynak_penceresi() {
        sinama_baslat();
        let p = |h: isize, exe: &str, kimlik: &str, baslik: &str, kucuk: bool| PencereBilgi { h, exe: exe.into(), kimlik: kimlik.into(), baslik: baslik.into(), kucuk, ..Default::default() };
        let l = [p(1, r"C:\Program Files\Not\notepad.exe", "", "Adsız", false), p(2, r"C:\P\Google\Chrome\Application\chrome.exe", "Chrome", "Haberler - Google Chrome", false), p(3, r"C:\P\chrome.exe", "Chrome.UserData.Profile1", "Kıyıda akşam - YouTube - Google Chrome", false), p(4, r"C:\P\Spotify.exe", "", "Spotify", false), p(5, r"C:\P\vlc.exe", "", "film.mkv - VLC", true), p(6, r"C:\P\firefox.exe", "308046B0AF4A39CB", "Mozilla Firefox", false)];
        let m = |kaynak: &str, baslik: &str| MedyaDurum { kaynak: kaynak.into(), baslik: baslik.into(), ..Default::default() };
        let h = |m: MedyaDurum| pencere(&m, &l).map(|p| p.h);
        assert_eq!(h(m("Chrome", "Kıyıda akşam")), Some(3), "başlığında parça adı geçen pencere");
        assert_eq!(h(m("Chrome", "Başka bir şey")), Some(2), "yoksa en son kullanılan");
        assert_eq!(h(m("chrome.exe", "")), Some(2)); assert_eq!(h(m("308046B0AF4A39CB", "x")), Some(6));
        assert_eq!(h(m("Spotify.exe", "Şarkı")), None, "müzik programı gösterilmez"); assert_eq!(h(m("vlc.exe", "film")), Some(5), "küçültülmüş pencere de sabitlenebilir"); assert!(!gorunuyor(&l[4]) && gorunuyor(&l[1]));
        assert_eq!(h(m("", "x")), None); assert_eq!(h(m("Bilinmeyen", "x")), None);
    }
}
