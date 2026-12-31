//! Not paneli: solda notlar, ortada yazı, yanında hatırlatıcısı (hazır zamanlar ya da takvim, saat, tekrar). Kaydet düğmesi yoktur.
use super::{not::{self, Not}, pencereler, veri};
use crate::{cekirdek::*, gok};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const EN: f32 = 880.0;
pub const BOY: f32 = 476.0;
const KOSE: f32 = 24.0;

#[derive(Default)]
pub struct Notlar { sec: u64, /** takvimde açık ay (yıl * 12 + ay); 0: hatırlatıcının ayı */ ay: i64, /** saat kutusundaki yazı ve elle değişip değişmediği */ saat: String, elle: bool, /** seçilen not listede görünür olsun */ goster: bool, son_odak: u64 }

thread_local! { static ACILDI: std::cell::Cell<f64> = const { std::cell::Cell::new(f64::NEG_INFINITY) }; }
fn kutu_id(no: u64) -> u64 { kimlik(("not", no)) }
/// Karttaki satıra tıklandı: açıksa kapat, kapalıysa kartın yanında aç.
pub fn degistir() {
    let Some(p) = pencereler() else { return };
    if p.notlar.gorunur() { if dongu::zaman() - ACILDI.get() > 0.5 { kapat(&p.notlar) } return } // çift tıklama açıp kapatmasın
    goster(not::liste().first().map_or_else(not::ekle, |n| n.no));
}
/// Paneli bu notla açar (açıksa o nota geçer).
pub fn goster(no: u64) {
    let Some(p) = pencereler() else { return };
    ACILDI.set(dongu::zaman());
    p.notlar.ile::<Notlar, _>(|v, _| *v = Notlar { sec: no, goster: true, ..Default::default() });
    yaziya(&p.notlar, no);
    if !p.notlar.gorunur() { super::yanina(&p, &p.notlar, &p.not_golge, EN, BOY) }
}
pub fn kapat(p: &Pencere) {
    if !p.gorunur() { return }
    p.ile::<Notlar, _>(|v, _| v.saat_bitir());
    not::topla(); not::bosalt(); super::notlar_degisti();
    if let Some(x) = pencereler() { x.not_golge.kaybol(6.0, 0.0, 130) }
    p.kaybol(6.0, 0.0, 130)
}
/// Klavye odağını notun yazısına verir; imleç sonda.
fn yaziya(p: &Pencere, no: u64) { let s = not::al(no).map_or(0, |n| n.metin.len()); p.girdi(|g| g.metin_araligi(kutu_id(no), s, s)); p.yenile() }
/// "9", "930", "9:30", "09.30" → dakika.
fn saat_coz(s: &str) -> Option<i64> {
    let s = s.trim();
    let (a, b) = match s.split_once([':', '.', ' ']) { Some(x) => x, None if s.len() > 2 && s.is_ascii() => s.split_at(s.len() - 2), None => (s, "0") };
    let say = |s: &str, en: i64| (s.len() <= 2 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten().filter(|v| *v < en);
    Some(say(a, 24)? * 60 + say(b, 60)?)
}

impl Notlar {
    fn sec(&mut self, no: u64) { self.saat_bitir(); (self.sec, self.ay, self.goster) = (no, 0, true); birazdan(move || if let Some(p) = pencereler() { yaziya(&p.notlar, no) }) }
    /// Saat kutusuna yazılanı uygular: bugün o saat geçtiyse yarındır.
    fn saat_bitir(&mut self) {
        if !std::mem::take(&mut self.elle) { return }
        let (Some(dk), Some(n)) = (saat_coz(&self.saat), not::al(self.sec).filter(|n| n.an > 0)) else { return };
        let (g, u) = (not::yerel(n.an).0, not::simdi());
        let b = not::yerel(u).0;
        self.kur(&n, if not::unixe(g, dk) > u { g } else if not::unixe(b, dk) > u { b } else { b + 1 }, dk);
    }
    fn kur(&mut self, n: &Not, gun: i64, dk: i64) { self.ay = 0; not::kur(n.no, not::unixe(gun, dk), n.tekrar) }

    fn liste(&mut self, c: &mut Ciz, mut a: Kutu, l: &[Not], u: i64) {
        let t = t();
        if not::silinen_var() {
            let mut s = a.alt(36.0); a.alt(8.0);
            if c.dugme(s.sag(84.0), None, "Geri al", false).tik && let Some(no) = not::geri_al() { self.sec(no) }
            c.yazi(s, "Not silindi", yz(13.0).renk(t.soluk));
        }
        let satir = 56.0;
        let (mut sec, kid, odak) = (None, kimlik("notlar"), c.gi.odak());
        // seçilen ve klavyeyle gelinen satır, komşularıyla birlikte görünür
        let bak = if std::mem::take(&mut self.goster) { l.iter().position(|n| n.no == self.sec) } else if odak != self.son_odak { l.iter().position(|n| kimlik(("satir", n.no)) == odak) } else { None };
        self.son_odak = odak;
        if let Some(i) = bak { c.gi.kaydir_getir(kid, ((i as f32 - 1.0) * satir).max(0.0), 3.0 * satir); c.surdur() }
        c.kaydir(kid, a, l.len() as f32 * satir - 4.0, |c, o| for (i, n) in l.iter().enumerate() {
            let k = kutu(a.x, a.y + i as f32 * satir - o, a.w, satir - 4.0);
            if k.alt_y() < a.y || k.y > a.alt_y() { continue }
            let ad = if !n.baslik().is_empty() { n.baslik() } else if n.an > 0 { "Hatırlatıcı" } else { "Yeni not" };
            let alt = if n.vakit() > 0 { not::zaman_yazisi(n.vakit(), u) } else { n.devam() };
            let e = c.bolge_ayrinti(kimlik(("satir", n.no)), k, Imlec::El, true, &if alt.is_empty() { ad.to_string() } else { format!("{ad}. {alt}") }, Rol::Sekme);
            c.isaretli(n.no == self.sec);
            if n.no == self.sec { c.dolgu(k, 12.0, t.secili) } else if e.uzerinde { c.dolgu(k, 12.0, t.uzeri) }
            if e.tik { sec = Some(n.no) }
            let mut m = k.ic2(12.0, 8.0);
            if alt.is_empty() { c.yazi(m, ad, yz(15.0).kalin(500).renk(if n.baslik().is_empty() { t.soluk } else { t.yazi })); }
            else {
                c.yazi(m.ust(20.0), ad, yz(15.0).kalin(500).renk(t.yazi));
                if n.vakit() > 0 { let r = if n.vakit() <= u { t.uyari } else { t.vurgu }; c.simge(m.sol(14.0).ortala(13.0, 13.0), simge::ZIL, r); m.sol(6.0); }
                c.yazi(m, &alt, yz(12.0).renk(t.soluk));
            }
            bilesen::halka(c, &e, 12.0);
        });
        if let Some(no) = sec { self.sec(no) }
    }
    fn yazi(&mut self, c: &mut Ciz, mut a: Kutu, n: &Not, u: i64) {
        let t = t();
        let mut b = a.ust(32.0); a.ust(8.0);
        if c.simge_dugme(b.sag(32.0), simge::COP, "Notu sil").tik {
            self.elle = false;
            let l = not::liste(); let i = l.iter().position(|x| x.no == n.no).unwrap_or(0);
            not::sil(n.no);
            let l = not::liste(); let no = l.get(i.min(l.len().saturating_sub(1))).map_or_else(not::ekle, |x| x.no);
            self.sec(no); c.surdur();
        }
        b.sag(8.0);
        c.dolgu(a, 12.0, t.kart);
        let mut m = n.metin.clone();
        let e = c.metin_alani(kutu_id(n.no), kutu(a.x + 16.0, a.y + 12.0, a.w - 20.0, a.h - 24.0), &mut m, "Aklındakini yaz", yz(15.0).sar(22.0).renk(t.yazi));
        if e.degisti { not::yazildi(n.no, m); c.surdur() }
        if e.dolu { c.yazi(b, "Not doldu, fazlası alınmadı", yz(12.0).renk(t.uyari)); }
        else { c.yazi(b, &if n.yazim > 0 { format!("Son değişiklik: {}", not::zaman_yazisi(n.yazim, u)) } else { "Yazdıkça kaydedilir".into() }, yz(12.0).renk(t.soluk)); }
    }
    fn hatirlatici(&mut self, c: &mut Ciz, mut a: Kutu, n: &Not, u: i64) {
        let t = t();
        let (bugun, simdi) = not::yerel(u);
        let mut b = a.ust(32.0); a.ust(8.0);
        if n.an == 0 {
            c.yazi(b, "Hatırlatıcı", yz(15.0).kalin(600).renk(t.yazi));
            let mut l = vec![("10 dakika sonra", u + 600), ("1 saat sonra", u + 3600)];
            if simdi < 19 * 60 + 30 { l.push(("Bu akşam", not::unixe(bugun, 20 * 60))) }
            l.extend([("Yarın sabah", not::unixe(bugun + 1, 9 * 60)), ("Haftaya bugün", not::unixe(bugun + 7, 9 * 60))]);
            // ayrıntılı seçim, sonraki tam saatten başlar
            let tam = (simdi / 60 + 1) * 60;
            l.push(("Gün ve saat seç", not::unixe(bugun + tam / 1440, tam % 1440)));
            let son = l.len() - 1;
            for (i, (ad, an)) in l.into_iter().enumerate() {
                if i == son { a.ust(4.0); c.ayrac_y(a.x, a.y, a.w, t.cizgi); a.ust(5.0); }
                let k = a.ust(40.0);
                let e = c.bolge_ayrinti(kimlik(("hazir", i)), k, Imlec::El, true, ad, Rol::Dugme);
                let g = c.gec(kimlik(("hazir-g", i)), e.uzerinde); c.dolgu(k, 10.0, t.uzeri.alfa(g));
                let mut s = k.ic2(12.0, 0.0);
                c.simge(s.sol(18.0).ortala(17.0, 17.0), if i == son { simge::TAKVIM } else { simge::ZIL }, t.soluk); s.sol(10.0);
                c.yazi(s, ad, yz(13.0).kalin(500).renk(t.yazi));
                if i != son { let z = if i + 1 < son { gok::saat_yaz(an) } else { format!("{} {}", veri::gun_kisa(not::yerel(an).0), gok::saat_yaz(an)) }; c.yazi(s, &z, yz(13.0).sona().renk(t.soluk)); }
                bilesen::halka(c, &e, 10.0);
                if e.tik { self.ay = 0; not::kur(n.no, an / 60 * 60, 0); c.surdur() }
            }
            return
        }
        // ---------- kurulu: özet, takvim, saat, tekrar
        if c.simge_dugme(b.sag(32.0), simge::ZIL_KAPALI, "Hatırlatıcıyı kaldır").tik { (self.elle, self.ay) = (false, 0); not::kur(n.no, 0, 0); c.surdur(); return }
        c.simge(b.sol(18.0).ortala(17.0, 17.0), simge::ZIL, if n.vakit() <= u { t.uyari } else { t.vurgu }); b.sol(8.0);
        c.yazi(b, &not::zaman_yazisi(n.vakit(), u), yz(15.0).kalin(600).renk(t.yazi));
        let (gun, dk) = not::yerel(n.an);
        let ayi = |g: i64| { let (y, m, _) = veri::gunden(g); y * 12 + m as i64 - 1 };
        let ay = if self.ay > 0 { self.ay } else { ayi(gun) };
        let ilk = |a: i64| veri::gune(a.div_euclid(12), a.rem_euclid(12) + 1, 1);
        let mut s = a.ust(28.0);
        if c.simge_dugme(s.sag(28.0), simge::SAG, "Sonraki ay").tik { self.ay = ay + 1; c.surdur() }
        if c.simge_dugme_ayrinti(kimlik("onceki-ay"), s.sag(28.0), simge::SOL, "Önceki ay", false, ay > ayi(bugun)).tik { self.ay = ay - 1; c.surdur() }
        c.yazi(s, &format!("{} {}", gok::AYLAR[ay.rem_euclid(12) as usize], ay.div_euclid(12)), yz(13.0).kalin(500).renk(t.yazi));
        let (bas, son) = (ilk(ay), ilk(ay + 1));
        let bosluk = (bas + 3).rem_euclid(7); // pazartesiden başlar
        let h = a.ust(20.0);
        for i in 0..7 { c.yazi(h.sutun(i, 7, 0.0), veri::gun_kisa(bas - bosluk + i as i64), yz(11.0).orta().renk(t.soluk)); }
        let ta = a.ust(6.0 * 29.0);
        for g in bas..son {
            let i = (g - bas + bosluk) as usize;
            let k = kutu(ta.x, ta.y + (i / 7) as f32 * 29.0, ta.w, 28.0).sutun(i % 7, 7, 0.0);
            let etkin = g >= bugun;
            let e = c.bolge_ayrinti(kimlik(("gun", g)), k, if etkin { Imlec::El } else { Imlec::Ok }, etkin, &veri::tarih_yazisi(g), Rol::Dugme);
            c.isaretli(g == gun);
            let y = k.ortala(28.0, 28.0);
            if g == gun { c.dolgu(y, 14.0, t.vurgu) } else if etkin && e.uzerinde { c.dolgu(y, 14.0, t.secili) }
            if g == bugun && g != gun { c.cerceve(y.ic(1.0), 13.0, t.vurgu.alfa(0.7), 1.0) }
            c.yazi(k, &veri::ayin_gunu(g).to_string(), yz(13.0).orta().kalin(if g == gun { 600 } else { 400 }).renk(if g == gun { Tema::VURGU_YAZI } else if etkin { t.yazi } else { t.soluk.alfa(0.45) }));
            bilesen::halka(c, &e, 14.0);
            if etkin && e.tik {
                self.saat_bitir(); // kutuya yazılıp bırakılan saat önce uygulanır
                let dk = not::al(n.no).map_or(dk, |n| not::yerel(n.an).1);
                // bugün o saat geçtiyse sonraki çeyrek
                let (g, dk) = if not::unixe(g, dk) > u { (g, dk) } else { let d = (simdi / 15 + 1) * 15; (g + d / 1440, d % 1440) };
                self.kur(n, g, dk); c.surdur()
            }
        }
        a.ust(8.0);
        let mut s = a.ust(36.0); a.ust(8.0);
        c.yazi(s.sol(56.0), "Saat", yz(13.0).renk(t.soluk));
        let mut adim = 0;
        if c.simge_dugme(s.sag(32.0).ortala(32.0, 32.0), simge::EKLE, "15 dakika ileri").tik { adim = 1 }
        s.sag(4.0);
        let sk = s.sag(84.0); s.sag(4.0);
        if c.simge_dugme(s.sag(32.0).ortala(32.0, 32.0), simge::CIKAR, "15 dakika geri").tik { adim = -1 }
        c.dolgu(sk, 8.0, t.kart);
        let id = kimlik("not-saat");
        if !self.elle { self.saat = gok::saat_yaz(n.an) }
        if c.bolge_ayrinti(kimlik("not-saat-kenar"), sk, Imlec::Yazi, false, "", Rol::Bilgi).basti { c.gi.metin_sec(id) } // yazının iki yanı da kutudur
        let w = olc(&self.saat, yz(15.0).kalin(600)).0.max(20.0);
        let renk = if self.elle && saat_coz(&self.saat).is_none() { t.uyari } else { t.yazi };
        let m = c.metin_kutusu(id, sk.ortala((w + 4.0).min(68.0), 32.0), &mut self.saat, "Saat", yz(15.0).kalin(600).renk(renk));
        if m.degisti { self.elle = true }
        if m.odakta { c.cerceve(sk, 8.0, t.vurgu.alfa(0.8), 1.5) } else if self.elle { self.saat_bitir(); c.surdur() }
        if adim != 0 {
            self.saat_bitir();
            let (g, dk) = not::al(n.no).map_or((gun, dk), |n| not::yerel(n.an));
            let y = if adim > 0 { (dk / 15 + 1) * 15 } else { (dk + 14) / 15 * 15 - 15 };
            if (0..1440).contains(&y) && not::unixe(g, y) > u { self.kur(n, g, y) }
            c.surdur()
        }
        let mut tekrar = n.tekrar as usize;
        if c.secim(a.ust(36.0), "Tekrar", &["Bir kez", "Her gün", "Her hafta"], &mut tekrar) { self.saat_bitir(); not::tekrarla(n.no, tekrar as u8); c.surdur() }
    }
}
impl Gorunum for Notlar {
    fn ciz(&mut self, c: &mut Ciz) {
        let (t, u, k) = (t(), not::simdi(), c.alan);
        c.p.govde(&[(k, KOSE - 2.0)]);
        c.dolgu(k, KOSE, t.panel);
        let mut a = k.ic2(24.0, 18.0);
        let mut b = a.ust(36.0); a.ust(12.0);
        if c.dugme(b.sag(112.0), Some(simge::EKLE), "Yeni not", true).tik { let no = not::ekle(); self.sec(no) }
        b.sag(16.0);
        let y20 = yz(20.0).baslik().kalin(500).renk(t.yazi);
        c.yazi(b.sol(olc("Notlar", y20).0), "Notlar", y20); b.sol(16.0);
        if !not::okundu() { c.yazi(b, "Kayıtlı notlar okunuyor…", yz(13.0).renk(t.soluk)); }
        else if let Some(h) = ayar::kayit_hatasi() { c.yazi(b, &h, yz(13.0).renk(t.uyari)); }
        c.ayrac_y(a.x, a.y, a.w, t.cizgi); a.ust(14.0);
        let l = not::liste();
        let Some(n) = l.iter().find(|n| n.no == self.sec).or(l.first()) else { return };
        self.sec = n.no;
        let sol = a.sol((k.w * 0.25).clamp(120.0, 220.0)); a.sol(12.0);
        let sag = a.sag(232.0); a.sag(20.0);
        c.ayrac_d(sag.x - 10.0, sag.y, sag.h, t.cizgi);
        self.liste(c, sol, &l, u);
        // listeden, geri almadan, silmeden sonra karenin kalanı yeni seçileni gösterir
        if let Some(n) = not::al(self.sec) { self.yazi(c, a, &n, u) }
        if let Some(n) = not::al(self.sec) { self.hatirlatici(c, sag, &n, u) }
        c.sonra(((61 - gok::yerel(u).6 as u32) * 1000).max(1000)); // "10 dakika sonra" ve geçmiş saatler dakika başında yenilenir
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            // küçük ekranda panel satırın üstünde açılır: çift tıklamanın ikincisi panelde bir düğmeye denk gelmesin
            Olay::Bas { .. } if dongu::zaman() - ACILDI.get() < 0.5 => true,
            Olay::Etkin(false) => { let p = p.clone(); birazdan(move || kapat(&p)); true }
            Olay::Tus { tus, ctrl, .. } => { match VIRTUAL_KEY(*tus) { VK_ESCAPE => { let p = p.clone(); birazdan(move || kapat(&p)) } VK_N if *ctrl => { let no = not::ekle(); self.sec(no) } VK_RETURN if self.elle => self.saat_bitir(), _ => return false } true }
            _ => false,
        }
    }
}
#[cfg(test)]
#[test] fn saat_yazimi() {
    for (s, d) in [("9", 540), ("21", 1260), ("930", 570), ("2130", 1290), ("9:05", 545), ("09.30", 570), (" 7 15 ", 435), ("00:00", 0), ("23:59", 1439)] { assert_eq!(saat_coz(s), Some(d), "{s}") }
    for s in ["", "24", "9:60", "a", "12:", "12345", "-1", "9:5:5", "１２"] { assert_ne!(saat_coz(s).map(|_| s), Some("24"), "{s}"); if s != "12:" { assert_eq!(saat_coz(s), None, "{s}") } }
}
