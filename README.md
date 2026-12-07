# Hopwire

ตัวช่วย auto-jump ขนาดเล็กสำหรับ Roblox บน Windows — เขียนด้วย Rust, อยู่ใน system tray, มีหน้าตั้งค่าแยก

> ⚠️ การใช้ macro/automation ใน Roblox อาจขัดข้อกำหนดการใช้งานของเกม (ToS) และเสี่ยงต่อการถูกแบนบัญชี ใช้ด้วยความรับผิดชอบของคุณเอง

## ฟีเจอร์

- **Auto Jump** — กระโดดอัตโนมัติทุกช่วงเวลาที่ตั้งไว้ (50 ms – 2 s)
- **Roblox เท่านั้น** — กระโดดเฉพาะตอนหน้าต่าง Roblox เป็นหน้าต่างที่กำลังใช้งาน (foreground) สลับไปแอปอื่นแล้วหยุดเอง
- **Chat Guard** — กด `/` ในเกมแล้วหยุดกระโดดทันที กันไปรบกวนตอนพิมพ์แชท จะกลับมาทำงานเมื่อกด **Enter** หรือคลิกในหน้าเกม
- **F6** — เปิด/ปิด Auto Jump ได้ทุกที่
- **ตั้งความเร็วเองได้** — พิมพ์ตัวเลขในช่อง interval หรือลาก slider พร้อมแสดง **≈ X jumps/s** ให้เห็นทันที
- **แนะนำตาม FPS** — ใส่ FPS ของเกม (หรือเลือก chip 30/60/120/144/240) แล้วระบบแนะนำความเร็วที่ปลอดภัย พร้อมปุ่ม USE
- **เตือนเมื่อเร็วเกิน** — เทียบค่ากับที่แนะนำตาม FPS (FAST = เหลือง, TOO FAST = แดง)
- **KEY STYLE: TAP / HOLD** — เลือกรูปแบบการส่งปุ่มได้: TAP แตะสั้นที่สุด หรือ HOLD กดค้างนานขึ้น (ปรับตาม FPS อัตโนมัติ) ถ้าเกมรับ input ไม่ครบให้ลอง HOLD
- **ปรับการกดตาม FPS** — กดปุ่มค้างนานขึ้นที่ FPS ต่ำ เพื่อให้เกมรับ input ได้แน่นอน
- **จำค่าตั้งข้ามรอบ** — เก็บใน `%APPDATA%\Hopwire\settings.json`
- **เริ่มพร้อม Windows** — เปิด/ปิดได้ด้วย checkbox
- **System Tray** — ปิดหน้าต่างแล้วซ่อนลง tray, คลิกซ้ายเปิดกลับ, คลิกขวาเมนู Open / Auto Jump / Quit, tooltip อัปเดตสถานะ
- หน้าต่าง frameless ธีมมืด นับจำนวนการกระโดด พร้อมวงแหวนสถานะที่วิ่งตามจังหวะกระโดดจริง
- **หน้าต่างปรับความสูงตามเนื้อหาอัตโนมัติ** — ไม่ถูกตัดแม้จอจะตั้ง DPI scaling สูง และเลื่อนดูได้ถ้าจอเตี้ยเกิน

## การใช้งาน

1. เปิด `Hopwire.exe` (จะขึ้นใน system tray)
2. เปิด Roblox ให้หน้าต่างเกมอยู่ด้านหน้า
3. กระโดดจะทำงานอัตโนมัติเมื่อ Roblox เป็นหน้าต่างหลัก
4. ใส่ FPS ของเกมเพื่อดูความเร็วที่แนะนำ หรือพิมพ์ interval เองได้เลย
5. กด **F6** เพื่อพัก/เปิดต่อ

> บน Windows 11 ไอคอน tray ใหม่อาจถูกซ่อนในเมนู "ซ่อนไอคอน" โดยค่าเริ่มต้น — กดที่ปุ่มลูกศรในถาดระบบแล้วปักหมุด Hopwire ไว้ได้

## Build

ต้องมี Rust toolchain (Windows):

```powershell
cargo build --release
```

ไฟล์ผลลัพธ์: `target\release\hopwire.exe`

### หมายเหตุสำหรับ toolchain `x86_64-pc-windows-gnu`

ถ้าเครื่องใช้ toolchain GNU จะมีปัญหาเวลาลิงก์ dependency ที่ใช้ raw-dylib (ต้องมี `dlltool` + `as`):

- `dlltool.exe` มาจาก rust-mingw (อยู่ใน rustup)
- ต้องมี `as.exe` (จาก MSYS2 binutils) อยู่ใน PATH

ตัวอย่าง:

```powershell
$env:PATH = "C:\path\to\mingw64\bin;$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:PATH"
cargo build --release
```

## โครงสร้าง

- `src/main.rs` — entry point, ตั้งค่า viewport
- `src/app.rs` — UI (egui) ทั้งหมด
- `src/theme.rs` — design tokens, ฟอนต์, สี
- `src/win.rs` — low-level keyboard/mouse hooks, ตรวจหา Roblox, ส่งปุ่มกระโดด
- `src/tray.rs` — system tray + เมนู + tooltip
- `src/state.rs` — สถานะที่แชร์กันระหว่าง UI / hooks / worker
- `src/settings.rs` — บันทึก/โหลดค่าตั้ง
- `src/autostart.rs` — รายการ Run ใน registry สำหรับเริ่มพร้อม Windows
- `src/icon.rs` — ไอคอนที่วาดเองตอนรัน (ไม่ใช้ไฟล์ภาพ)

## License

MIT

ฟอนต์ที่ฝังในแอป (IBM Plex Sans, JetBrains Mono) อยู่ภายใต้ SIL Open Font License
