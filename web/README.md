# ตัวอย่าง Termwing สำหรับเว็บ

ตัวอย่างนี้ใช้ Rust, GPUI, GPUI Kit และ WebAssembly เปิดหน้าแรกแล้วกดเชื่อมต่อเพื่อทดลองกรอกข้อมูลจำลอง หน้าแบบทดสอบไม่ส่งรหัสให้เซิร์ฟเวอร์ อย่าใช้รหัสจริง

## A · ปีกกระดาษ

| หน้าแรก | จับคู่ OAuth |
|---|---|
| ![หน้าแรก A บนเดสก์ท็อป](screenshots/termwing-a-home-desktop.png) | ![จับคู่ A บนเดสก์ท็อป](screenshots/termwing-a-pair-desktop.png) |
| ![หน้าแรก A ที่ 390px](screenshots/termwing-a-home-mobile.png) | ![จับคู่ A ที่ 390px](screenshots/termwing-a-pair-mobile.png) |

## B · ปีกพิกเซล

| หน้าแรก | จับคู่ OAuth |
|---|---|
| ![หน้าแรก B บนเดสก์ท็อป](screenshots/termwing-b-home-desktop.png) | ![จับคู่ B บนเดสก์ท็อป](screenshots/termwing-b-pair-desktop.png) |
| ![หน้าแรก B ที่ 390px](screenshots/termwing-b-home-mobile.png) | ![จับคู่ B ที่ 390px](screenshots/termwing-b-pair-mobile.png) |

## เปิดตัวอย่างในเบราว์เซอร์

ดาวน์โหลดไฟล์ gpui-preview จาก [GitHub Actions](https://github.com/ATGFAIL/termwing/actions/workflows/preview.yml?query=branch%3Apreview%2Fgpui) แล้วแตกไฟล์ เปิด Terminal ในโฟลเดอร์ที่มี index.html จากนั้นรันคำสั่งนี้

```sh
python3 -m http.server 8080 --bind 127.0.0.1
```

เปิด [แบบ A](http://127.0.0.1:8080/?design=a) หรือ [แบบ B](http://127.0.0.1:8080/?design=b) ใช้เบราว์เซอร์ที่รองรับ WebGPU หรือ WebGL 2

ฟอนต์ IBM Plex อยู่ภายใต้ [SIL Open Font License](fonts/OFL.txt)
