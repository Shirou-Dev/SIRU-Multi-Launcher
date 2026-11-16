<div align="center">
  <img src="src-tauri/icons/128x128.png" width="120" alt="SIRU Multi-Launcher">
  <h1>SIRU Multi-Launcher</h1>
  <p><strong>Launcher สำหรับ FiveM และ RedM</strong><br>
  จัดการเซิร์ฟเวอร์ เช็คสถานะ เปิดเกม และล้างแคช — ครบในที่เดียว</p>

  <p>
    <a href="https://github.com/Shirou-Dev/SIRU-Multi-Launcher/releases/latest">
      <img src="https://img.shields.io/github/v/release/Shirou-Dev/SIRU-Multi-Launcher?label=version&color=16a34a" alt="version">
    </a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?logo=windows" alt="Windows">
    <img src="https://img.shields.io/badge/Tauri-2-24C8D8?logo=tauri" alt="Tauri 2">
    <img src="https://img.shields.io/badge/UI-Thai%20%2F%20English-7c3aed" alt="Thai / English">
  </p>

  <p>
    <a href="https://github.com/Shirou-Dev/SIRU-Multi-Launcher/releases/latest"><strong>⬇️ ดาวน์โหลดเวอร์ชันล่าสุด</strong></a>
    &nbsp;·&nbsp;
    <a href="https://github.com/Shirou-Dev/SIRU-Multi-Launcher/issues">แจ้งปัญหา</a>
    &nbsp;·&nbsp;
    <a href="DEVELOPMENT.md">สำหรับนักพัฒนา</a>
  </p>
</div>

---

## SIRU Multi-Launcher คืออะไร?

SIRU Multi-Launcher เป็นโปรแกรมสำหรับเครื่อง Windows ที่ช่วยให้การเข้าเซิร์ฟเวอร์ **FiveM** และ **RedM** ง่ายขึ้น:

- เก็บรายชื่อเซิร์ฟเวอร์ที่ใช้บ่อย พร้อมแท็กและไอคอน
- ดูจำนวนผู้เล่น/สถานะเซิร์ฟเวอร์ก่อนเข้าเกม
- เปิดเกมพร้อมชื่อในเกมและ Game Build ที่เซิร์ฟเวอร์กำหนด
- ล้างแคช/Shader/Log และซ่อม UI ของเกมได้จากในโปรแกรม
- อัปเดตตัวเองอัตโนมัติ (เวอร์ชัน 3.0.0 ขึ้นไป)

> โปรแกรมนี้ **ไม่ได้ติดตั้ง FiveM/RedM ให้** — ต้องมีเกมติดตั้งอยู่ในเครื่องก่อน

---

## ดาวน์โหลดและติดตั้ง

1. ไปที่หน้า **[Releases](https://github.com/Shirou-Dev/SIRU-Multi-Launcher/releases/latest)**
2. ดาวน์โหลดไฟล์ที่แนะนำ:

| ไฟล์ | ใช้เมื่อ |
|---|---|
| **`SIRU-Multi-Launcher_<version>_x64-setup.exe`** | แนะนำ — ตัวติดตั้ง NSIS |
| `SIRU-Multi-Launcher_<version>_x64_en-US.msi` | ต้องการติดตั้งแบบ MSI / องค์กร |

3. เปิดไฟล์และติดตั้งตามขั้นตอน
4. เปิดโปรแกรมจาก Start Menu หรือ Desktop

### อัปเดตจากเวอร์ชันเก่า

- **เวอร์ชัน 2.0.7 หรือต่ำกว่า** ต้อง **ดาวน์โหลดและติดตั้งใหม่ manual** เพราะ signing key ของระบบอัปเดตเปลี่ยน — ไม่สามารถ auto-update ข้าม key ได้
- **เวอร์ชัน 3.0.0 ขึ้นไป** อัปเดตอัตโนมัติผ่าน GitHub Releases

### Windows SmartScreen

หาก Windows ขึ้นเตือน `Windows protected your PC` ให้กด:

```
More info → Run anyway
```

เนื่องจากแอปยังไม่มี commercial code-signing certificate (คนละส่วนกับ signature ของระบบอัปเดต)

---

## สิ่งที่ต้องมี

- Windows 10 หรือ Windows 11 (64-bit)
- WebView2 Runtime — Windows 11 มีมาแล้ว โดยทั่วไปตัวติดตั้งจะจัดการให้
- **Steam** และ **Discord** เปิดอยู่ (สำหรับปุ่มเล่นและแสดงโปรไฟล์)
- ติดตั้ง **FiveM** หรือ **RedM** ไว้แล้ว

---

## เริ่มใช้งาน 3 ขั้นตอน

1. เปิดโปรแกรม แล้วเลือก **FIVEM** หรือ **REDM**
2. กรอกชื่อเซิร์ฟเวอร์และไอพี แล้วกด **ADD**
   - รูปแบบ `ip:port` เช่น `127.0.0.1:30120`
   - ถ้าไม่ใส่ port ระบบจะใช้ `30120` ให้อัตโนมัติ
3. เลือกเซิร์ฟเวอร์ → กด **รีเฟรช** → กด **กดเล่น**

> ถ้าปุ่มเล่นขึ้นว่า `เปิด STEAM & DISCORD ก่อน` ให้เปิดทั้งสองโปรแกรมแล้วรอประมาณ 10–30 วินาที

---

## ฟีเจอร์

| ฟีเจอร์ | รายละเอียด |
|---|---|
| 🎮 FiveM / RedM | เลือกเกมได้ และจำเกมเริ่มต้นได้ |
| 📋 Saved Servers | บันทึกเซิร์ฟเวอร์ที่ใช้บ่อย พร้อมแท็กและไอคอน |
| 🖼️ Server Icon | รองรับไอคอนแบบเคลื่อนไหว GIF / APNG / WebP |
| 📊 Server Status | จำนวนผู้เล่น, max clients, Game Build, Pure Level |
| 🚀 Quick Launch | เปิดเกมพร้อมเชื่อมต่อเซิร์ฟเวอร์ทันที |
| 🧬 Player Name | ตั้งชื่อในเกมผ่าน nickOverride (เว้นว่างได้) |
| 🔒 Pure Level | ตรวจและล็อกจากค่าของเซิร์ฟเวอร์อัตโนมัติ |
| 🧩 CL2 | เปิด FiveM อีกหน้าต่าง (รองรับเฉพาะ FiveM) |
| 🧹 Smart Cleaner | ล้าง cache / server-cache / shader / log / crash |
| 🛠️ Repair UI | แก้ปัญหา UI เกมพังหรือกระเป๋าค้าง |
| ❌ Force Close | ปิดเกมที่ค้าง (FiveM / RedM / GTA V / RDR2) |
| 💾 Backup / Restore | สำรองและกู้คืนรายการเซิร์ฟเวอร์เป็นไฟล์ JSON |
| 🔄 Auto Update | อัปเดตอัตโนมัติสำหรับเวอร์ชัน 3.0.0 ขึ้นไป |
| 👤 Presence | แสดงสถานะ Steam / Discord และจำนวนผู้ใช้ออนไลน์ |

---

## วิธีใช้ฟีเจอร์หลัก

### ตั้งเกมเริ่มต้น
กดเครื่องหมาย ☆ ใต้การ์ดเกมบนหน้าเลือกเกม — ครั้งถัดไปโปรแกรมจะเปิดเกมนั้นให้ทันที

### แท็กเซิร์ฟเวอร์
เลือกแท็ก `Roleplay`, `Training` หรือ `SRP` ก่อนกด ADD/SAVE และใช้แท็บด้านบนรายการเพื่อกรอง

### Game Build และ Pure Level
ทั้งสองค่าถูกอ่านจากเซิร์ฟเวอร์โดยอัตโนมัติ ไม่ต้องพิมพ์เอง — ช่อง Game Build จะเป็น read-only

### Backup / Restore
เมนู **เปิดเมนู → Backup เซิร์ฟเวอร์** หรือ **Restore เซิร์ฟเวอร์**

### เครื่องมือแก้ปัญหา
กดไอคอนฟันเฟืองข้างปุ่มเล่น:

- **Shader** — ล้างไฟล์ shader ลดอาการกระตุก
- **Log / Crash** — ลบ log และ crash dump คืนพื้นที่
- **ซ่อมหน้าต่าง UI** — แก้ UI เกม/กระเป๋าค้าง
- **บังคับปิดเกม** — ปิดโปรเซสเกมที่ค้าง

> การล้างแคช/ซ่อม UI ต้อง **ปิดเกมก่อน** ทุกครั้ง

---

## แก้ปัญหาเบื้องต้น

| อาการ | วิธีแก้ |
|---|---|
| ปุ่มเล่นเป็นสีเทา / ขึ้น `เปิด STEAM & DISCORD ก่อน` | เปิด Steam และ Discord แล้วรอ 10–30 วินาที |
| ขึ้น `ออฟไลน์ / เซิร์ฟเวอร์ปิด` | ตรวจ IP:port, ตรวจว่าเซิร์ฟเวอร์เปิดอยู่, ลองใช้ IP ตรงแทนโดเมน |
| กดเล่นแล้วเกมไม่เปิด | ปิดเกมที่ค้างด้วย **บังคับปิดเกม**, ล้างแคช, ตรวจว่า FiveM/RedM ติดตั้งอยู่ |
| ขึ้น `กำลังเล่นอยู่` | เกมเปิดอยู่แล้ว — ปิดเกมก่อน หรือเปิด CL2 (เฉพาะ FiveM) เพื่อเปิดอีกหน้าต่าง |
| ไอคอนเซิร์ฟเวอร์ไม่แสดง | กดรีเฟรช; เวอร์ชัน 3.0.0 รองรับ GIF/APNG/WebP; ไอคอนต้องมีขนาดไม่เกิน 1.5MB |
| ล้างแคชไม่สำเร็จ | ปิดเกมก่อน (ไฟล์อาจถูกใช้งานอยู่) |
| UI ในเกมพัง / กระเป๋าค้าง | Troubleshoot → **ซ่อมหน้าต่าง UI** (ปิดเกมก่อน) |
| Windows ขึ้น SmartScreen | More info → Run anyway |

---

## คำถามที่พบบ่อย

**ต้องมี Steam และ Discord ไหม?**  
ต้องเปิดทั้งสองโปรแกรมเพื่อให้ปุ่มเล่นทำงานและแสดงโปรไฟล์ — โปรแกรมจะไม่ขอรหัสผ่านหรือ login แทนคุณ

**โปรแกรมเก็บข้อมูลอะไรบ้าง?**  
รายการเซิร์ฟเวอร์และชื่อ/รูปโปรไฟล์ที่แสดงอาจถูก cache ในเครื่อง (localStorage) เพื่อให้โหลดเร็ว; Firebase ใช้ Anonymous Auth + presence แบบไม่ระบุตัวตนเพื่อนับจำนวนผู้ออนไลน์ — ไม่มีการส่งหรือเก็บรหัสผ่าน Steam/Discord

**เปลี่ยนเครื่องแล้วรายการเซิร์ฟเวอร์หายไหม?**  
ใช้ **Backup เซิร์ฟเวอร์** เพื่อ export เป็น JSON แล้ว **Restore** บนเครื่องใหม่

**รองรับ macOS / Linux ไหม?**  
ไม่ — เวอร์ชันนี้รองรับ Windows 10/11 64-bit เท่านั้น

**ถอนการติดตั้งอย่างไร?**  
Windows Settings → Apps → SIRU Multi-Launcher → Uninstall (ตัวถอนการติดตั้งมีตัวเลือกให้ลบข้อมูลแอปด้วย)

**ทำไมต้องติดตั้งใหม่จากเวอร์ชัน 2.0.7?**  
เพราะ signing key ของระบบอัปเดตเปลี่ยนใน v3.0.0 เครื่องเวอร์ชันเก่าจะตรวจ signature ของเวอร์ชันใหม่ไม่ผ่าน จึงต้องติดตั้งใหม่ manual ครั้งเดียว

---

## ความเป็นส่วนตัว

- ไม่ขอและไม่ส่งรหัสผ่าน Steam / Discord / Rockstar
- Steam: อ่านชื่อและรูปโปรไฟล์จากไฟล์ `loginusers.vdf` ในเครื่อง เพื่อแสดงผลเท่านั้น
- Discord: ใช้ Discord IPC เพื่ออ่านชื่อ/รูปโปรไฟล์ที่แสดงอยู่
- Firebase: ใช้ Anonymous Auth + Realtime Database เก็บสถานะออนไลน์แบบไม่ระบุตัวตน (anonymous UID) เพื่อนับจำนวนผู้ใช้ออนไลน์
- ชื่อ/รูปโปรไฟล์ที่แสดงอาจถูก cache ในเครื่อง (localStorage) เพื่อให้โหลดเร็ว
- การเช็คสถานะเซิร์ฟเวอร์จะส่ง HTTP request ไปยังไอพีเซิร์ฟเวอร์ที่คุณเลือก
- ตรวจสอบอัปเดตและ changelog จาก GitHub
- ไฟล์เกม/แคชจะถูกลบเฉพาะเมื่อคุณกดใช้งานในเครื่องมือเท่านั้น

---

## ข้อจำกัดความรับผิด

SIRU Multi-Launcher เป็นโปรเจกต์อิสระ ไม่ได้มีความเกี่ยวข้องกับ Cfx.re, Rockstar Games หรือ Take-Two Interactive

FiveM, RedM, Grand Theft Auto V และ Red Dead Redemption 2 เป็นเครื่องหมายการค้าของเจ้าของแต่ละราย — ใช้โปรแกรมนี้ตามความรับผิดชอบของคุณ

---

<div align="center">
  <sub>สร้างด้วย Tauri 2 + Rust + Vanilla JS · สำหรับ FiveM / RedM</sub><br>
  <sub><a href="https://github.com/Shirou-Dev/SIRU-Multi-Launcher/releases/latest">Releases</a> · <a href="https://github.com/Shirou-Dev/SIRU-Multi-Launcher/issues">Issues</a> · <a href="DEVELOPMENT.md">Development</a></sub>
</div>
