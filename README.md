# Phai Browser · เบราว์เซอร์ของไผ่

เว็บเบราว์เซอร์ของ **ไผ่ (Phai)**: เปลือกของไผ่เขียนด้วย Rust ออกแบบด้วย **Phai Studio** ภาษาไทยก่อน
วาดหน้าเว็บด้วยเครื่องยนต์ **[Servo](https://servo.org)** (Rust, MPL 2.0) ใช้ฟรีแบบวิทยาทาน

> Phai Browser is Phai's web browser: a Rust shell designed in Phai Studio, Thai first, on the Servo
> engine. Free to use, learn from and build on.

## ทำอะไรได้

- **แท็บ** ไอคอนของเว็บบนแท็บ, **กลุ่มแท็บ** (คลิกขวาที่แท็บ, ป้ายสี, พับ/กาง), ลิงก์ที่เปิดแท็บใหม่
- **ช่องที่อยู่** คลิกครั้งแรกเลือกทั้งหมด, คัดลอก/วาง, ค้นหาด้วยเครื่องมือที่เลือก (ค่าเริ่มต้น: ไม่ใช้)
- **ที่คั่นหน้า** ☆ และ **แถบที่คั่นหน้า** (Ctrl+Shift+B), นำเข้าที่คั่นหน้าจาก Chrome ในเครื่อง
- **ประวัติ, ดาวน์โหลด, ค้นหาในหน้า** (Ctrl+F), **ซูม**, **เต็มจอ** (F11)
- **พิมพ์** (Ctrl+P, ทั้งหน้า, เลือกหน้าได้, พิมพ์เป็น PDF ได้) และ **บันทึกหน้าเป็นรูปภาพ** (Ctrl+Shift+S)
- **รหัสผ่าน**: ถามบันทึกตอนล็อกอิน, เข้ารหัสด้วย Windows DPAPI, กรอกให้เองครั้งถัดไป
- **ล็อกอินค้างไว้** ข้ามการเปิดปิดโปรแกรม; **หน้าต่างส่วนตัว** และ **โหมดผู้เยี่ยมชม** ไม่เก็บอะไร
- **โปรไฟล์** แยกบุ๊กมาร์ก ประวัติ การล็อกอิน การตั้งค่า พร้อมหน้าเลือกโปรไฟล์ตอนเปิด
- **การตั้งค่า** (ธีม สว่าง / มืด / มรกต, ภาษาไทย / English, หน้าเมื่อเปิดโปรแกรม, โฟลเดอร์ดาวน์โหลด,
  ซูมเริ่มต้น), **ล้างข้อมูลการท่องเว็บ**
- **เครื่องมือนักพัฒนา** (F12): Console ของหน้าเว็บ, รัน JavaScript; เซิร์ฟเวอร์ devtools ของ Servo
- ในหน้าเว็บ: รายการ `<select>`, เมนูคลิกขวา, `alert` / `confirm` / `prompt`, อัปโหลดไฟล์, รูปเมาส์ตาม CSS
- **เปิดไฟล์ `.md` เป็นหน้าอ่านสวยๆ** (CommonMark และตารางของ GFM, ตัวแปลงเขียนเอง)
- **คมชัดบนจอ 125–150%** (DPI ของแต่ละจอ), **อัปเดตตัวเอง** จาก GitHub Releases (ตรวจ SHA-256)

## ติดตั้ง (Windows)

ดาวน์โหลด `PhaiBrowser-<รุ่น>-setup.exe` จาก [Releases](https://github.com/kirati-ai/phai-browser/releases)
แล้วเปิด ติดตั้งให้ผู้ใช้คนเดียวใน `%LOCALAPPDATA%\Programs\Phai Browser` ไม่ต้องใช้สิทธิ์ผู้ดูแล
มีทางลัดใน Start menu และบนเดสก์ท็อป และเลือกเป็นเบราว์เซอร์หลักได้ใน Settings > Default apps

ข้อมูลของผู้ใช้อยู่ที่ `%USERPROFILE%\.local\share\phai-browser` (โปรไฟล์อื่นอยู่ใน `profiles\<ชื่อ>`)

## Build

ต้องมี Rust, LLVM (`C:\Program Files\LLVM`) และซอร์สของ Servo ที่ build แล้วในโฟลเดอร์ `servo/`
(ไม่อยู่ใน git: clone และ build ตามคู่มือของ Servo ก่อน ครั้งแรกใช้เวลาราว 40 นาที)

```powershell
.\tools\build.ps1
```

หรือเปิดโปรเจกต์ใน **Phai Studio** แล้วกด Build: ค่าที่ใช้ build อยู่ใน `Cargo.toml`
(`[workspace.metadata.phai.build]`) ตรงกับ `tools/build.ps1` ทุกค่า จึงใช้ของที่ Servo build ไว้แล้วซ้ำได้
(build หลังแก้โค้ดใช้เวลาไม่ถึงนาที) **อย่ารัน cargo จากในโฟลเดอร์ `servo/`** เพราะ
`.cargo/config.toml` ของ Servo ตั้งค่าต่างไป ทำให้ต้อง build Servo ใหม่ทั้งหมด

ตัวติดตั้ง:

```powershell
cargo run --release -p phai-browser --example make_installer
```

ได้ `dist/PhaiBrowser-<รุ่น>-setup.exe` (ราว 99 MB รวม Servo, ANGLE, GStreamer และ Visual C++ runtime)

## ทดสอบโดยไม่เปิดหน้าต่าง

```powershell
phai-browser --window out.png <URL> <วินาที> [--tab URL] [--click X,Y] [--rclick X,Y] [--type คำ] [--key enter|escape|f12|ctrl+f|ctrl+shift+s|end]
```

วาดหน้าต่างทั้งหมดเป็นภาพหลังทำแต่ละขั้นตามลำดับ ตัวแปรที่ช่วยทดสอบ:
- `PHAI_BROWSER_HOME=<โฟลเดอร์>` ใช้โฟลเดอร์แยก ไม่แตะข้อมูลจริงของผู้ใช้
- `PHAI_SCALE=1.5` วาดแบบจอ 150%
- `PHAI_NO_UPDATE=1` ไม่ตรวจหารุ่นใหม่

```powershell
cargo test --release -p phai-browser
```

## โครงสร้าง

| ที่ | คืออะไร |
|---|---|
| `crates/phai-browser/src/browser.phf` | หน้าต่าง (ฟอร์มของ Phai Studio): แท็บ, แถบเครื่องมือ, เมนู ⋮ |
| `browser_ui.rs` | Phai Studio เขียนจาก `browser.phf` ห้ามแก้ด้วยมือ (`phai-studio --gen`) |
| `browser.rs` | สิ่งที่ปุ่ม เมนู และคีย์ลัดทำ |
| `page.rs` | Servo: แท็บ, การวาดหน้าเว็บ, สิ่งที่หน้าเว็บขอให้แสดง |
| `places.rs` | ประวัติ, ที่คั่นหน้า, การตั้งค่า, โปรไฟล์, หน้าของเบราว์เซอร์เอง |
| `passwords.rs`, `download.rs` | รหัสผ่าน (DPAPI), ดาวน์โหลด |
| `docs/design.md` | หน้าตาและพฤติกรรมของหน้าต่าง (อ่านก่อนแก้) |
| `docs/sites.md` | เว็บไทยที่ทดลองเปิด |
| `HANDOFF.md` | ทำอะไรไปแล้ว และทำอะไรต่อ |

ส่วนที่ใช้ร่วมกับโปรแกรมอื่นของไผ่อยู่ใน [phai-studio](https://github.com/kirati-ai/phai-studio)
(`phai-surface`: ฟอร์ม เมนู กล่องข้อความ ธีม แถบแท็บ) และ phai-os (`phai-app`: หน้าต่างบน Windows และ Phai Desktop)

## สัญญาอนุญาต

Phai Browser: **MIT** · Servo: **MPL 2.0** (ใช้เป็น dependency ไม่ได้คัดลอกโค้ดเข้ามา) ·
GStreamer ที่แนบไปกับตัวติดตั้ง: LGPL

Monrak Net · ไผ่ (Phai)
