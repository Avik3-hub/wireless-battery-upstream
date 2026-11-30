# Wireless Battery — UI/UX Design Brief

> ChatGPT / designer LLM için brief. Ürünün **ne yaptığı** ve **ekran/akış/bileşen/durum** düzeyi; HID sürücü veya protokol detayı yok.  
> Dil: Türkçe anlatım + İngilizce ürün etiketleri (UI’da gerçekten görünen metinler).  
> **Hedef görsel (shipped 1:1):** Nov 2026 mockup’ları — rounded dark card, bundled Inter + Font Awesome Free Solid (private fonts), header + büyük %, mint footer, history dropdown, rounded toast.

---

## 1. Product one-liner

**Wireless Battery**, Windows 10/11’de kablosuz kulaklık, fare, klavye ve oyun kumandası gibi çevre birimlerinin pil seviyesini görev çubuğunda (ve isteğe bağlı tray ikonunda) gösteren hafif bir tray uygulamasıdır. Ana deneyim: bak → anla → gerekirse detay / ayar.

---

## 2. Users / context

| Kim | Bağlam |
|-----|--------|
| Oyuncu / periferi kullanıcısı | G HUB, SteelSeries GG, 2.4 GHz alıcı, Bluetooth; birden fazla cihaz aynı anda |
| Çok monitörlü Windows kullanıcısı | Her görev çubuğunda strip; Display Identify sırası önemli |
| Tray-odaklı kullanıcı | Ana pencere yok; flyout + strip + bildirimler |

Dil: Windows görüntüleme dilini otomatik takip eder (EN + ~21 lokalizasyon).

---

## 3. Information architecture

```
Wireless Battery (arka planda)
├── Taskbar strip (opsiyonel widget)
├── Tray NotifyIcon
├── Flyout (custom rounded dark chrome)
│   ├── Header: mint wifi glyph + “Wireless Battery” + pin + close
│   ├── Device rows: tip ikonu | ad (+ LOW chip) | status | pencil/eye | büyük %
│   ├── Vertical drag reorder (üst = strip’te en sol) — persist preferences.order
│   ├── Footer yatay mint: Refresh · + Add wireless device · Battery settings
│   └── Settings cascade (yan panel)
├── Chart (Battery history) — dropdown + hero % + Day/Week/Month + line chart
├── Native context menu (sağ tık)
└── Notices — rounded toast (“Plug in soon · Name · N%”)
```

**Platform:** Win32 GDI + DWM rounded corners (`DWMWA_WINDOW_CORNER_PREFERENCE` + `CreateRoundRectRgn`). Tipografi **Inter**, ikonlar **Font Awesome 6 Free Solid** — EXE içine gömülü private font (`AddFontMemResourceEx`); kullanıcı font kurmaz. CDN / packer yok.

---

## 4. Flyout (mockup 1:1)

**Renk token’ları:**
| Token | Yaklaşık | Kullanım |
|-------|----------|----------|
| BG | `#1A1A1A` | Flyout / chart / toast zemin |
| Hover | `#2C2C2C` | Satır / footer segment hover |
| Border | `#3A3A3A` | İnce çerçeve |
| Mint | `#77DDAA` | Sağlıklı %, footer aksiyonlar, wifi |
| Coral | `#FF6B6B` | Düşük %, LOW chip, iptal |
| Charging | `#6FE08C` | Şarj |

**Chrome:** ~12–15 px köşe yarıçapı; ince border; header ~44 px; row ~56 px; footer ~44 px.

**Header:** mint wifi + title + pin + close (MDL2 glyphs).

**Satır:** tip ikonu | ad (+ coral **LOW** pill) | `On battery · ~…` / `Low battery · ~…` | pencil + eye | sağda büyük semibold % (mint / coral / charging).

**Rename:** inline edit; ✓ mint / ✗ coral (glyph).

**Footer:** 3 segment + dikey ayırıcı; mint Refresh / Add / Battery settings + glyphs.

**Drag reorder:** satır gövdesinde basılı tut → eşik sonrası canlı sıra; bırakınca `preferences.order`. Drag sırasında dışarı tık timer flyout’u kapatmaz; dışarı bırakınca order yine commit edilir.

---

## 5. Chart

- Rounded dark window
- Başlık + close glyph
- **Device dropdown** (ikon + ad + chevron); tık → sonraki cihaz
- Hero büyük % + `−N% in the last …`
- Mint segmented Day / Week / Month (rounded aktif dilim)
- Line + area; düşükte coral seri

---

## 6. Toast

Rounded banner; coral cihaz ikonu; `Plug in soon · Name · N%`; close glyph; tık ile kapanır.

---

## 7. Constraints

- Win32 GDI / DWM; FA CDN veya ekstra packer yok (AV).
- Shipped davranışlar: reorder, eye hide, rename, pin, setup, settings cascade, USB refresh, dynamic width.
- Extra pencereler (history) cursor monitöründe ortalanır.
- **DPI:** `PerMonitorV2` + `GetDpiForWindow`. Windows display scaling wins when set. If a panel stays at 100%, resolution fallback floors UI to ~1080p→100% / ~1440p→125% / ~2160p→150% (`rust/src/dpi.rs`).

---

*Kaynak: Nov 2026 mockup PNG’leri + shipped 1:1 GDI/DWM uygulaması.*
