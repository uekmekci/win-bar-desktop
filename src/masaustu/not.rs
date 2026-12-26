//! Notlar ve hatırlatıcıları (notlar.txt: her satır bir not). Zamanı gelen, kabuğun soru kartıyla sorulur.
//! Bekleyen tek zamanlayıcı vardır: en yakın hatırlatıcı. Uyanınca, saat değişince, ekran açılınca ve tam ekrandan çıkınca yeniden bakılır.
use super::veri;
use crate::{ayarlar, cekirdek::*, gok, kabuk::{self, Komut}};
use std::cell::{Cell, RefCell};

const DOSYA: &str = "notlar.txt";
/// Dosya okunamazken yazılanlar buraya iner, sonraki okumada asıl dosyaya katılır.
const EK: &str = "notlar-ek.txt";
pub const ERTELE: i64 = 600;
/// `an`: hatırlatma anı (Unix sn, 0: yok). `tekrar`: 0 bir kez, 1 her gün, 2 her hafta. `ertele`: ertelenen an; tekrarın saati kaymasın diye ayrı.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Not { pub no: u64, pub metin: String, /** son değişiklik */ pub yazim: i64, pub an: i64, pub tekrar: u8, pub ertele: i64 }
impl Not {
    pub fn vakit(&self) -> i64 { if self.ertele > 0 { self.ertele } else { self.an } }
    pub fn baslik(&self) -> &str { self.metin.lines().map(str::trim).find(|s| !s.is_empty()).unwrap_or("") }
    /// Başlıktan sonrası, tek satırda.
    pub fn devam(&self) -> String { self.metin.lines().map(str::trim).filter(|s| !s.is_empty()).skip(1).collect::<Vec<_>>().join(" ") }
    fn bos(&self) -> bool { self.an == 0 && self.metin.trim().is_empty() }
}
thread_local! {
    static L: RefCell<Vec<Not>> = const { RefCell::new(Vec::new()) };
    static OKUNDU: Cell<bool> = const { Cell::new(false) };
    static SON: Cell<u64> = const { Cell::new(0) };
    static KAYIT: Cell<usize> = const { Cell::new(0) };
    /// Yazmanın sonucuna bakacak zamanlayıcı.
    static SONUC: Cell<usize> = const { Cell::new(0) };
    static ZAMAN: Cell<usize> = const { Cell::new(0) };
    /// Kartta sorulan ya da sırasını bekleyen not (0: yok).
    static SORULAN: Cell<u64> = const { Cell::new(0) };
    /// Son silinen: sırası, kendisi, silindiği an.
    static SILINEN: RefCell<Option<(usize, Not, f64)>> = const { RefCell::new(None) };
}
/// Gerçek saat (güneş çekilirken masanın saati kayar, hatırlatıcılar kaymaz).
pub fn simdi() -> i64 { gok::unix() - gok::kayma() }
pub fn liste() -> Vec<Not> { L.with(|l| l.borrow().clone()) }
pub fn al(no: u64) -> Option<Not> { L.with(|l| l.borrow().iter().find(|n| n.no == no).cloned()) }
pub fn okundu() -> bool { OKUNDU.get() }
fn yeni_no() -> u64 { SON.set(SON.get() + 1); SON.get() }

// ---------- dosya
fn coz(m: &str) -> Vec<Not> {
    m.lines().filter(|s| !s.trim().is_empty()).map(|s| {
        let p: Vec<&str> = s.splitn(5, '\t').collect();
        let say = |i: usize| p.get(i).and_then(|x| x.parse::<i64>().ok()).filter(|v| (0..=32_503_680_000).contains(v));
        match (p.get(4), say(0), say(1), say(2), say(3)) {
            (Some(m), Some(yazim), Some(an), Some(tekrar), Some(ertele)) => Not { no: yeni_no(), metin: ac(m), yazim, an, tekrar: tekrar.min(2) as u8, ertele: if an > 0 { ertele } else { 0 } },
            _ => Not { no: yeni_no(), metin: s.to_string(), ..Default::default() }, // elle yazılmış ya da bozuk satır: yazı kaybolmaz
        }
    }).collect()
}
fn ac(s: &str) -> String {
    let (mut c, mut e) = (s.chars(), String::with_capacity(s.len()));
    while let Some(k) = c.next() { if k != '\\' { e.push(k); continue } match c.next() { Some('n') => e.push('\n'), Some('r') => e.push('\r'), Some(k) => e.push(k), None => e.push('\\') } }
    e
}
fn yaz(l: &[Not]) -> String { l.iter().filter(|n| !n.bos()).map(|n| format!("{}\t{}\t{}\t{}\t{}\r\n", n.yazim, n.an, n.tekrar, n.ertele, n.metin.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r"))).collect() }
/// Okunamayan dosyanın üstüne yazılmaz; okunana dek seyrelerek yeniden denenir, o arada yazılanlar başa eklenir.
pub fn oku() { is_sonra(|| ayar::oku(EK), |m| { if let Some(m) = m { L.with(|l| l.borrow_mut().extend(coz(&m))) } oku_asil(5000) }) }
fn oku_asil(ms: u32) {
    is_sonra(|| ayar::oku_hali(DOSYA), move |m| {
        if m == ayar::Okuma::Okunamadi { bak(); super::notlar_degisti(); sonra(ms, move || oku_asil((ms * 2).min(300_000))); return }
        let gelen = if let ayar::Okuma::Metin(m) = m { coz(&m) } else { vec![] };
        // ek dosyadaki, geçen sefer asıl dosyaya da yazılmış olabilir
        let bekleyen = L.with(|l| { let mut l = l.borrow_mut(); l.retain(|n| !gelen.iter().any(|g| Not { no: n.no, ..g.clone() } == *n)); let b = !l.is_empty(); l.extend(gelen); b });
        OKUNDU.set(true);
        if bekleyen { kaydet() } else { ek_sil() }
        bak(); super::notlar_degisti();
    })
}
/// Yarım saniye durulunca yazar (her tuşta diske gidilmez).
fn kaydet() { sonra_iptal(KAYIT.get()); KAYIT.set(sonra(500, || { bosalt(); super::notlar_degisti() })) }
/// Bekleyen (ya da son seferinde yazılamayan) değişikliği hemen yazıcıya verir.
pub fn bosalt() { bosalt_dene(5000) }
fn bosalt_dene(ms: u32) {
    let (k, ad) = (KAYIT.replace(0), if OKUNDU.get() { DOSYA } else { EK });
    sonra_iptal(k);
    if k == 0 && !ayarlar::dustu(ad) { return }
    ayarlar::sirali_yaz(ad, L.with(|l| yaz(&l.borrow())));
    // disk dolu, dosya tutuluyor: başka değişiklik olmasa da yeniden denenir
    sonra_iptal(SONUC.get()); SONUC.set(sonra(ms, move || if ayarlar::dustu(ad) { bosalt_dene((ms * 2).min(300_000)) } else if ad == DOSYA { ek_sil() }));
}
fn ek_sil() { is(|| { let _ = std::fs::remove_file(ayar::yol(EK)); }) }

// ---------- değişiklikler
/// En üste boş not açar; en üstteki zaten boşsa odur.
pub fn ekle() -> u64 { L.with(|l| { let mut l = l.borrow_mut(); if let Some(n) = l.first().filter(|n| n.bos()) { return n.no } let no = yeni_no(); l.insert(0, Not { no, ..Default::default() }); no }) }
pub fn yazildi(no: u64, metin: String) { L.with(|l| if let Some(n) = l.borrow_mut().iter_mut().find(|n| n.no == no) { (n.metin, n.yazim) = (metin, simdi()) }); kaydet() }
pub fn kur(no: u64, an: i64, tekrar: u8) { L.with(|l| if let Some(n) = l.borrow_mut().iter_mut().find(|n| n.no == no) { (n.an, n.tekrar, n.ertele) = (an, if an > 0 { tekrar } else { 0 }, 0) }); kaydet(); bak() }
/// Yalnız tekrarı değiştirir: ertelenen an yerinde kalır.
pub fn tekrarla(no: u64, tekrar: u8) { L.with(|l| if let Some(n) = l.borrow_mut().iter_mut().find(|n| n.no == no && n.an > 0) { n.tekrar = tekrar }); kaydet() }
pub fn sil(no: u64) { L.with(|l| { let mut l = l.borrow_mut(); if let Some(i) = l.iter().position(|n| n.no == no) { let n = l.remove(i); if !n.bos() { SILINEN.with(|s| *s.borrow_mut() = Some((i, n, zaman()))) } } }); kaydet(); bak() }
/// Son silinen on dakika boyunca geri alınabilir.
pub fn silinen_var() -> bool { SILINEN.with(|s| s.borrow().as_ref().is_some_and(|x| zaman() - x.2 < 600.0)) }
pub fn geri_al() -> Option<u64> { let (i, n, _) = SILINEN.take()?; let no = n.no; L.with(|l| { let mut l = l.borrow_mut(); let i = i.min(l.len()); l.insert(i, n) }); kaydet(); bak(); Some(no) }
/// Yazılmadan bırakılan boş notlar kalkar.
pub fn topla() { L.with(|l| l.borrow_mut().retain(|n| !n.bos())) }

// ---------- zaman
/// Bilgisayarın yerel günü ve gece yarısından beri geçen dakika.
pub fn yerel(u: i64) -> (i64, i64) { let t = gok::yerel(u); (veri::yerel_gun(u), t.4 as i64 * 60 + t.5 as i64) }
/// Yerel gün ve dakikadan Unix saniyesi. Yaz saati geçişinde atlanan saat bir saat kayar.
pub fn unixe(gun: i64, dk: i64) -> i64 { let n = gun * 86_400 + dk * 60; let fark = |u: i64| { let (g, d) = yerel(u); g * 86_400 + d * 60 - u.div_euclid(60) * 60 }; let u = n - fark(n); n - fark(u) }
/// Tekrarın `u`dan sonraki ilk anı; bir kerelikse 0.
fn siradaki(an: i64, tekrar: u8, u: i64) -> i64 {
    let adim = match tekrar { 1 => 1, 2 => 7, _ => return 0 };
    let (g, dk) = yerel(an);
    let mut k = ((yerel(u).0 - g) / adim).max(1);
    while unixe(g + k * adim, dk) <= u { k += 1 }
    unixe(g + k * adim, dk)
}
/// "Bugün 15:00", "Yarın 09:00", "Pazar 09:00", "3 Ocak 09:00"
pub fn zaman_yazisi(an: i64, u: i64) -> String {
    let (g, b, s) = (yerel(an).0, yerel(u).0, gok::saat_yaz(an));
    match g - b { 0 => format!("Bugün {s}"), 1 => format!("Yarın {s}"), -1 => format!("Dün {s}"), 2..=6 => format!("{} {s}", gok::GUNLER[gok::yerel(an).3 as usize % 7]), _ => { let (y, a, d) = veri::gunden(g); let yil = if y == veri::gunden(b).0 { String::new() } else { format!(" {y}") }; format!("{d} {}{yil} {s}", gok::AYLAR[a as usize - 1]) } }
}
/// Bekleyen hatırlatıcılara bakar: zamanı geleni sordurur, yoksa en yakınına kurulur.
pub fn bak() {
    sonra_iptal(ZAMAN.replace(0));
    let u = simdi();
    let Some(n) = L.with(|l| l.borrow().iter().filter(|n| n.vakit() > 0).min_by_key(|n| n.vakit()).cloned()) else { return };
    // uzun bekleyiş bölünür: zamanlayıcı günlerce uzaktaki anı kaçırmasın
    if n.vakit() > u { ZAMAN.set(sonra(((n.vakit() - u).min(6 * 3600) * 1000) as u32 + 20, bak)); return }
    if SORULAN.get() != 0 || !super::gorulur() { return } // yanıt, ekranın açılması, tam ekrandan çıkış yeniden baktırır
    SORULAN.set(n.no);
    let zaman = format!("Hatırlatıcı: {}", zaman_yazisi(n.an, u));
    let (baslik, devam) = (n.baslik(), n.devam());
    kabuk::komut(Komut::Hatirlat { no: n.no, baslik: if baslik.is_empty() { "Hatırlatıcı".into() } else { kisa(baslik, 80) }, metin: if devam.is_empty() { zaman } else { format!("{zaman}\n{}", kisa(&devam, 200)) } });
}
fn kisa(s: &str, n: usize) -> String { if s.chars().count() <= n { s.into() } else { format!("{}…", s.chars().take(n).collect::<String>().trim_end()) } }
/// Kart şu an gösterilemedi (başka soru yanıt bekliyor): güncel haliyle yeniden sorulur.
pub fn yine() { SORULAN.set(0); bak() }
/// Kart yanıtlandı.
pub fn yanit(no: u64, ertele: bool) {
    let u = simdi();
    // kart dururken silinmiş ya da ileri alınmış olabilir
    L.with(|l| if let Some(n) = l.borrow_mut().iter_mut().find(|n| n.no == no && n.vakit() > 0 && n.vakit() <= u) { if ertele { n.ertele = u + ERTELE } else {
        let s = siradaki(n.an, n.tekrar, u);
        // yaz saatine geçişte o saat yoktur: bir kereliğine kayar, tekrarın kendi saati değişmez
        if s > 0 && yerel(s).1 != yerel(n.an).1 { n.ertele = s } else { (n.ertele, n.an) = (0, s) }
        if n.an == 0 { n.tekrar = 0 }
    } });
    kaydet(); yine();
}
/// Karttaki satır: hatırlatıcı mı, sözü, sağındaki.
pub fn ozet() -> (bool, String, String) {
    L.with(|l| {
        let l = l.borrow();
        if let Some(n) = l.iter().filter(|n| n.vakit() > 0).min_by_key(|n| n.vakit()) { return (true, if n.baslik().is_empty() { "Hatırlatıcı".into() } else { kisa(n.baslik(), 80) }, zaman_yazisi(n.vakit(), simdi())) }
        let dolu: Vec<_> = l.iter().filter(|n| !n.bos()).collect();
        dolu.first().map_or((false, "Not ekle".into(), String::new()), |n| (false, kisa(n.baslik(), 80), if dolu.len() > 1 { format!("{} not", dolu.len()) } else { String::new() }))
    })
}
#[cfg(test)]
pub fn sinama_kur(l: &[(&str, i64, u8)]) -> Vec<u64> { bosalt(); SORULAN.set(0); SILINEN.take(); OKUNDU.set(true); let v: Vec<_> = l.iter().map(|(m, an, t)| Not { no: yeni_no(), metin: m.to_string(), yazim: simdi() - 3600, an: *an, tekrar: *t, ertele: 0 }).collect(); let n = v.iter().map(|n| n.no).collect(); L.with(|x| *x.borrow_mut() = v); bak(); super::notlar_degisti(); n }

#[cfg(test)]
mod sinama {
    use super::*;
    use std::rc::Rc;
    const U: i64 = 1_798_275_600; // 26.12.2026 09:00 UTC
    #[test] fn dosya() {
        let l = vec![Not { no: 1, metin: "Süt\n\"ekmek\"\\n\tve\r\nelma".into(), yazim: 5, an: 77, tekrar: 2, ertele: 88 }, Not { no: 2, metin: "ğ".into(), ..Default::default() }];
        let g = coz(&yaz(&l)); assert_eq!(g.iter().map(|n| Not { no: 0, ..n.clone() }).collect::<Vec<_>>(), l.iter().map(|n| Not { no: 0, ..n.clone() }).collect::<Vec<_>>());
        assert_eq!(yaz(&[Not::default()]), "", "boş not yazılmaz");
        let b = coz("elle yazılmış satır\r\n\r\n1\t-5\t0\t0\tbozuk an\n1\t2\t9\t0\tson\\"); assert_eq!(b.iter().map(|n| (n.metin.as_str(), n.an, n.tekrar)).collect::<Vec<_>>(), [("elle yazılmış satır", 0, 0), ("1\t-5\t0\t0\tbozuk an", 0, 0), ("son\\", 2, 2)]);
    }
    #[test] fn zamanlar() {
        for u in [U, U + 86_400 * 100, U + 86_400 * 200] { let (g, d) = yerel(u); assert_eq!(unixe(g, d), u); assert_eq!(yerel(unixe(g + 40, 9 * 60)), (g + 40, 9 * 60)); }
        let (g, _) = yerel(U); let an = unixe(g, 9 * 60);
        assert_eq!(siradaki(an, 0, U), 0);
        assert_eq!(yerel(siradaki(an, 1, an)), (g + 1, 540)); assert_eq!(yerel(siradaki(an, 1, an + 86_400 * 10 + 60)), (g + 11, 540), "bilgisayar on gün kapalıydı: bir kez sorulur, sıradaki yarındır");
        assert_eq!(yerel(siradaki(an, 2, an + 60)), (g + 7, 540)); assert_eq!(yerel(siradaki(an, 2, an + 86_400 * 7)), (g + 14, 540)); assert_eq!(yerel(siradaki(an, 2, an + 86_400 * 9)), (g + 14, 540));
        let y = |gun: i64| zaman_yazisi(unixe(g + gun, 545), an); assert_eq!([y(0), y(1), y(-1), y(2), y(9), y(370)], ["Bugün 09:05", "Yarın 09:05", "Dün 09:05", "Pazartesi 09:05", "4 Ocak 2027 09:05", "31 Aralık 2027 09:05"]);
    }
    /// Zamanı gelen bir kez sorulur; ertele, tamam, tekrar, silinen not, aynı ana düşen iki not.
    #[test] fn hatirlatma() {
        sinama_baslat();
        gok::kaydir(0); gok::ani_sabitle(Some(U));
        let k = Rc::new(RefCell::new(vec![])); let k2 = k.clone(); kabuk::isleyen(move |x| if let Komut::Hatirlat { no, baslik, metin } = x { k2.borrow_mut().push((no, baslik, metin)) });
        let gec = |sn: i64| { gok::ani_sabitle(Some(gok::unix() + sn)); dongu::zaman_ileri(sn as f64 * 1000.0 + 50.0); dongu::pompala(5) };
        let al = || std::mem::take(&mut *k.borrow_mut());
        let no = sinama_kur(&[("Çay\ndemle\n\nve iç", U + 60, 0), ("İlaç", U + 60, 1), ("Yalnız not", 0, 0)]);
        gec(30); assert!(al().is_empty()); gec(31);
        let g = al(); assert_eq!(g.len(), 1); assert_eq!((g[0].0, g[0].1.as_str()), (no[0], "Çay")); assert!(g[0].2.starts_with("Hatırlatıcı: Bugün ") && g[0].2.ends_with("\ndemle ve iç"));
        gec(100); bak(); dongu::pompala(3); assert!(al().is_empty(), "yanıtlanmadan ikinci kez sorulmaz");
        yanit(no[0], true); tekrarla(no[0], 1); tekrarla(no[0], 0); dongu::pompala(5); assert_eq!(al()[0].0, no[1], "sıradaki"); yanit(no[1], false); dongu::pompala(5); assert!(al().is_empty());
        let i = super::al(no[1]).unwrap(); assert_eq!(i.an, U + 60 + 86_400);
        gec(599); assert!(al().is_empty()); gec(2); assert_eq!(al()[0].0, no[0], "on dakika sonra yine"); yine(); dongu::pompala(3); assert_eq!(al().len(), 1, "başka soru bekliyordu");
        sil(no[0]); yanit(no[0], false); dongu::pompala(5); assert!(al().is_empty()); assert_eq!(super::liste().len(), 2);
        // geri alınınca yine sorulur; ertelenmiş bir tekrarın saati kaymaz
        assert_eq!(geri_al(), Some(no[0])); dongu::pompala(5); assert_eq!(al().len(), 1); yanit(no[0], false); assert_eq!(super::al(no[0]).unwrap().an, 0);
        gec(86_400); assert_eq!(al()[0].0, no[1]); yanit(no[1], true); gec(601); assert_eq!(al().len(), 1); yanit(no[1], false); assert_eq!(super::al(no[1]).unwrap().an, U + 60 + 2 * 86_400);
        kur(no[1], 0, 1); assert_eq!(super::al(no[1]).unwrap().tekrar, 0); gec(3 * 86_400); assert!(al().is_empty());
        sinama_kur(&[]); gok::ani_sabitle(None);
    }
    /// Yazılan diske iner; okunamayan dosya ezilmez, o arada yazılan not kaybolmaz.
    #[test] fn kayit() {
        sinama_baslat(); sinama_kur(&[]); ayarlar::bosalt_esz();
        let y = ayar::klasor().join(DOSYA);
        let no = ekle(); assert_eq!(ekle(), no, "boş not iki kez açılmaz"); yazildi(no, "bir\niki".into()); bosalt(); ayarlar::bosalt_esz();
        assert!(std::fs::read_to_string(&y).unwrap().ends_with("\tbir\\niki\r\n"));
        use std::os::windows::fs::OpenOptionsExt;
        let tutan = std::fs::OpenOptions::new().read(true).share_mode(0).open(&y).unwrap();
        L.with(|l| l.borrow_mut().clear()); OKUNDU.set(false); oku(); dongu::bekle(1500, || false); assert!(!okundu());
        let no = ekle(); yazildi(no, "üç".into()); bosalt(); ayarlar::bosalt_esz(); assert_eq!(coz(&ayar::oku(EK).unwrap())[0].metin, "üç", "okunamazken yazılan da diske iner");
        // o sırada kapanıp yeniden açıldı
        L.with(|l| l.borrow_mut().clear()); oku(); dongu::bekle(1500, || false); assert_eq!((okundu(), liste().len()), (false, 1)); drop(tutan);
        dongu::zaman_ileri(5000.0); assert!(dongu::bekle(4000, okundu)); assert_eq!(liste().iter().map(|n| n.metin.as_str()).collect::<Vec<_>>(), ["üç", "bir\niki"]);
        dongu::zaman_ileri(600.0); dongu::pompala(5); bosalt(); ayarlar::bosalt_esz(); assert_eq!(coz(&std::fs::read_to_string(&y).unwrap()).len(), 2);
        let ek = ayar::oku(EK).unwrap(); dongu::zaman_ileri(5100.0); assert!(dongu::bekle(2000, || !ayar::yol(EK).exists())); assert_eq!(liste().len(), 2);
        // ek dosya silinemeden kapanmıştı: not iki kez görünmez
        std::fs::write(ayar::yol(EK), ek).unwrap(); L.with(|l| l.borrow_mut().clear()); OKUNDU.set(false); oku(); assert!(dongu::bekle(3000, okundu)); assert_eq!(liste().len(), 2); assert!(dongu::bekle(2000, || !ayar::yol(EK).exists()));
        // yazarken dosya tutuluyordu: başka değişiklik olmasa da sonra yazılır
        let tutan = std::fs::OpenOptions::new().read(true).share_mode(0).open(&y).unwrap(); let no = super::liste()[0].no; yazildi(no, "dört".into()); bosalt(); ayarlar::bosalt_esz(); assert!(ayarlar::dustu(DOSYA)); drop(tutan);
        dongu::zaman_ileri(5100.0); dongu::pompala(3); ayarlar::bosalt_esz(); assert!(std::fs::read_to_string(&y).unwrap().contains("dört") && !ayarlar::dustu(DOSYA));
        sinama_kur(&[]); let _ = std::fs::remove_file(y);
    }
}
