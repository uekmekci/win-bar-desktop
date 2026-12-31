//! Kendi duvar kâğıtlarımız: yirmisi de çizimdir. Exe'de resim taşınmaz, her ekran boyunda keskindir.
//! Seçilen kâğıt birincil ekranın boyunda çizilir, yerel klasöre PNG yazılır ve Windows'a duvar kâğıdı olarak verilir.
use crate::cekirdek::{ciz::Kayit, *};
use windows::{Win32::{Foundation::HWND, System::Registry::*, UI::WindowsAndMessaging::*}, core::*};

/// (ad, tür, renkler). Kâğıdın numarası sıradaki yeri + 1'dir; 0 "bizimki değil" demektir.
/// Türler: 0 tepeler, 1 kumullar, 2 dalgalar, 3 ışıklar, 4 halkalar.
pub const KAGITLAR: [(&str, u8, [u32; 5]); 20] = [
    // tepeler: gök üstü, ufuk, ışık, ön tepe, arka tepe
    ("Şafak", 0, [0x2A2F63, 0xF4A261, 0xFFE2A8, 0x191A38, 0x9A5F7C]),
    ("Öğle", 0, [0x2F86D6, 0xCDE9F6, 0xFFFFFF, 0x174F47, 0x86BFA6]),
    ("Günbatımı", 0, [0x35275F, 0xEC7B57, 0xFFD08A, 0x1D1433, 0xA04E6F]),
    ("Ay ışığı", 0, [0x060A1C, 0x22306A, 0xEEF2FF, 0x04060E, 0x1A2658]),
    // kumullar: gök üstü, ufuk, sırtın ışığı, gölge, kum
    ("Kum", 1, [0xF3D9B1, 0xF7B77B, 0xFFE8C4, 0x7A3E1D, 0xD98A4B]),
    ("Gül kurusu", 1, [0xF6D5D0, 0xE8A0A8, 0xFFE6E0, 0x5C2A45, 0xC06C84]),
    ("Gece çölü", 1, [0x0E1433, 0x3A3F7A, 0x9AA5E8, 0x070A1C, 0x2B3168]),
    ("Yeşim", 1, [0xD8EFE3, 0x8FCFB5, 0xEFFFF6, 0x0F3D3A, 0x3F9C86]),
    // dalgalar: zemin üstü, zemin altı, üç şerit rengi
    ("Okyanus", 2, [0x031B3A, 0x0A4B78, 0x1FB5C9, 0x3D7BFF, 0x8DF0E0]),
    ("Lav", 2, [0x1A0714, 0x5A0F2E, 0xFF5A3C, 0xFFB03B, 0xE0218A]),
    ("Orman", 2, [0x06201A, 0x0F4D3A, 0x3FD68F, 0xB7E36A, 0x1E9E8A]),
    ("Mor akşam", 2, [0x140B2E, 0x3B1F6E, 0x9B6BFF, 0xFF7AD9, 0x5AC8FA]),
    // ışıklar: zemin ve dört ışık
    ("Kutup", 3, [0x06121F, 0x25D0A8, 0x3A7BFF, 0x8A4DFF, 0x12E0E0]),
    ("Şeftali", 3, [0xFFF1E6, 0xFFB199, 0xFFD27F, 0xFF8FB1, 0xFFC8A8]),
    ("Gece mavisi", 3, [0x05070F, 0x1F3BFF, 0x7A2BFF, 0x00B3FF, 0x2B1F7A]),
    ("Nane", 3, [0xF1FBF6, 0x9EE6C8, 0xA8D8FF, 0xD4F5A8, 0x7FE0D0]),
    // halkalar: gök üstü, ufuk, iç halka, dış halka, yer
    ("Gün doğumu", 4, [0x2B1B4D, 0xFF9E6B, 0xFFE9B0, 0xFF6B6B, 0x1A1030]),
    ("Dolunay", 4, [0x050816, 0x1B2757, 0xF4F6FF, 0x5B73D6, 0x03040B]),
    ("Mercan", 4, [0xFFE3D3, 0xFF9A8B, 0xFFF3E6, 0xFF6F61, 0xB23A48]),
    ("Buz", 4, [0xDDF3FF, 0x9BD3F5, 0xFFFFFF, 0x5AA9E6, 0x2B5C8A]),
];

/// Yatay boyunca yumuşak bir çizgi: birkaç sinüsün toplamı. `l`: (dalga sayısı, kayma, pay).
fn egri(k: Kutu, y: f32, genlik: f32, l: &[(f32, f32, f32)]) -> Vec<(f32, f32)> {
    (0..=128).map(|i| { let u = i as f32 / 128.0; (k.x + k.w * u, k.y + k.h * (y + genlik * l.iter().map(|(n, f, p)| p * (u * n * std::f32::consts::TAU + f).sin()).sum::<f32>())) }).collect()
}
/// Çizginin altında kalan alan (alt kenara kadar) ya da iki çizginin arası.
fn alan(ust: &[(f32, f32)], alt: Option<&[(f32, f32)]>, k: Kutu) -> Yol {
    Yol::kur(|p| {
        p.git(ust[0].0, ust[0].1);
        for (x, y) in &ust[1..] { p.cizgi(*x, *y) }
        match alt { Some(a) => for (x, y) in a.iter().rev() { p.cizgi(*x, *y) }, None => { p.cizgi(k.sag_x(), k.alt_y() + 1.0); p.cizgi(k.x, k.alt_y() + 1.0) } }
        p.kapat()
    })
}
fn cizgi(l: &[(f32, f32)]) -> Yol { Yol::kur(|p| { p.git(l[0].0, l[0].1); for (x, y) in &l[1..] { p.cizgi(*x, *y) } }) }
/// Sıra numarasından değişmez "rastgele" (0-1).
fn zar(i: u32) -> f32 { let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B; x ^= x >> 15; x = x.wrapping_mul(0x2C1B_3C6D); x ^= x >> 12; (x & 0xFFFF) as f32 / 65535.0 }

/// `no` numaralı kâğıdı `k` kutusuna çizer.
pub fn ciz(c: &Kayit, k: Kutu, no: u8) {
    let Some((_, tur, r)) = KAGITLAR.get((no as usize).wrapping_sub(1)) else { return };
    let r = r.map(Renk::h);
    let (w, h) = (k.w, k.h);
    let m = |x: f32, y: f32| n(k.x + w * x, k.y + h * y);
    c.kirp(k, || match tur {
        0 => {
            c.gecis_dikey(k, 0.0, &[(0.0, r[0]), (0.62, r[1]), (1.0, r[1].karis(r[2], 0.35))]);
            let gece = no == 4;
            if gece { for i in 0..140 { let (x, y, b) = (zar(i * 3), zar(i * 3 + 1) * 0.6, zar(i * 3 + 2)); c.daire(m(x, y), h * (0.0009 + 0.0016 * b * b), r[2].alfa(0.25 + 0.6 * b)) } }
            let g = m(0.69, if gece { 0.24 } else { 0.50 });
            c.isik(k, 0.0, g, h * 0.55, h * 0.55, &[(0.0, r[2].alfa(if gece { 0.22 } else { 0.55 })), (1.0, r[2].alfa(0.0))]);
            c.daire(g, h * if gece { 0.045 } else { 0.07 }, r[2]);
            for i in 0..5 {
                let u = i as f32 / 4.0;
                let l = egri(k, 0.56 + 0.085 * i as f32, 0.035 + 0.012 * i as f32, &[(0.9 + 0.35 * i as f32, 1.3 * i as f32 + 0.4, 1.0), (2.3 + 0.2 * i as f32, 2.1 * i as f32, 0.35)]);
                let renk = r[4].karis(r[1], 0.45 * (1.0 - u)).karis(r[3], u);
                c.yol_gecis(&alan(&l, None, k), m(0.0, 0.5 + 0.085 * i as f32), m(0.0, 1.0), &[(0.0, renk.karis(r[1], 0.22 * (1.0 - u))), (1.0, renk.karis(r[3], 0.5))]);
            }
        }
        1 => {
            c.gecis_dikey(k, 0.0, &[(0.0, r[0]), (0.7, r[1])]);
            c.isik(k, 0.0, m(0.24, 0.30), h * 0.62, h * 0.62, &[(0.0, r[2].alfa(0.62)), (0.45, r[2].alfa(0.22)), (1.0, r[2].alfa(0.0))]);
            for i in 0..5 {
                let (u, ters) = (i as f32 / 4.0, i % 2 == 1);
                let l = egri(k, 0.44 + 0.12 * i as f32, 0.07, &[(0.55 + 0.12 * i as f32, 0.9 + 2.4 * i as f32, 1.0), (1.4, 1.7 * i as f32, 0.28)]);
                let (acik, koyu) = (r[4].karis(r[2], 0.55 * (1.0 - u)), r[4].karis(r[3], 0.35 + 0.5 * u));
                // ışık bir yandan gelir: sırtın bir yanı aydınlık, öbürü gölge; katmanlar sırayla ters düşer
                c.yol_gecis(&alan(&l, None, k), m(if ters { 1.0 } else { 0.0 }, 0.4 + 0.12 * i as f32), m(if ters { 0.25 } else { 0.75 }, 1.0), &[(0.0, acik), (0.55, r[4].karis(r[3], 0.25 * u)), (1.0, koyu)]);
                c.yol_ciz(&cizgi(&l), r[2].alfa(0.35 * (1.0 - u * 0.6)), (h * 0.0016).max(1.0));
            }
        }
        2 => {
            c.gecis(k, 0.0, m(0.0, 0.0), m(1.0, 1.0), &[(0.0, r[0]), (1.0, r[1])]);
            c.isik(k, 0.0, m(0.8, 0.15), h * 0.9, h * 0.7, &[(0.0, r[3].alfa(0.20)), (1.0, r[3].alfa(0.0))]);
            for i in 0..7 {
                let f = i as f32;
                let ust = egri(k, 0.20 + 0.095 * f, 0.09, &[(0.8 + 0.07 * f, 0.9 * f + 0.3, 1.0), (1.9, 1.3 * f, 0.3)]);
                let alt = egri(k, 0.33 + 0.095 * f, 0.10, &[(0.7 + 0.05 * f, 0.9 * f + 1.1, 1.0), (2.4, 0.7 * f + 2.0, 0.25)]);
                let renk = r[2 + i % 3];
                c.yol_gecis(&alan(&ust, Some(&alt), k), m(0.0, 0.0), m(1.0, 0.25), &[(0.0, renk.alfa(0.05)), (0.35 + 0.05 * f, renk.alfa(0.50)), (1.0, renk.alfa(0.12))]);
                c.yol_ciz(&cizgi(&ust), Renk::BEYAZ.alfa(0.10), (h * 0.0012).max(1.0));
            }
        }
        3 => {
            c.dolgu(k, 0.0, r[0]);
            for (i, (x, y, b)) in [(0.16, 0.22, 0.85), (0.84, 0.18, 0.75), (0.62, 0.80, 0.90), (0.22, 0.88, 0.70), (0.50, 0.46, 0.55), (0.95, 0.70, 0.60)].into_iter().enumerate() {
                let renk = r[1 + i % 4];
                c.isik(k, 0.0, m(x, y), h * b * 1.25, h * b, &[(0.0, renk.alfa(0.80)), (0.5, renk.alfa(0.32)), (1.0, renk.alfa(0.0))]);
            }
        }
        _ => {
            c.gecis_dikey(k, 0.0, &[(0.0, r[0]), (0.74, r[1])]);
            let g = m(0.5, 0.74);
            for i in 0..8 { let u = i as f32 / 7.0; c.daire(g, h * (0.86 - 0.105 * i as f32), r[3].karis(r[2], u).alfa(0.10 + 0.11 * u)) }
            c.daire(g, h * 0.105, r[2]);
            let yer = kutu(k.x, k.y + h * 0.74, w, h * 0.26 + 1.0);
            c.gecis_dikey(yer, 0.0, &[(0.0, r[4].karis(r[1], 0.25)), (1.0, r[4])]);
            // ışığın yerdeki yansıması: ufka yakın geniş ve parlak, öne doğru silik
            for i in 0..6 { let f = i as f32; let (y, en) = (0.765 + 0.036 * f, 0.20 - 0.022 * f); c.dolgu(kutu(k.x + w * (0.5 - en / 2.0), k.y + h * y, w * en, (h * 0.006).max(1.0)), h * 0.003, r[2].alfa(0.50 - 0.07 * f)) }
        }
    });
}

/// Düz geçişlerde bant görünmesin diye incecik kum (±2 düzey); saydamlık kalmaz.
fn kumla(v: &mut [u8]) {
    let mut s = 0x2545_F491u32;
    for p in v.chunks_exact_mut(4) { s ^= s << 13; s ^= s >> 17; s ^= s << 5; let d = (s % 5) as i16 - 2; for b in &mut p[..3] { *b = (*b as i16 + d).clamp(0, 255) as u8 } p[3] = 255 }
}
/// Kâğıdı Windows'un duvar kâğıdı yapar; `bitti(oldu)` arayüzde çağrılır. Sınamada sisteme dokunmaz.
/// Seçim `ayarlar.kagit`e burada yazılır: ayar penceresi o sırada kapanmış olabilir.
pub fn uygula(no: u8, bitti: impl FnOnce(bool) + Send + 'static) {
    let yaz = move |oldu: bool| { if oldu { crate::ayarlar::degistir(|a| a.kagit = no) } bitti(oldu) };
    if sinamada() { return ui(move || yaz(true)) }
    // shortcut: birincil ekranın boyunda çizilir, daha büyük ikinci ekranda Windows büyütür; ekran başına ayrı kâğıt gerekirse IDesktopWallpaper
    let e = pencere::ekran(HWND::default()).0;
    let (w, h) = ((e.2 - e.0).clamp(640, 7680) as u32, (e.3 - e.1).clamp(360, 4320) as u32);
    let k = Kayit::yeni(1.0);
    ciz(&k, kutu(0.0, 0.0, w as f32, h as f32), no);
    // art arda seçimde işler sırayla koşar, eskiyen atlanır: biri öbürünün dosyasını silmez, son seçilen kalır
    let n = SIRA.fetch_add(1, Relaxed) + 1;
    is_sonra(move || { let _k = kilit(&KILIT); (SIRA.load(Relaxed) == n).then(|| uygula_esz(no, w, h, k)) }, move |r| if let Some(oldu) = r { yaz(oldu) });
}
static SIRA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static KILIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
use std::sync::atomic::Ordering::Relaxed;
fn uygula_esz(no: u8, w: u32, h: u32, k: Kayit) -> bool {
    let Ok(mut v) = resme_ciz(vec![255; (w * h * 4) as usize], w, h, (0.0, 0.0), k) else { return false };
    kumla(&mut v);
    let klasor = ayar::yerel().join("duvar");
    let yol = klasor.join(format!("kagit-{no}-{w}x{h}.png"));
    let Ok(p) = resim::png(&Resim::yeni(w, h, v)) else { return false };
    if std::fs::create_dir_all(&klasor).is_err() || std::fs::write(&yol, p).is_err() { return false }
    let yaz = |ad: PCWSTR, d: &str| { let v: Vec<u16> = d.encode_utf16().chain([0]).collect(); unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, w!(r"Control Panel\Desktop"), ad, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2); } };
    yaz(w!("WallpaperStyle"), "10"); yaz(w!("TileWallpaper"), "0"); // doldur: başka boydaki ekranda da kenarsız
    let y: Vec<u16> = yol.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    let oldu = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(y.as_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }.is_ok();
    if oldu { for d in std::fs::read_dir(&klasor).into_iter().flatten().flatten() { if d.path() != yol { let _ = std::fs::remove_file(d.path()); } } }
    oldu
}
/// Bu yol bizim yazdığımız kâğıt mı (Windows'tan başka resim seçilince ayarlardaki seçim kalksın).
pub fn bizim(yol: &std::path::Path) -> bool { yol.starts_with(ayar::yerel().join("duvar")) }

#[cfg(test)]
mod sinama {
    use super::*;
    /// Yirmi kâğıt tek tabloda: `target/duvarlar.png`. Her biri kutusunu doldurur, kutunun dışına taşmaz.
    #[test] fn tablo() {
        sinama_baslat();
        let (kw, kh, pay) = (480u32, 270u32, 12u32);
        let (w, h) = (5 * (kw + pay) + pay, 4 * (kh + pay) + pay);
        let k = Kayit::yeni(1.0);
        for i in 0..20u32 { ciz(&k, kutu((pay + (i % 5) * (kw + pay)) as f32, (pay + (i / 5) * (kh + pay)) as f32, kw as f32, kh as f32), i as u8 + 1) }
        ciz(&k, kutu(0.0, 0.0, 10.0, 10.0), 0); ciz(&k, kutu(0.0, 0.0, 10.0, 10.0), 21); // olmayan numara bir şey çizmez
        let mut v = resme_ciz(vec![0; (w * h * 4) as usize], w, h, (0.0, 0.0), k).unwrap();
        let px = |v: &[u8], x: u32, y: u32| { let i = ((y * w + x) * 4) as usize; [v[i], v[i + 1], v[i + 2], v[i + 3]] };
        for i in 0..20u32 {
            let (x, y) = (pay + (i % 5) * (kw + pay), pay + (i / 5) * (kh + pay));
            for (a, b) in [(x + 1, y + 1), (x + kw - 2, y + 1), (x + 1, y + kh - 2), (x + kw - 2, y + kh - 2), (x + kw / 2, y + kh / 2)] { assert_eq!(px(&v, a, b)[3], 255, "{}: kutu dolu", KAGITLAR[i as usize].0) }
            for (a, b) in [(x - 3, y + 5), (x + kw + 2, y + 5), (x + 5, y - 3), (x + 5, y + kh + 2)] { assert_eq!(px(&v, a, b)[3], 0, "{}: taşma yok", KAGITLAR[i as usize].0) }
        }
        let onceki = v.clone(); kumla(&mut v); assert!(v.chunks(4).all(|p| p[3] == 255) && v.iter().zip(&onceki).all(|(a, b)| (*a as i16 - *b as i16).abs() <= 2 || *b == 0));
        resim::png_yaz(&Resim::yeni(w, h, onceki), std::path::Path::new("target/duvarlar.png")).unwrap();
        // tam boy bir örnek: geçişlerin ve kumun gerçek ekrandaki hali
        for no in [3u8, 9, 13] { let k = Kayit::yeni(1.0); ciz(&k, kutu(0.0, 0.0, 1920.0, 1080.0), no); let mut v = resme_ciz(vec![255; 1920 * 1080 * 4], 1920, 1080, (0.0, 0.0), k).unwrap(); kumla(&mut v); resim::png_yaz(&Resim::yeni(1920, 1080, v), std::path::Path::new(&format!("target/duvar-{no}.png"))).unwrap() }
        assert!(bizim(&ayar::yerel().join("duvar").join("kagit-1-10x10.png")) && !bizim(std::path::Path::new(r"C:\Windows\Web\Wallpaper\img0.jpg")));
        assert_eq!(std::collections::HashSet::<&str>::from_iter(KAGITLAR.iter().map(|k| k.0)).len(), 20, "adlar farklı");
    }
}
