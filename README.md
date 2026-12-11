# Termwing

เครื่องมือโอเพนซอร์สภาษา Rust สำหรับเชื่อม Claude กับเครื่อง Linux ของคุณเองผ่าน MCP

รุ่นพัฒนา เริ่มจากทดสอบผ่าน stdio ด้วยบัญชีเฉพาะในพื้นที่ทดลอง คำสั่ง Shell ใช้สิทธิ์จริงของบัญชีที่เปิดโปรแกรมและอาจเข้าถึงไฟล์นอกโฟลเดอร์ปัจจุบันได้

```sh
cargo build --locked --release
python3 tests/smoke.py target/release/termwing
```

เผยแพร่ภายใต้ [MIT](LICENSE)
