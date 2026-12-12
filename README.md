<p align="center">
  <img src="assets/phai-browser-logo.svg" width="128" height="128" alt="เบราว์เซอร์ไผ่ · Phai Browser">
</p>

<h1 align="center">เบราว์เซอร์ไผ่ · Phai Browser</h1>

<p align="center">
  เว็บเบราว์เซอร์ภาษาไทยก่อน เขียนด้วย Rust บนเครื่องยนต์ Servo<br>
  ใช้ฟรีแบบวิทยาทาน: ใช้ได้ เรียนรู้ได้ ต่อยอดได้
</p>

<p align="center">
  <a href="https://github.com/kirati-ai/phai-browser/releases/latest"><b>ดาวน์โหลดสำหรับ Windows</b></a> ·
  <a href="#ทำอะไรได้">ทำอะไรได้</a> ·
  <a href="#ความปลอดภัย">ความปลอดภัย</a> ·
  <a href="#มาตรฐานเว็บ-วัดเทียบกับ-chrome">วัดเทียบกับ Chrome</a> ·
  <a href="#build-เอง">Build เอง</a> ·
  <a href="#english">English</a>
</p>

<p align="center">
  <img src="docs/images/newtab.png" width="820" alt="หน้าแท็บใหม่ของ Phai Browser">
</p>

---

## Phai Browser คืออะไร

**Phai Browser** เป็นเว็บเบราว์เซอร์ของ **ไผ่ (Phai)** ซึ่งตั้งใจทำให้ใช้งานได้จริงในเครื่องของเราเอง
ไม่ต้องพึ่งบริการของใคร และพร้อมให้ใช้ในวันที่คนต้องการทางเลือก

- **ส่วนหน้าต่าง (shell)** เป็นของไผ่เอง: เขียนด้วย Rust ออกแบบด้วย **[Phai Studio](https://github.com/kirati-ai/phai-studio)**
  ทุกหน้าจอ ปุ่ม และเมนูมาจากฟอร์มของ Studio (`browser.phf`) และวาดด้วย crate ของ Studio
  หน้าของเบราว์เซอร์เอง (แท็บใหม่ การตั้งค่า ประวัติ ที่คั่นหน้า ดาวน์โหลด หน้าเตือน) เป็นไฟล์หน้าใน
  [`crates/phai-browser/pages/`](crates/phai-browser/pages) ที่ Studio เปิดแก้ได้ ใช้สีตามธีมของหน้าต่างและไอคอนชุดของไผ่
- **เครื่องยนต์** คือ **[Servo](https://servo.org)** (Rust, MPL 2.0) ทั้ง HTML, CSS, layout และ WebRender
  ส่วน JavaScript ใช้ **SpiderMonkey** (เครื่องยนต์ของ Firefox)
  ไผ่แก้ Servo เพิ่มไปแล้ว 40 เรื่อง แก้ Stylo 9 เรื่อง และแก้ WebRender 2 เรื่อง ทุกเรื่องเก็บเป็น patch ไว้ใน [`patches/`](patches)
  เพื่อเสนอคืนให้ Servo
- **ภาษาไทยก่อน**: เมนู ข้อความ คำเตือน และคำขออนุญาตเป็นภาษาไทยทั้งหมด (สลับเป็นอังกฤษได้)
  ตัดคำไทยถูกต้อง ใช้ตัวเลขไทยและ `@counter-style` ได้
- **ข้อมูลอยู่ในเครื่อง**: ไม่มีบัญชีออนไลน์และไม่ส่งข้อมูลกลับไปที่ใคร รายชื่อเว็บอันตรายก็ตรวจในเครื่อง
  ไม่ต้องส่งที่อยู่เว็บที่เปิดไปให้ใครตรวจ

> **สถานะ: 0.1.2 รุ่นให้ลองใช้** เปิดเว็บส่วนใหญ่ได้จริง แต่การจัดหน้าด้วย CSS บางส่วนยังตามหลัง Chrome
> (รายละเอียดอยู่ในหัวข้อ [ที่ยังไม่มี](#ที่ยังไม่มีหรือยังไม่ดี))

### ใหม่ในโค้ดล่าสุด (หลัง 0.1.2 จะออกในรุ่นถัดไป)

- **ดู YouTube ได้**: ไผ่เขียน **Media Source Extensions** ให้ Servo เอง (Servo ยังไม่มี) ทั้ง WebM และ MP4 แบบแบ่งท่อน
  เล่น เลื่อน เปลี่ยนความละเอียด 480p ถึง 720p60 มีเสียงและคำบรรยาย ใช้ได้ใน worker ด้วย
  ([`docs/mse.md`](docs/mse.md)) ชุดทดสอบ WPT media-source ผ่าน 397 จาก 508 ข้อย่อย
- **ติดตั้งเว็บเป็นแอป** (PWA) ได้ทุกระบบ ([`docs/webapps.md`](docs/webapps.md)): ปุ่มติดตั้งในช่องที่อยู่
  แอปมีหน้าต่างของตัวเองที่แถบบนเป็นสีของแอป มีรายการใน Start menu และ Settings > Apps บน Windows
  และไฟล์ `.desktop` บน Linux และ Phai OS ถอนได้จาก "แอปของฉัน" ปุ่มติดตั้งที่เว็บทำเอง (`beforeinstallprompt`)
  และ `@media (display-mode: standalone)` ก็ใช้ได้เหมือนใน Chrome
- **ที่คั่นหน้าแบบมีโฟลเดอร์** เหมือน Chrome: ลากเรียงบนแถบได้ แถบเลื่อนออกมาเมื่อใช้ช่องที่อยู่
- **จอสัมผัส**: ใช้สองนิ้วซูมหน้า ปัด และกดค้างได้, ปุ่มข้างของเมาส์, Ctrl+Tab, Ctrl+1-9, Ctrl+Shift+T, Ctrl+D
- ไอคอนของเว็บในช่องที่อยู่, ลากไฟล์จาก File Explorer มาเปิด, ความคืบหน้าของดาวน์โหลดบนปุ่มในแถบงาน, ย้อนการพิมพ์ในช่องที่อยู่
- ภาษาไทย: สระอำท้ายบรรทัดไม่ถูกแยก

## ดาวน์โหลดและติดตั้ง

| | |
|---|---|
| **รุ่นล่าสุด** | [0.1.2](https://github.com/kirati-ai/phai-browser/releases/tag/v0.1.2) (10 ธันวาคม 2026) |
| **ไฟล์** | `PhaiBrowser-0.1.2-setup.exe` ขนาด 106 MB |
| **ใช้กับ** | Windows 10 และ 11 แบบ 64 บิต (Phai OS จะตามมา) |
| **ติดตั้งที่** | `%LOCALAPPDATA%\Programs\Phai Browser` สำหรับผู้ใช้คนเดียว **ไม่ต้องใช้สิทธิ์ผู้ดูแลระบบ** ใช้พื้นที่ประมาณ 290 MB |
| **ได้อะไรบ้าง** | ทางลัดใน Start menu และบนเดสก์ท็อป รายการใน Apps ของ Windows พร้อมตัวถอนการติดตั้ง และตั้งเป็นเบราว์เซอร์หลักได้ใน Settings > Default apps |

1. ดาวน์โหลด `PhaiBrowser-0.1.2-setup.exe` จาก [Releases](https://github.com/kirati-ai/phai-browser/releases/latest)
2. เปิดไฟล์ ถ้า Windows SmartScreen เตือน (ตัวติดตั้งยังไม่ได้ลงลายเซ็นของ Windows) ให้กด **ข้อมูลเพิ่มเติม**
   แล้วกด **เรียกใช้ต่อไป**
3. ตัวติดตั้งจะถามว่าจะให้ Phai Browser เปิดไฟล์ชนิดไหนบ้าง (`.md`, `.svg`, `.txt`, `.json`, `.xml` และไฟล์ภาพ) แต่ละชนิดมีช่องให้เลือกเอง

**อัปเดต:** Phai Browser ตรวจหารุ่นใหม่จาก Releases เองแบบเงียบๆ ถ้ามีรุ่นใหม่ ปุ่ม ⋮ จะสว่างขึ้น
และจะติดตั้งเฉพาะตัวติดตั้งที่มีลายเซ็น ed25519 ของผู้สร้างกำกับมาเท่านั้น

**ข้อมูลของผู้ใช้** อยู่ที่ `%USERPROFILE%\.local\share\phai-browser` โปรไฟล์อื่นอยู่ใน `profiles\<ชื่อ>`

## หน้าตา

ใช้ Chrome เป็นต้นแบบ: ตัวหนังสือเล็ก กระชับ สะอาด แท็บอยู่บนสุด ไม่มีแถบชื่อหน้าต่าง
(กฎของหน้าตาเขียนไว้ใน [`docs/design.md`](docs/design.md))

<table>
  <tr>
    <td width="50%"><img src="docs/images/menu.png" alt="เมนู ⋮"><br><sub><b>เมนู ⋮</b> ภาษาไทย พร้อมปุ่มลัด ซูม ธีม และภาษา</sub></td>
    <td width="50%"><img src="docs/images/settings.png" alt="การตั้งค่า"><br><sub><b>การตั้งค่า</b> เปิดในแท็บ ค้นหาการตั้งค่าได้</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/theme-dark.png" alt="ธีมมืด"><br><sub><b>ธีมมืด</b></sub></td>
    <td><img src="docs/images/theme-emerald.png" alt="ธีมมรกต"><br><sub><b>ธีมมรกต</b> สีของไผ่</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/phai-erp.png" alt="Phai ERP ใน Phai Browser"><br><sub><b>Phai ERP</b> เปิดใน Phai Browser</sub></td>
    <td><img src="docs/images/monrak-net.png" alt="monrak.net ใน Phai Browser"><br><sub><b>monrak.net</b> เปิดใน Phai Browser</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/about.png" alt="เกี่ยวกับ Phai Browser"><br><sub><b>เกี่ยวกับ Phai Browser</b> รุ่น ตรวจอัปเดต และตัวเลขจริงในเครื่อง</sub></td>
    <td><img src="docs/images/about-family.png" alt="ตระกูลไผ่ในหน้าเกี่ยวกับ"><br><sub><b>ตระกูลไผ่</b> ในหน้าเกี่ยวกับ</sub></td>
  </tr>
</table>

## ทำอะไรได้

### แท็บและหน้าต่าง
- **แท็บ** แบบ Chrome: แสดงไอคอนของเว็บ ปิดได้ด้วยปุ่มกลางของเมาส์ ลิงก์ `target=_blank` และ `window.open` จะเปิดเป็นแท็บใหม่
- **กลุ่มแท็บ** (คลิกขวาที่แท็บ): ตั้งชื่อ ใส่สี พับและกางกลุ่มได้
- **หน้าต่างใหม่**, **หน้าต่างส่วนตัว** (ไม่เก็บอะไรไว้เลย), **โหมดผู้เยี่ยมชม**
- **คมชัดบนจอ 125-150 %** (ปรับ DPI ตามแต่ละจอ) ใช้ **เต็มจอ** (F11) และ **ซูม** ได้

### ช่องที่อยู่และการค้นหา
- คลิกครั้งแรกจะเลือกข้อความทั้งหมด คัดลอกและวางได้ ที่อยู่ภาษาไทยแสดงเป็นตัวอักษรไทยที่อ่านออก
- **เครื่องมือค้นหาตั้งต้นคือไม่ใช้** (เลือกเองได้: DuckDuckGo, Google, Bing)
- ไอคอนในช่องที่อยู่บอกสถานะของหน้า: หน้า `http:` ที่ไม่ได้อยู่ในเครื่องนี้มีเครื่องหมายเตือน
  และมีไอคอนกุญแจเมื่อเว็บนั้นได้รับอนุญาตบางอย่าง

### ที่คั่นหน้า ประวัติ ดาวน์โหลด
- **ที่คั่นหน้า** ☆ และ **แถบที่คั่นหน้า** (Ctrl+Shift+B) **นำเข้าที่คั่นหน้าจาก Chrome** ได้ทุกโปรไฟล์ในเครื่อง
- **หน้าแท็บใหม่** มีช่องค้นหาและทางลัด (เพิ่ม แก้ และลบเองได้)
- **ประวัติ** (Ctrl+H), **ดาวน์โหลด** (Ctrl+J) ลงโฟลเดอร์ ดาวน์โหลด หรือโฟลเดอร์ที่เลือก

### อ่าน พิมพ์ บันทึก
- **ค้นหาในหน้า** (Ctrl+F, F3) ไฮไลต์ทุกจุดที่เจอ และบอกตำแหน่ง เช่น "2/4"
- **พิมพ์** (Ctrl+P) ทั้งหน้า เลือกหน้าที่จะพิมพ์ได้ และพิมพ์เป็น PDF ได้
- **บันทึกหน้าเป็นรูปภาพ** (Ctrl+Shift+S) ได้ทั้งหน้าในภาพเดียว
- **เปิดไฟล์ Markdown (`.md`) เป็นหน้าอ่านที่สวยงาม** (CommonMark และตารางแบบ GFM ตัวแปลงเขียนเอง)

### รหัสผ่าน โปรไฟล์ การตั้งค่า
- **รหัสผ่าน**: ถามว่าจะบันทึกไหมตอนล็อกอิน เข้ารหัสด้วย Windows DPAPI และกรอกให้เองในครั้งถัดไป
- **ล็อกอินค้างไว้** แม้ปิดแล้วเปิดโปรแกรมใหม่
- **โปรไฟล์** แยกที่คั่นหน้า ประวัติ การล็อกอิน และการตั้งค่า มีหน้าให้เลือกโปรไฟล์ตอนเปิดโปรแกรม
- **ธีม** สว่าง มืด มรกต **ภาษา** ไทยและ English, หน้าที่เปิดเมื่อเริ่มโปรแกรม, ซูมเริ่มต้น, **ล้างข้อมูลการท่องเว็บ**

### ในหน้าเว็บ
- รายการ `<select>` เปิดเป็นเมนูตรงจุดนั้น, เมนูคลิกขวาภาษาไทย, `alert` / `confirm` / `prompt` เป็นกล่องข้อความของ Studio
- อัปโหลดไฟล์ผ่านหน้าต่างเปิดไฟล์ของ Windows, รูปเมาส์เปลี่ยนตาม CSS, เลื่อนหน้าได้ลื่นด้วยล้อเมาส์
- **เสียงและวิดีโอ** ผ่าน GStreamer รวมถึงวิดีโอแบบสตรีม (Media Source Extensions) เช่น YouTube
- **ติดตั้งเว็บเป็นแอป** (⋮ > ติดตั้งเว็บนี้เป็นแอป, หรือปุ่มในช่องที่อยู่) และเปิดดูได้ที่ ⋮ > แอปของฉัน
- **เครื่องมือนักพัฒนา** (F12): Console ของหน้า และรัน JavaScript ได้ ส่วนเซิร์ฟเวอร์ devtools ของ Servo ใช้กับ DevTools ของ Firefox ได้

### ปุ่มลัด

| ปุ่ม | ทำอะไร | ปุ่ม | ทำอะไร |
|---|---|---|---|
| Ctrl+T | แท็บใหม่ | Ctrl+F, F3 | ค้นหาในหน้า |
| Ctrl+N | หน้าต่างใหม่ | Ctrl+P | พิมพ์ |
| Ctrl+Shift+N | หน้าต่างส่วนตัวใหม่ | Ctrl+S | บันทึกหน้านี้ |
| Ctrl+H | ประวัติ | Ctrl+Shift+S | บันทึกหน้าเป็นรูปภาพ |
| Ctrl+J | ดาวน์โหลด | F11 | เต็มจอ |
| Ctrl+Shift+O | ที่คั่นหน้า | F12 | เครื่องมือนักพัฒนา |
| Ctrl+Shift+B | แถบที่คั่นหน้า | Ctrl+C / X / V | คัดลอก ตัด วาง |

## ความปลอดภัย

วางแผนไว้ตั้งแต่ต้น ([`docs/security.md`](docs/security.md)) และทำครบทั้ง 7 ขั้นตามลำดับแล้ว:

| ขั้น | อะไร |
|---|---|
| **ส1** | **แยกโปรเซสตามเว็บไซต์**: ถ้าเว็บหนึ่งล่ม แท็บนั้นจะขึ้นหน้า "หน้านี้หยุดทำงาน" เป็นภาษาไทย โดยไม่ลากเว็บอื่นล่มไปด้วย มีการจำกัดจำนวนโปรเซสตามหน่วยความจำของเครื่อง |
| **ส2** | **Sandbox บน Linux และ Phai OS** ด้วย Landlock และ namespaces (crate `phai-box` ของ Phai OS) |
| **ส3** | **Sandbox บน Windows**: แต่ละเว็บไซต์ทำงานใน **AppContainer** และ job object ของตัวเอง แตะไฟล์ของผู้ใช้ไม่ได้ |
| **ส4** | **Cross-origin isolation**: เปิด `SharedArrayBuffer` ให้เฉพาะหน้าที่ประกาศ COOP และ COEP เหมือน Chrome และ Firefox |
| **ส5** | **แยกเว็บไซต์อย่างเข้มงวด**: โปรเซสที่เคยแสดงเว็บ A จะไม่แสดงเว็บ B มี Opaque Response Blocking และโปรเซสหลักตรวจทุกคำขอ |
| **ส6** | **สิ่งที่หน้าเว็บเข้าถึงได้**: เปิดไฟล์ได้ผ่านหน้าต่างของเบราว์เซอร์เท่านั้น อ่านและเขียนคลิปบอร์ดได้เฉพาะตอนที่ผู้ใช้สั่ง กล้อง ไมโครโฟน ตำแหน่ง และการแจ้งเตือนต้อง**ขออนุญาตเป็นภาษาไทย** จำไว้แยกตามเว็บ และถอนสิทธิ์ได้ในการตั้งค่า |
| **ส7** | **อัปเดตต้องมีลายเซ็น** ed25519 ของผู้สร้าง, ฟอร์มที่ส่งผ่าน `http:` จะถูกพักไว้ให้ผู้ใช้ยืนยันก่อน, **รายชื่อเว็บอันตราย** (Phishing.Database, 387,654 เว็บ) ดาวน์โหลดวันละครั้งและตรวจในเครื่อง, และทดสอบตัวอ่านข้อมูลของเบราว์เซอร์ด้วย fuzzing 9 ชุด |

## มาตรฐานเว็บ วัดเทียบกับ Chrome

ทุกตัวเลขวัดในเครื่องเดียวกัน กับชุดทดสอบเดียวกัน และใช้เกณฑ์ตัดสินเดียวกัน (Chrome 158 รันแบบ headless)
ผลทั้งหมดและสาเหตุของทุกข้อที่ยังไม่ผ่านอยู่ใน [`docs/conformance.md`](docs/conformance.md)

**JavaScript ([Test262](https://github.com/tc39/test262), 103,400 รายการ, 10 ธันวาคม 2026)**

| | ผ่าน | % |
|---|---:|---:|
| **Phai Browser 0.1.1** | **101,997** | **98.64 %** |
| Chrome 158 | 101,694 | 98.35 % |

- มี 645 รายการที่ไผ่ผ่านแต่ Chrome ไม่ผ่าน และมี 342 รายการที่ Chrome ผ่านแต่ไผ่ไม่ผ่าน
  ทั้ง 342 รายการอยู่ในตัว SpiderMonkey (ความสามารถที่รุ่น 153 ยังไม่มี และค่าที่ `eval` ส่งกลับมาในบางกรณี)
- `Atomics.waitAsync` ผ่าน 202/202 (Chrome ผ่าน 102/202) ส่วน `document.all` ผ่าน WPT 41/41

**CSS ([Web Platform Tests](https://web-platform-tests.org), 5 ธันวาคม 2026)**
- CSS ที่เป็นมาตรฐานปี 2026 (CSS Snapshot 2026): ผ่าน 74.2 %
- ส่วนที่ทำได้ดี: CSS 2.2 ผ่าน 91.7 %, ตัวแปร 96 %, nesting 94 %, ตาราง 86 %, สี 86 %, flexbox 81 %
- ส่วนที่ไผ่เพิ่มเองตั้งแต่วันนั้น: ตัวนับและ `@counter-style`, Containment (35 % เป็น 66.5 %),
  การเขียนแนวตั้งและ orthogonal flows, หลายคอลัมน์และการตัดหน้า, `text-combine-upright`, scrollbar
- ที่ยังต้องทำต่อ: grid, writing-modes, overflow, multicol, scroll-snap, shapes

## ที่ยังไม่มีหรือยังไม่ดี

- การจัดหน้าด้วย CSS บางส่วนยังตามหลัง Chrome (ตามรายการข้างบน) บางหน้าจึงอาจเพี้ยนไปจากที่เห็นใน Chrome
- ยังไม่มีการแปลหน้าเว็บ (รอ Phai AI ซึ่งจะทำงานในเครื่อง)
- ตัวติดตั้งยังไม่ได้ลงลายเซ็นของ Windows (Authenticode) ตอนติดตั้ง SmartScreen จึงอาจขึ้นเตือน
- ถ้าปิดหน้าต่างตอนที่หน้าเว็บใหญ่ยังโหลดไม่เสร็จ อาจใช้เวลาปิดประมาณ 3 วินาที
- ยังมีเฉพาะบน Windows ส่วนรุ่นสำหรับ Phai Desktop (Alpine, Wayland) อยู่ในแผน

## แผน

| | |
|---|---|
| **บ1** | เปลือกของไผ่บน Servo เปิด Phai ERP และคู่มือได้ และเปิดเว็บไทยในรายการ ([`docs/sites.md`](docs/sites.md)) ได้อย่างน้อยครึ่งหนึ่ง: **ทำได้แล้วตั้งแต่ 0.1.1** |
| **บ2** | ภาษาไทยในตัวเครื่องยนต์ (`phai-font` ของ Phai OS): ตำแหน่ง caret และการตัดคำไทย แล้วเสนอคืนให้ Servo |
| **บ3-บ4** | ค่อยๆ เปลี่ยนเป็นส่วนของไผ่เองทีละชิ้น (แผนของ phai-os ใน `docs/blueprint.md` ข้อ 2.8) |

และใช้เป็น **Phai Web Runtime** ให้คอนโทรลเว็บของ Phai Studio ใช้ด้วย (`crates/phai-web-runtime`)

## Build เอง

ต้องมี Rust (ตาม `rust-toolchain.toml`), LLVM (`C:\Program Files\LLVM`) และซอร์สของ Servo ที่ build แล้วในโฟลเดอร์ `servo/`
(ไม่ได้อยู่ใน git: ให้ clone และ build ตามคู่มือของ Servo ก่อน แล้วใส่ patch ใน `patches/servo` ตามลำดับ ครั้งแรกใช้เวลาประมาณ 40 นาที)

```powershell
.\tools\build.ps1
```

หรือเปิดโปรเจกต์ใน **Phai Studio** แล้วกด Build ค่าที่ใช้ build อยู่ใน `Cargo.toml`
(`[workspace.metadata.phai.build]`) และตรงกับ `tools/build.ps1` ทุกค่า จึงใช้ของที่ Servo build ไว้แล้วซ้ำได้
หลังแก้โค้ด build ใหม่ใช้เวลาไม่ถึงนาที **อย่ารัน cargo จากในโฟลเดอร์ `servo/`** เพราะ
`.cargo/config.toml` ของ Servo ตั้งค่าไว้ต่างกัน จะทำให้ต้อง build Servo ใหม่ทั้งหมด

สร้างตัวติดตั้ง (ต้อง build `phai-setup` ใน phai-studio ก่อน):

```powershell
cargo run --release -p phai-browser --example make_installer
```

จะได้ `dist/PhaiBrowser-<รุ่น>-setup.exe` และ `dist/PhaiBrowser-<รุ่น>-THIRD-PARTY-NOTICES.txt`
ตัวติดตั้งรวม Servo, ANGLE, GStreamer (ไลบรารี 50 ตัว และ plugin 36 ตัว) และ Visual C++ runtime ไว้ครบ
ส่วนไฟล์สัญญาอนุญาตสร้างจากไฟล์ที่แพ็กเข้าไปจริง ถ้าส่วนไหนหาสัญญาอนุญาตไม่เจอ การสร้างตัวติดตั้งจะหยุด

## ทดสอบ

```powershell
cargo test --release -p phai-browser
```

**ทดสอบโดยไม่เปิดหน้าต่าง**: วาดทั้งหน้าต่างเป็นรูป หลังทำแต่ละขั้นตามลำดับ

```powershell
phai-browser --window out.png <URL> <วินาที> [--tab URL] [--click X,Y] [--rclick X,Y] [--type คำ] [--key enter|escape|tab|f12|ctrl+t|ctrl+f|ctrl+shift+s|end]
```

| คำสั่ง | ทำอะไร |
|---|---|
| `--test262 SUITE OUT.jsonl` | รัน Test262 ทั้งชุด |
| `--test262-chrome SUITE OUT.jsonl` | รัน Test262 ชุดเดียวกันใน Chrome ที่ติดตั้งในเครื่อง (ผ่าน DevTools protocol) |
| `--wpt ROOT OUT.jsonl css/ 4` | รัน Web Platform Tests แบบ 4 โปรเซส |
| `--wpt-chrome ROOT OURS.jsonl OUT.jsonl 2` | รันใน Chrome เฉพาะข้อที่ไผ่ไม่ผ่าน |
| `--fuzz all [--minutes M]` | fuzzing ตัวอ่านข้อมูลของเบราว์เซอร์ 9 ชุด |
| `--picture URL OUT.ppm W H S` | วาดเฉพาะหน้าเว็บเป็นรูป (PPM) |
| `--bench` | จับเวลาการวาดหน้าต่าง |
| `--profile NAME`, `--private` | เปิดด้วยโปรไฟล์ที่ระบุ หรือเปิดหน้าต่างส่วนตัว |

ตัวแปรที่ช่วยทดสอบ:
- `PHAI_BROWSER_HOME=<โฟลเดอร์>`: ใช้โฟลเดอร์แยก จะได้ไม่แตะข้อมูลจริงของผู้ใช้
- `PHAI_NO_UPDATE=1`: ไม่ตรวจหารุ่นใหม่
- `PHAI_SCALE=1.5`: วาดแบบจอ 150 %
- `PHAI_ONE_PROCESS=1`: รันทุกอย่างในโปรเซสเดียว
- `PHAI_NO_BOX=1`: ไม่ใช้ sandbox (เช่น เวลาจะ attach debugger)

ชุดทดสอบเพิ่มเติมของไผ่เองอยู่ใน [`tests/test262-host`](tests/test262-host) (เป็นรูปแบบเดียวกับ Test262)
และ [`tests/site_isolation.rs`](crates/phai-browser/tests)

## โครงสร้าง

| ที่ | คืออะไร |
|---|---|
| `crates/phai-browser/src/browser.phf` | หน้าต่าง (ฟอร์มของ Phai Studio): แท็บ แถบเครื่องมือ เมนู ⋮ แถบค้นหา |
| `browser_ui.rs` | Phai Studio เขียนไฟล์นี้จาก `browser.phf` **ห้ามแก้ด้วยมือ** (`phai-studio --gen`) |
| `browser.rs` | สิ่งที่ปุ่ม เมนู และปุ่มลัดทำ รวมถึงการอัปเดต |
| `page.rs` | Servo: แท็บ การวาดหน้าเว็บ และสิ่งที่หน้าเว็บขอให้แสดง |
| `places.rs` | ประวัติ ที่คั่นหน้า การตั้งค่า โปรไฟล์ และหน้าของเบราว์เซอร์เอง |
| `processes.rs` | โปรเซสของแต่ละเว็บไซต์และ sandbox |
| `permissions.rs` | การขออนุญาตแยกตามเว็บไซต์ |
| `safelist.rs` | รายชื่อเว็บอันตราย |
| `passwords.rs`, `download.rs` | รหัสผ่าน (DPAPI) และดาวน์โหลด |
| `markdown.rs` | หน้าอ่านไฟล์ `.md` |
| `webapps.rs`, `app.phf` | ติดตั้งเว็บเป็นแอป และหน้าต่างของแอป |
| `conformance.rs`, `wpt.rs`, `chrome.rs`, `fuzz.rs` | ตัวรัน Test262, WPT, การเทียบกับ Chrome และ fuzzing |
| `crates/phai-webapp` | อ่านและตรวจ Web App Manifest ของ W3C |
| `crates/phai-media-source` | Media Source Extensions: อ่าน WebM และ MP4 แบบแบ่งท่อน ส่งให้ GStreamer |
| `crates/phai-web-runtime` | Phai Web Runtime สำหรับคอนโทรลเว็บของ Phai Studio |
| `crates/phai-css-style` | Stylo ของไผ่ (เครื่องยนต์ CSS ของ Servo และ Mozilla ใช้สัญญา MPL 2.0) |
| `patches/` | สิ่งที่ไผ่แก้ใน Servo, Stylo และ WebRender (README ในแต่ละโฟลเดอร์บอกว่าแก้อะไร และวัดผลได้เท่าไร) |
| `docs/` | `design.md` (หน้าตา), `security.md` (ความปลอดภัย), `conformance.md` (ผลวัด), `sites.md` (เว็บไทยที่ลองเปิด), `mse.md` (วิดีโอแบบสตรีม), `webapps.md` (เว็บเป็นแอป), `releases/` |
| `HANDOFF.md` | ทำอะไรไปแล้ว และจะทำอะไรต่อ |

ส่วนที่ใช้ร่วมกับโปรแกรมอื่นของไผ่อยู่ใน [phai-studio](https://github.com/kirati-ai/phai-studio)
(`phai-surface` ฟอร์ม เมนู กล่องข้อความ ธีม และแถบแท็บ, `phai-update`, `phai-icon`)
และ [phai-os](https://github.com/kirati-ai/phai-os) (`phai-app` หน้าต่างบน Windows และ Phai Desktop, `phai-box` sandbox, `phai-fuzz`)

## สัญญาอนุญาต

- **Phai Browser: MIT** (Monrak Net)
- **Servo, Stylo (`crates/phai-css-style`), WebRender, SpiderMonkey: MPL 2.0** ใช้เป็น dependency
  ส่วนที่ไผ่แก้อยู่ใน `patches/` และใช้ MPL 2.0 เหมือนไฟล์ต้นฉบับ
- **GStreamer และ FFmpeg** ที่แนบไปกับตัวติดตั้ง: LGPL ใช้ตัวที่ build มาโดยไม่ได้แก้ไข และไม่มีส่วนที่เป็น GPL
- รายการทั้งหมด (รวม crate ของ Rust อีก 634 ตัว) อยู่ใน `THIRD-PARTY-NOTICES.txt` ที่ติดตั้งไปพร้อมโปรแกรม

---

## English

**Phai Browser** is the web browser of **Phai**, Thai first, given freely to use, learn from and build on.
Its shell is Rust, designed in [Phai Studio](https://github.com/kirati-ai/phai-studio); its engine is
[Servo](https://servo.org) with SpiderMonkey, plus Phai's own changes (40 to Servo, 9 to Stylo, 2 to
WebRender, kept in [`patches/`](patches) to offer back). Everything stays on your machine: no
account, no telemetry, the dangerous-site list checked locally.

- **Download:** [0.1.2](https://github.com/kirati-ai/phai-browser/releases/latest), Windows 10/11
  64-bit, 106 MB, installs per user without an administrator. A preview: most of the web works,
  and some CSS layout is still behind Chrome.
- **Has:** Chrome-like tabs and tab groups, bookmarks and their bar (imported from Chrome), history,
  downloads, find, print and PDF, save as picture, passwords (DPAPI), profiles, private windows,
  themes (light, dark, emerald), Thai and English, Markdown reading, sound and video, F12 console,
  signed updates.
- **New since 0.1.2** (in the code, coming in the next release): YouTube plays, through Media Source
  Extensions written for Servo (WebM and fragmented MP4, workers too; WPT media-source 397 of 508);
  sites installed as apps on every system ([`docs/webapps.md`](docs/webapps.md): the app's own window,
  Start menu and Settings > Apps on Windows, `.desktop` on Linux, `beforeinstallprompt`,
  `display-mode`); bookmark folders; touch screens; Thai sara am kept whole at a line's end.
- **Security** ([`docs/security.md`](docs/security.md), all seven steps done): a process per site,
  each in a Windows AppContainer; strict site isolation with ORB; cross-origin isolation before
  `SharedArrayBuffer`; files, clipboard and devices only by the person's act or permission; signed
  updates, held `http:` forms, a daily dangerous-site list, fuzzing.
- **Measured against Chrome 158** on one machine with one runner: Test262 **101,997 / 103,400
  (98.64 %)** against Chrome's 101,694; CSS Snapshot 2026 74.2 % (as of 2026-12-05). Details and
  every remaining failure by cause: [`docs/conformance.md`](docs/conformance.md).
- **Build:** `.\tools\build.ps1` with Servo built in `servo/`; never run cargo inside `servo/`.
  Installer: `cargo run --release -p phai-browser --example make_installer`.
- **Licence:** MIT; Servo, Stylo, WebRender and SpiderMonkey MPL 2.0; GStreamer and FFmpeg LGPL,
  unmodified; full notices installed as `THIRD-PARTY-NOTICES.txt`.

<p align="center"><sub>Monrak Net · ไผ่ (Phai)</sub></p>
