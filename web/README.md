# Termwing Web

ส่วนติดต่อผู้ใช้เขียนด้วย Rust และ [GPUI Kit](https://gpui-kit.com/docs/webassembly/) ผ่าน WebAssembly ใช้ตัวโหลดจาก wasm-bindgen และแสดงผลผ่าน WebGPU หรือ WebGL 2

## เปิดใช้

1. ดาวน์โหลดชุดไฟล์เว็บจาก Release เดียวกับไบนารี Linux ตรวจสอบ SHA-256 แล้วแตกไฟล์ไว้ในโฟลเดอร์ที่บัญชี Shell แก้ไขไม่ได้
2. ตั้ง `TERMWING_WEB_DIR` ให้ชี้ไปที่โฟลเดอร์ดังกล่าวก่อนรัน `termwing serve`
3. เปิด URL ต้นทางที่กำหนดไว้ใน `TERMWING_ORIGIN` และเลือกเชื่อมต่อกับ Claude

หน้าแรกและหน้าจับคู่ใช้ชุดไฟล์เดียวกัน รูปปีกและเส้นทางวาดด้วย GPUI ส่วนปุ่มและช่องกรอกรหัสใช้ GPUI Kit ถ้าเริ่มระบบกราฟิกไม่สำเร็จ หน้าจับคู่จะกลับไปใช้ฟอร์มแบบเบา

หากต้องการสร้างไฟล์เอง ดู [workflow](../.github/workflows/web.yml) ที่ปักหมุด wasm-bindgen และใช้ Cargo.lock ฟอนต์ IBM Plex ใช้ [SIL Open Font License](fonts/OFL.txt)
