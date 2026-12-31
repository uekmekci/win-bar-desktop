//! Takvim paneli: solda ay, sağda seçilen gün ve o günün hatırlatıcıları. Karttaki takvim düğmesiyle açılır.
//! Kendi verisi yoktur: günlerdeki noktalar notların hatırlatıcılarıdır, "Not ekle" o güne hatırlatıcılı not açar.
use super::{not::{self, Not}, not_panel, pencereler, veri};
use crate::{cekirdek::*, gok};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const EN: f32 = 664.0;
pub const BOY: f32 = 432.0;
const KOSE: f32 = 24.0;

/// `sec`: seçili gün (0: bugün). `ay`: açık ay (yıl * 12 + ay - 1; 0: seçili günün ayı).
#[derive(Default)]
pub struct Takvim { sec: i64, ay: i64 }

thread_local! { static ACILDI: std::cell::Cell<f64> = const { std::cell::Cell::new(f64::NEG_INFINITY) }; }
pub fn degistir() {
    let Some(p) = pencereler() else { return };
    if p.takvim.gorunur() { if dongu::zaman() - ACILDI.get() > 0.5 { kapat(&p.takvim) } return }
    ACILDI.set(dongu::zaman());
    p.takvim.ile::<Takvim, _>(|v, _| *v = Takvim::default());
    super::yanina(&p, &p.takvim, &p.takvim_golge, EN, BOY);
}
pub fn kapat(p: &Pencere) { if let Some(x) = pencereler() { x.takvim_golge.kaybol(6.0, 0.0, 130) } p.kaybol(6.0, 0.0, 130) }

fn bugun() -> i64 { not::yerel(not::simdi()).0 }
fn ayi(g: i64) -> i64 { let (y, m, _) = veri::gunden(g); y * 12 + m as i64 - 1 }
fn ilk(a: i64) -> i64 { veri::gune(a.div_euclid(12), a.rem_euclid(12) + 1, 1) }
/// Notun hatırlatıcısı o güne düşüyorsa saati (dakika). Tekrarlayan, ilk gününden sonra her gün ya da her hafta düşer.
fn duser(n: &Not, g: i64) -> Option<i64> {
    if n.an <= 0 { return None }
    let (ilk, dk) = not::yerel(n.an);
    (g == ilk || g > ilk && (n.tekrar == 1 || n.tekrar == 2 && (g - ilk) % 7 == 0)).then_some(dk)
}
/// ISO hafta numarası: haftanın perşembesi hangi yıldaysa o yılın haftasıdır.
fn hafta_no(g: i64) -> i64 { let p = g - (g + 3).rem_euclid(7) + 3; (p - veri::gune(veri::gunden(p).0, 1, 1)) / 7 + 1 }
/// Her yıl aynı güne düşen resmî tatiller (ay, gün, ad).
const SABIT: [(u32, u32, &str); 7] = [(1, 1, "Yılbaşı"), (4, 23, "Ulusal Egemenlik ve Çocuk Bayramı"), (5, 1, "Emek ve Dayanışma Günü"), (5, 19, "Atatürk'ü Anma, Gençlik ve Spor Bayramı"), (7, 15, "Demokrasi ve Millî Birlik Günü"), (8, 30, "Zafer Bayramı"), (10, 29, "Cumhuriyet Bayramı")];
/// Dinî bayramların ilk günü: (yıl, Ramazan Bayramı, Kurban Bayramı). Diyanet'in açıkladığı takvimden.
// shortcut: Diyanet 2028 ve sonrasını açıklamadı (kaynaklar bir gün oynuyor), o yıllarda yalnız sabit tatiller görünür; açıklanınca satır eklenir
const DINI: [(i64, (i64, i64), (i64, i64)); 3] = [(2025, (3, 30), (6, 6)), (2026, (3, 20), (5, 27)), (2027, (3, 9), (5, 16))];
/// O günün resmî tatili: (ad, tam gün mü). Arifeler ve 28 Ekim öğleden sonra tatildir.
fn tatil(g: i64) -> Option<(String, bool)> {
    let (y, m, d) = veri::gunden(g);
    let sabit = SABIT.iter().find(|s| (s.0, s.1) == (m, d)).map(|s| (s.2.to_string(), true)).or(((m, d) == (10, 28)).then(|| ("Cumhuriyet Bayramı arifesi (öğleden sonra)".into(), false)));
    let Some((_, r, k)) = DINI.iter().find(|x| x.0 == y) else { return sabit };
    let dini = [("Ramazan Bayramı", veri::gune(y, r.0, r.1), 3), ("Kurban Bayramı", veri::gune(y, k.0, k.1), 4)].into_iter().find_map(|(ad, ilk, n)| match g - ilk { -1 => Some((format!("{ad} arifesi (öğleden sonra)"), false)), f if (0..n).contains(&f) => Some((format!("{ad}, {}. gün", f + 1), true)), _ => None });
    // ikisi aynı güne düşebilir (19 Mayıs 2027)
    match (sabit, dini) { (Some(s), Some(d)) => Some((format!("{} · {}", s.0, d.0), s.1 || d.1)), (s, d) => s.or(d) }
}
fn uzaklik(g: i64, b: i64) -> String { match g - b { 0 => "Bugün".into(), 1 => "Yarın".into(), -1 => "Dün".into(), f if f > 0 => format!("{f} gün sonra"), f => format!("{} gün önce", -f) } }

impl Takvim {
    fn git(&mut self, g: i64) { (self.sec, self.ay) = (g, 0) }
    /// Ayı değiştirir; seçili gün yeni ayda aynı güne (ay kısaysa son güne) taşınır.
    fn ay_git(&mut self, a: i64, sec: i64) { let d = veri::ayin_gunu(sec) as i64; self.git(ilk(a) + d.min(ilk(a + 1) - ilk(a)) - 1) }

    fn ay_ciz(&mut self, c: &mut Ciz, mut a: Kutu, l: &[Not], b: i64, sec: i64, ay: i64) {
        let t = t();
        let mut s = a.ust(36.0); a.ust(14.0);
        if c.simge_dugme(s.sag(32.0).ortala(32.0, 32.0), simge::SAG, "Sonraki ay").tik { self.ay_git(ay + 1, sec); c.surdur() }
        if c.simge_dugme(s.sag(32.0).ortala(32.0, 32.0), simge::SOL, "Önceki ay").tik { self.ay_git(ay - 1, sec); c.surdur() }
        s.sag(6.0);
        if (sec != b || ay != ayi(b)) && c.dugme(s.sag(76.0).ortala(76.0, 32.0), None, "Bugün", false).tik { self.git(b); c.surdur() }
        let y = yz(20.0).baslik().kalin(500).renk(t.yazi);
        let adi = gok::AYLAR[ay.rem_euclid(12) as usize];
        let w = olc(adi, y).0;
        c.yazi(s.sol(w), adi, y); s.sol(8.0);
        c.yazi(s, &ay.div_euclid(12).to_string(), yz(20.0).baslik().kalin(300).renk(t.soluk));
        let (bas, bosluk) = (ilk(ay), (ilk(ay) + 3).rem_euclid(7)); // pazartesiden başlar
        let h = a.ust(22.0);
        for i in 0..7 { c.yazi(h.sutun(i, 7, 0.0), veri::gun_kisa(bas - bosluk + i as i64), yz(11.0).orta().kalin(500).renk(if i >= 5 { t.soluk.alfa(0.6) } else { t.soluk })); }
        a.ust(4.0);
        let sh = (a.h / 6.0).floor();
        // altı hafta: ayın önündeki ve ardındaki günler de soluk görünür, tıklanınca o aya geçilir
        for i in 0..42usize {
            let g = bas - bosluk + i as i64;
            let k = kutu(a.x, a.y + (i / 7) as f32 * sh, a.w, sh).sutun(i % 7, 7, 0.0);
            let (bu_ay, n) = (ayi(g) == ay, l.iter().filter(|n| duser(n, g).is_some()).count());
            let tt = tatil(g);
            let ad = format!("{}{}{}", veri::tarih_yazisi(g), tt.as_ref().map_or(String::new(), |t| format!(", {}", t.0)), match n { 0 => String::new(), n => format!(", {n} hatırlatıcı") });
            let e = c.bolge_ayrinti(kimlik(("tg", g)), k, Imlec::El, false, &ad, Rol::Dugme);
            c.isaretli(g == sec);
            let cap = 36f32.min(k.w - 2.0).min(sh - 2.0); // küçük ekranda panel kısalır
            let d = k.ortala(cap, cap);
            if g == b { c.dolgu(d, 18.0, t.vurgu) } else if g == sec { c.dolgu(d, 18.0, t.secili) } else if e.uzerinde { c.dolgu(d, 18.0, t.uzeri) }
            if g == sec { c.cerceve(d.ic(-3.0), 21.0, t.vurgu.alfa(if g == b { 0.55 } else { 0.9 }), 1.5) }
            // resmî tatil (tam gün) uyarı renginde yazılır
            let renk = if g == b { Tema::VURGU_YAZI } else if tt.as_ref().is_some_and(|t| t.1) { t.uyari.alfa(if bu_ay { 1.0 } else { 0.45 }) } else if !bu_ay { t.soluk.alfa(0.38) } else if i % 7 >= 5 { t.soluk } else { t.yazi };
            c.yazi(kutu(d.x, d.y - if n > 0 { 3.0 } else { 0.0 }, d.w, d.h), &veri::ayin_gunu(g).to_string(), yz(14.0).orta().kalin(if g == b || g == sec { 600 } else { 400 }).renk(renk));
            // en çok üç nokta: o günün hatırlatıcı sayısı
            let nokta = if g == b { Tema::VURGU_YAZI } else { t.vurgu }.alfa(if bu_ay { 1.0 } else { 0.4 });
            for j in 0..n.min(3) { c.daire(crate::cekirdek::n(d.mx() + (j as f32 - (n.min(3) - 1) as f32 / 2.0) * 6.0, d.alt_y() - 8.0), 2.0, nokta) }
            if e.tik { self.git(g); c.surdur() }
        }
    }

    fn gun_ciz(&mut self, c: &mut Ciz, mut a: Kutu, l: &[Not], b: i64, sec: i64) {
        let t = t();
        let mut s = a.ust(56.0); a.ust(10.0);
        let y = yz(46.0).baslik().kalin(300).renk(t.yazi);
        let gun = veri::ayin_gunu(sec).to_string();
        c.yazi(s.sol(olc(&gun, y).0), &gun, y); s.sol(12.0);
        let (yil, m, _) = veri::gunden(sec);
        let tam = veri::tarih_yazisi(sec);
        c.yazi(kutu(s.x, s.y + 8.0, s.w, 20.0), tam.split(',').next().unwrap_or(""), yz(15.0).kalin(600).renk(t.yazi));
        c.yazi(kutu(s.x, s.y + 30.0, s.w, 18.0), &format!("{} {yil} · {}. hafta", gok::AYLAR[m as usize - 1], hafta_no(sec)), yz(12.0).renk(t.soluk));
        let mut r = a.ust(24.0); a.ust(10.0);
        let u = uzaklik(sec, b);
        let yu = yz(12.0).kalin(600).orta().renk(if sec == b { Tema::VURGU_YAZI } else { t.yazi });
        c.dolgu(r.sol(olc(&u, yu).0 + 20.0), 12.0, if sec == b { t.vurgu } else { t.kart }); c.yazi(kutu(r.x - olc(&u, yu).0 - 20.0, r.y, olc(&u, yu).0 + 20.0, r.h), &u, yu);
        if let Some((ad, tam)) = tatil(sec) { let y = yz(13.0).kalin(600).renk(if tam { t.uyari } else { t.soluk }).sar(17.0); let h = olc_sarili(&ad, y, a.w); c.yazi(a.ust(h), &ad, y.ustte()); a.ust(10.0); }
        // geçmiş güne hatırlatıcı kurulmaz
        if sec >= b {
            let d = a.alt(38.0); a.alt(12.0);
            if c.dugme(d, Some(simge::EKLE), "Bu güne not ekle", true).tik {
                let no = not::ekle();
                // bugünse sıradaki çeyrek saat, ileri bir günse sabah dokuz
                let dk = if sec == b { let d = (not::yerel(not::simdi()).1 / 15 + 1) * 15; d.min(1439) } else { 540 };
                not::kur(no, not::unixe(sec, dk), 0);
                birazdan(move || not_panel::goster(no));
            }
        }
        let mut o: Vec<(i64, &Not)> = l.iter().filter_map(|n| duser(n, sec).map(|dk| (dk, n))).collect();
        o.sort_by_key(|x| x.0);
        if o.is_empty() { c.simge(kutu(a.x, a.y + a.h * 0.5 - 34.0, a.w, 26.0).ortala(26.0, 26.0), simge::TAKVIM, t.soluk.alfa(0.5)); c.yazi(kutu(a.x, a.y + a.h * 0.5, a.w, 20.0), "Bu güne hatırlatıcı yok", yz(13.0).orta().renk(t.soluk)); return }
        let sigan = ((a.h + 6.0) / 50.0).floor().max(1.0) as usize;
        let goster = if o.len() > sigan { (sigan - 1).max(1) } else { o.len() };
        for (dk, n) in &o[..goster] {
            let k = a.ust(44.0); a.ust(6.0);
            let saat = format!("{:02}:{:02}", dk / 60, dk % 60);
            let e = c.bolge_ayrinti(kimlik(("th", n.no)), k, Imlec::El, true, &format!("{saat} {}", if n.baslik().is_empty() { "Adsız not" } else { n.baslik() }), Rol::Dugme);
            let g = c.gec(kimlik((e.kimlik, "g")), e.uzerinde);
            c.dolgu(k, 12.0, t.kart.karis(t.uzeri, g));
            c.dolgu(kutu(k.x + 8.0, k.y + 10.0, 3.0, k.h - 20.0), 1.5, t.vurgu);
            let mut ic = kutu(k.x + 20.0, k.y, k.w - 30.0, k.h);
            if n.tekrar > 0 { let ty = yz(11.0).renk(t.soluk); let ts = if n.tekrar == 1 { "her gün" } else { "her hafta" }; c.yazi(ic.sag(olc(ts, ty).0), ts, ty.sona()); ic.sag(8.0); }
            c.yazi(kutu(ic.x, k.y + 5.0, ic.w, 16.0), &saat, yz(11.0).kalin(600).renk(t.vurgu));
            c.yazi(kutu(ic.x, k.y + 21.0, ic.w, 18.0), if n.baslik().is_empty() { "Adsız not" } else { n.baslik() }, yz(13.0).kalin(500).renk(t.yazi));
            bilesen::halka(c, &e, 12.0);
            if e.tik { let no = n.no; birazdan(move || not_panel::goster(no)) }
        }
        if o.len() > goster { c.yazi(a.ust(20.0), &format!("+{} hatırlatıcı daha", o.len() - goster), yz(12.0).renk(t.soluk)); }
    }
}

impl Gorunum for Takvim {
    fn ciz(&mut self, c: &mut Ciz) {
        let (t, k, b) = (t(), c.alan, bugun());
        c.p.govde(&[(k, KOSE - 2.0)]);
        c.dolgu(k, KOSE, t.panel);
        let sec = if self.sec == 0 { b } else { self.sec };
        let ay = if self.ay == 0 { ayi(sec) } else { self.ay };
        let l = not::liste();
        let mut a = k.ic2(24.0, 20.0);
        let sag = a.sag(232.0); a.sag(22.0);
        c.ayrac_d(sag.x - 11.0, sag.y, sag.h, t.cizgi);
        self.ay_ciz(c, a, &l, b, sec, ay);
        let sec = if self.sec == 0 { b } else { self.sec };
        self.gun_ciz(c, sag, &l, b, sec);
        c.sonra(((61 - gok::yerel(not::simdi()).6 as u32) * 1000).max(1000)); // gece yarısı "bugün" değişir
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        let sec = if self.sec == 0 { bugun() } else { self.sec };
        match o {
            Olay::Bas { .. } if dongu::zaman() - ACILDI.get() < 0.5 => true,
            Olay::Etkin(false) => { let p = p.clone(); birazdan(move || kapat(&p)); true }
            Olay::Teker { dikey, .. } if *dikey != 0.0 => { let a = if self.ay == 0 { ayi(sec) } else { self.ay }; self.ay_git(a + if *dikey > 0.0 { -1 } else { 1 }, sec); p.yenile(); true }
            Olay::Tus { tus, .. } => {
                match VIRTUAL_KEY(*tus) {
                    VK_ESCAPE => { let p = p.clone(); birazdan(move || kapat(&p)) }
                    VK_LEFT => self.git(sec - 1), VK_RIGHT => self.git(sec + 1), VK_UP => self.git(sec - 7), VK_DOWN => self.git(sec + 7),
                    VK_PRIOR => self.ay_git(ayi(sec) - 1, sec), VK_NEXT => self.ay_git(ayi(sec) + 1, sec), VK_HOME => self.git(bugun()),
                    _ => return false,
                }
                p.yenile(); true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
#[test] fn gunler() {
    let g = |y, m, d| veri::gune(y, m, d);
    // ISO haftası: 1 Ocak 2027 cuma, 2026'nın 53. haftasında; 4 Ocak 2027 pazartesi 1. hafta
    for ((y, m, d), h) in [((2027, 1, 1), 53), ((2027, 1, 4), 1), ((2026, 12, 28), 53), ((2025, 12, 29), 1), ((2024, 12, 30), 1), ((2027, 12, 31), 52)] { assert_eq!(hafta_no(g(y, m, d)), h, "{y}-{m}-{d}") }
    let b = g(2027, 3, 10);
    for (f, s) in [(0, "Bugün"), (1, "Yarın"), (-1, "Dün"), (5, "5 gün sonra"), (-3, "3 gün önce")] { assert_eq!(uzaklik(b + f, b), s) }
    let n = |gun: i64, tekrar| Not { an: not::unixe(gun, 615), tekrar, ..Default::default() };
    assert_eq!(duser(&n(b, 0), b), Some(615)); assert_eq!(duser(&n(b, 0), b + 1), None); assert_eq!(duser(&Not::default(), b), None);
    assert!(duser(&n(b, 1), b + 40).is_some() && duser(&n(b, 1), b - 1).is_none());
    assert!(duser(&n(b, 2), b + 14).is_some() && duser(&n(b, 2), b + 13).is_none() && duser(&n(b, 2), b - 7).is_none());
    // resmî tatiller: sabitler her yıl, dinî bayramlar açıklanan yıllarda; arife yarım gündür
    let t = |y, m, d| tatil(g(y, m, d));
    assert_eq!(t(2031, 10, 29), Some(("Cumhuriyet Bayramı".into(), true))); assert_eq!(t(2027, 10, 28).map(|x| x.1), Some(false)); assert_eq!(t(2027, 1, 1).unwrap().0, "Yılbaşı"); assert_eq!(t(2027, 1, 2), None);
    assert_eq!(t(2027, 3, 8).unwrap(), ("Ramazan Bayramı arifesi (öğleden sonra)".into(), false)); assert_eq!(t(2027, 3, 9).unwrap().0, "Ramazan Bayramı, 1. gün"); assert_eq!(t(2027, 3, 11).unwrap().0, "Ramazan Bayramı, 3. gün"); assert_eq!(t(2027, 3, 12), None);
    assert_eq!(t(2027, 5, 15).map(|x| x.1), Some(false)); assert_eq!(t(2027, 5, 19).unwrap().0, "Atatürk'ü Anma, Gençlik ve Spor Bayramı · Kurban Bayramı, 4. gün"); assert_eq!(t(2027, 5, 20), None); assert_eq!(t(2026, 5, 27).unwrap().0, "Kurban Bayramı, 1. gün"); assert_eq!(t(2025, 3, 30).unwrap().0, "Ramazan Bayramı, 1. gün"); assert_eq!(t(2029, 3, 9), None);
    // ay değişince gün korunur, kısa ayda son güne iner
    let mut t = Takvim::default(); t.ay_git(ayi(g(2027, 2, 1)), g(2027, 1, 31)); assert_eq!(t.sec, g(2027, 2, 28)); t.ay_git(ayi(g(2028, 2, 1)), g(2027, 1, 31)); assert_eq!(t.sec, g(2028, 2, 29));
}
