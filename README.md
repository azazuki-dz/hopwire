# Hopwire

ตัวช่วย auto-jump ขนาดเล็กสำหรับ Roblox บน Windows — เขียนด้วย Rust, อยู่ใน system tray
มีหน้าตั้งค่าแยก และปรับทุกอย่างได้ตามใจ

> ⚠️ การใช้ macro/automation ใน Roblox อาจขัดข้อกำหนดการใช้งานของเกม (ToS) และเสี่ยงต่อการถูกแบนบัญชี ใช้ด้วยความรับผิดชอบของคุณเอง

## ฟีเจอร์

- **2 โหมดทำงาน**:
  - `AUTO` — กระโดดอัตโนมัติทุกช่วงเวลาที่ตั้งไว้
  - `BHOP` (Smart Bunnyhop) — สแปมปุ่มกระโดดถี่ๆ **เฉพาะตอนที่คุณกดปุ่มค้างไว้เอง** ปล่อยปุบหยุดปั๊บ เหมาะกับ bunnyhop
- **Auto Jump** — ตั้งช่วงเวลาได้ 1 ms – 10 s
- **Roblox เท่านั้น** — กระโดดเฉพาะตอนหน้าต่าง Roblox เป็นหน้าต่างที่กำลังใช้งาน
- **Chat Guard** — กด `/` แล้วหยุดทันที กันรบกวนตอนพิมพ์แชท กลับมาทำงานเมื่อกด **Enter** หรือคลิกในเกม
- **ส่งปุ่มได้ 3 แบบ** (KEY STYLE):
  - `TAP` — แตะสั้นสุด 1 เฟรม
  - `PULSE` — กดค้าง 2 เฟรม (ปรับตาม FPS) เหมาะเป็นค่าเริ่มต้น
  - `LATCH` — กดค้างไว้ตลอด ปล่อยเมื่อหยุด (ให้ Roblox เด้งเอง)
- **แนะนำตาม FPS** — บอกว่า FPS เท่านี้ควรใช้กี่ ms (ประมาณ 1 กระโดดต่อ 30 เฟรม)
- **เตือนเรื่องทรัพยากร** — แสดง CPU / RAM / อัตราอินพุตจริง พร้อมเตือนเมื่อเร็วเกินหรือ CPU สูง
- **จับปุ่มเอง** — เปลี่ยนปุ่มกระโดด และปุ่มลัดเปิด/ปิด (default F6) ได้
- **จำค่าตั้งข้ามรอบ** และ **เริ่มพร้อม Windows** ได้
- **System Tray** — ปิดหน้าต่างแล้วซ่อนลง tray, คลิกซ้ายเปิดกลับ, คลิกขวาเมนู, tooltip อัปเดตสถานะ

## การใช้งาน

1. เปิด `Hopwire.exe` (จะขึ้นใน system tray)
2. เปิด Roblox ให้หน้าต่างเกมอยู่ด้านหน้า
3. กระโดดจะทำงานอัตโนมัติเมื่อ Roblox เป็นหน้าต่างหลัก
4. ใส่ FPS ของเกมเพื่อดูความเร็วที่แนะนำ หรือพิมพ์ interval เองก็ได้
5. กด **F6** เพื่อพัก/เปิดต่อ

> บน Windows 11 ไอคอน tray ใหม่อาจถูกซ่อนในเมนู "ซ่อนไอคอน" โดยค่าเริ่มต้น
> กดที่ปุ่มลูกศรในถาดระบบแล้วปักหมุด Hopwire ไว้ได้

## ค่าตั้ง

| ค่า | ช่วง | คำอธิบาย |
|---|---|---|
| Interval | 1 – 10000 ms | ระยะห่างระหว่างการกระโดด (ขั้นต่ำ 1 ms) |
| Game FPS | 10 – 480 | FPS ของเกม ใช้คำนวณค่าที่แนะนำ |
| Style | Tap / Pulse / Latch | รูปแบบการส่งปุ่ม |
| Toggle key | ปุ่มใดก็ได้ | ปุ่มลัดเปิด/ปิด (default F6) |
| Jump key | ปุ่มใดก็ได้ | ปุ่มที่ใช้กระโดด (default Space) |
| Chat guard | เปิด/ปิด | หยุดตอนพิมพ์แชท |
| Start minimized | เปิด/ปิด | เริ่มแบบซ่อนลง tray |
| Start with Windows | เปิด/ปิด | ลงทะเบียนใน HKCU Run |

## Build

ต้องมี Rust toolchain (Windows):

```powershell
cargo build --release
```

ไฟล์ผลลัพธ์: `target\release\hopwire.exe`

### ไอคอนของ exe

ไอคอนถูกฝังตอนลิงก์ผ่าน resource object (`assets\icon.o`) เพราะโปรเจกต์นี้ไม่ใช้ build script:

```powershell
cargo rustc --release -- -C "link-arg=assets\icon.o"
```

ถ้าต้องการสร้าง `icon.o` ใหม่จาก `assets\icon.ico` ต้องมี `windres` (binutils):

```powershell
windres -I assets --preprocessor "pp.exe" -i assets\icon.rc -O coff -o assets\icon.o
```

(`pp.exe` คือ pass-through preprocessor ตัวจิ๋วใน `.toolchain\pp.rs`)

### หมายเหตุสำหรับ toolchain `x86_64-pc-windows-gnu`

ถ้าใช้ toolchain GNU จะต้องมี `dlltool` (จาก rust-mingw) และ `as.exe` (จาก MSYS2 binutils) อยู่ใน PATH
ระหว่างลิงก์:

```powershell
$env:PATH = "<path>\.toolchain\mingw64\bin;$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:PATH"
cargo build --release
```

## โครงสร้าง

- `src/main.rs` — entry point, single instance, ตั้งค่า viewport
- `src/app.rs` — UI (egui) ทั้งหมด
- `src/theme.rs` — palette, ฟอนต์, style
- `src/engine.rs` — ตัวจ่ายกระโดด (deadline scheduler) + ตัวเฝ้าปุ่ม
- `src/input.rs` — SendInput, ตรวจหา Roblox, ชื่อปุ่ม, CPU/RAM meter
- `src/tray.rs` — system tray + เมนู + tooltip
- `src/state.rs` — สถานะที่แชร์ระหว่าง UI / engine
- `src/settings.rs` — บันทึก/โหลด `%APPDATA%\Hopwire\settings.conf`
- `src/autostart.rs` — registry Run key
- `src/icon.rs` — ไอคอนที่วาดเองตอนรัน

## หมายเหตุทางเทคนิค

- ไม่ใช้ global keyboard/mouse hooks เลย (ใช้ `GetAsyncKeyState` polling + `SendInput`)
- ใช้ high-resolution waitable timer เพื่อความแม่นยำที่ interval ต่ำ โดยไม่ busy-wait
- ปรับระยะกดปุ่มตาม FPS และบังคับปล่อยปุ่ม (keyup) เสมอเมื่อหยุด/พัก

## License

MIT

ฟอนต์ที่ฝังในแอป (IBM Plex Sans, JetBrains Mono) อยู่ภายใต้ SIL Open Font License

ไอเดียโหมด BHOP มาจาก Smart Bunnyhop ใน [Spencer Macro Utilities](https://github.com/Spencer0187/Spencer-Macro-Utilities) (GPL-3.0)
— โปรเจกต์นี้เขียนใหม่ทั้งหมดด้วย Rust และไม่ได้ใช้โค้ดจากโปรเจกต์นั้น
