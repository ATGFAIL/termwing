# Termwing

[![Linux](https://github.com/ATGFAIL/termwing/actions/workflows/linux.yml/badge.svg)](https://github.com/ATGFAIL/termwing/actions/workflows/linux.yml)
[![MIT](https://img.shields.io/badge/license-MIT-7371fa)](LICENSE)

เชื่อม Claude กับเครื่อง Linux ของคุณเองเพื่อค้นหาไฟล์ แก้โค้ด รันคำสั่ง และติดตามงานจากระยะไกล โปรแกรมเขียนด้วย Rust และรองรับทั้ง stdio กับ Streamable HTTP

**รุ่นทดลองสำหรับเจ้าของเครื่องคนเดียว** เริ่มด้วย VM หรือบัญชี Linux สำหรับทดสอบที่ไม่มีข้อมูลจริง โปรแกรมปฏิเสธการรันเป็น root แต่ Shell ทำงานด้วยสิทธิ์ของบัญชีที่เปิดโปรแกรมและอาจอ่านไฟล์นอกพื้นที่ทำงานได้ อย่าใช้บัญชีที่มี sudo, Docker socket, กุญแจ SSH, ข้อมูลลูกค้า หรือสิทธิ์เข้าระบบจริง

## ทดลองบน Linux x86_64

ดาวน์โหลด `termwing` และ `termwing.sha256` จาก [GitHub Releases](https://github.com/ATGFAIL/termwing/releases) หรือจากชุดไฟล์ `termwing-linux-x86_64` ของ [CI ที่ผ่าน](https://github.com/ATGFAIL/termwing/actions/workflows/linux.yml) รุ่นนี้ทดสอบบน Ubuntu 22.04

```sh
sha256sum -c termwing.sha256
install -Dm755 termwing "$HOME/.local/bin/termwing"
export PATH="$HOME/.local/bin:$PATH"
termwing --version
mkdir -p "$HOME/termwing-work"
cd "$HOME/termwing-work"
printf 'Hello from Termwing\n' > hello.txt
```

หากต้องการคอมไพล์เอง ใช้ Rust stable รุ่นปัจจุบัน เครื่องมือคอมไพล์ C และ Python 3 สำหรับชุดทดสอบ

```sh
git clone https://github.com/ATGFAIL/termwing.git
cd termwing
cargo build --locked --release
python3 tests/smoke.py target/release/termwing
install -Dm755 target/release/termwing "$HOME/.local/bin/termwing"
```

## เชื่อมต่อในเครื่องด้วย stdio

ใช้กับแอปที่เปิด MCP Server ผ่านคำสั่งบนเครื่องเดียวกัน ระบุพาธจริงของผู้ใช้แทนตัวอย่างต่อไปนี้ แอปที่เปิดโปรเซสมีสิทธิ์เรียกเครื่องมือทันทีผ่าน stdio

```json
{
  "mcpServers": {
    "termwing": {
      "command": "/home/demo/.local/bin/termwing",
      "args": ["stdio"],
      "env": { "TERMWING_WORKSPACE": "/home/demo/termwing-work" }
    }
  }
}
```

## เชื่อม Claude บนคลาวด์ด้วย OAuth

1. เตรียมโดเมน HTTPS ของคุณเองที่ Claude เข้าถึงได้ ใช้ Tunnel หรือ reverse proxy ชี้ทั้งโดเมนไปยัง `http://127.0.0.1:47743` คงค่า Host เดิมและส่งต่อ Authorization header ให้ครบ ปิดการแคชและการบันทึกข้อมูลลับของ OAuth
2. ตั้งค่าในบัญชี Linux ที่จะใช้ เปิดเซิร์ฟเวอร์ทิ้งไว้ เปลี่ยนโดเมนตัวอย่างและพาธให้ตรงเครื่องจริง

```sh
export TERMWING_WORKSPACE="$HOME/termwing-work"
export TERMWING_ORIGIN="https://example.com"
termwing serve
```

3. เปิดอีก Terminal ด้วยบัญชีเดิม ตั้ง `TERMWING_ORIGIN` เหมือนเดิม รัน `termwing connect` แล้วเปิดลิงก์ที่ได้ หรือนำ `https://example.com/mcp` ไปเพิ่มเป็น Custom Connector ใน Claude ด้วย OAuth และการลงทะเบียนอัตโนมัติ (DCR)
4. ตรวจชื่อและโดเมน กดเชื่อมต่อ รัน `termwing pair` บนเครื่องของคุณ นำรหัสไปวางเฉพาะในหน้าอนุญาตของโดเมนคุณ รหัสใช้ครั้งเดียวและหมดอายุใน 5 นาที ห้ามวางในแชต
5. ลองสั่ง Claude ว่า “ใช้ Termwing อ่าน hello.txt แล้วบอกข้อความในไฟล์”

ดู [วิธีตั้งค่า Custom Connector ของ Claude](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) รุ่นนี้ใช้ callback ของ Claude บนเว็บและแอปที่ `https://claude.ai/api/mcp/auth_callback` เท่านั้น สำหรับไคลเอนต์ที่ต้องใช้ loopback callback ให้ใช้ stdio

## หน้าเว็บ GPUI

ดาวน์โหลด `termwing-web.tar.gz` กับไฟล์ตรวจสอบจาก Release รุ่นเดียวกัน หากต้องการหน้าแรกและหน้าจับคู่ที่เขียนด้วย Rust และ GPUI Kit ดู [วิธีเปิดใช้เว็บ](web/README.md) สำหรับเครื่องที่ต้องการใช้เฉพาะ MCP และฟอร์มแบบเบา ให้รันโดยไม่กำหนดตัวแปรนี้

```sh
sha256sum -c termwing-web.tar.gz.sha256
mkdir -p "$HOME/termwing-ui"
tar xzf termwing-web.tar.gz -C "$HOME/termwing-ui"
export TERMWING_WEB_DIR="$HOME/termwing-ui"
termwing serve
```

เก็บโฟลเดอร์เว็บไว้นอกพื้นที่ที่ Shell เขียนได้ ใช้ HTTPS บนโดเมนที่คุณดูแล และตั้งให้ proxy เคารพ Content-Type และ Content-Encoding ของ WebAssembly

## ตั้งค่าและยกเลิก

| ตัวแปร | ค่าเริ่มต้นและการใช้งาน |
|---|---|
| `TERMWING_WORKSPACE` | โฟลเดอร์ปัจจุบัน ใช้เป็นฐานของเครื่องมือไฟล์และจุดเริ่มของ Shell |
| `TERMWING_SHELL_HOME` | พาธเต็มของโฟลเดอร์ส่วนตัวสำหรับ Git และแคชของเครื่องมือ หากไม่กำหนดใช้ workspace ถ้ามีโฟลเดอร์ย่อย tmp ในบ้านที่แยกไว้จะตั้ง TMPDIR ให้ด้วย ในโหมด Landlock โฟลเดอร์นี้เขียนได้ จึงต้องแยกจากฐานข้อมูลและข้อมูลลับ |
| `TERMWING_STATE` | `$HOME/.termwing` สำหรับ SQLite ต้องแยกจาก workspace เจ้าของบัญชีเดียว โหมด 0700 ตั้งค่าเดียวกันใน `serve`, `pair` และ `revoke` |
| `TERMWING_PORT` | 47743 ฟังเฉพาะ 127.0.0.1 |
| `TERMWING_ORIGIN` | URL ภายนอกแบบ HTTPS ไม่มีพาธหรือ / ท้าย ค่าเริ่มต้นเป็น HTTP บน loopback สำหรับทดสอบ |
| `TERMWING_SOCKET` | ระบุพาธใหม่เพื่อใช้ Unix socket แทน TCP ให้ service manager จัดการโฟลเดอร์ runtime และล้าง socket เมื่อหยุด |
| `TERMWING_GUARDED_SHELL` | หากกำหนดตัวแปรนี้ต้องเรียกโปรแกรมด้วยพาธเต็ม ใช้ Landlock ABI 1 สำหรับ Shell ในระบบไฟล์ที่แยกไว้ อ่านโปรแกรมและการตั้งค่าใน /bin, /usr, /lib, /lib64, /etc ได้ เขียนใน workspace และ /dev/null ได้ ต้องใช้ kernel ที่รองรับ |

รัน `termwing revoke` เพื่อเพิกถอนทุกเซสชัน OAuth และคำขอจับคู่ที่ค้างอยู่บนเครื่องนี้ หยุดบริการและโปรเซสลูกด้วยหากต้องการยุติงานที่เริ่มแล้ว Access token อายุ 30 นาที Refresh token เปลี่ยนทุกครั้งเมื่อใช้และหมดอายุไม่เกิน 30 วันนับจากจับคู่ การใช้ Refresh token เดิมซ้ำจะยกเลิกเซสชันนั้น

## เครื่องมือ

| เครื่องมือ | ใช้ทำอะไร |
|---|---|
| `list`, `glob`, `search` | แสดงรายชื่อ จับคู่พาธ และค้นหาข้อความตรงตัว |
| `read` | อ่านไฟล์ UTF-8 เลือกบรรทัดเริ่มต้นและจำนวนได้ |
| `write`, `edit` | สร้างไฟล์ ต้องระบุ overwrite เพื่อเขียนทับ หรือแทนที่ข้อความที่พบเพียงจุดเดียว |
| `exec` | รันคำสั่งผ่าน /bin/sh กำหนด background และ timeout_secs ได้ |
| `session` | เปิด Shell แบบ pipe หรือส่งคำสั่งด้วย id เดิม เก็บสถานะได้นานสุด 15 นาที ไม่มี PTY |
| `jobs` | อ่านผลตาม offset หรือยกเลิกงานด้วย id |

จำกัดไฟล์ข้อความ 1 MiB และเก็บผลลัพธ์ท้ายงาน 64 KiB ต่อรายการ รองรับงานพร้อมกัน 4 งาน การค้นหาแบบวนซ้ำข้าม .git, node_modules และ target

## ขอบเขตความปลอดภัย

- การจับคู่อนุญาตให้ใช้เครื่องมือทั้งหมด รวมถึง Shell ตรวจสอบว่าคุณเริ่มการเชื่อมต่อนั้นเอง
- จำกัดสิทธิ์จริงด้วยบัญชีแยก ระบบไฟล์แยก ข้อจำกัดเครือข่าย และโควตาทรัพยากรของระบบปฏิบัติการ โปรแกรมที่ดาวน์โหลดมาไม่ได้สร้างขอบเขตเหล่านี้ให้อัตโนมัติ
- เครื่องมือไฟล์รองรับพาธสัมพัทธ์ พาธเต็มภายใน workspace และพาธ `~/` ที่ชี้ไปยัง TERMWING_SHELL_HOME เมื่อกำหนดไว้ หากไม่ได้กำหนดจะใช้ workspace แทน เก็บโฟลเดอร์นี้แยกจาก TERMWING_STATE เสมอ ส่วน Shell ในโหมดปกติใช้สิทธิ์ระบบของบัญชีนั้น การตั้ง workspace อย่างเดียวไม่สามารถกัก Shell ได้
- เมื่อใช้บริการ AI บนคลาวด์ ข้อความและไฟล์ที่เครื่องมือส่งกลับอาจออกจากเครื่องไปยังผู้ให้บริการนั้น หลีกเลี่ยงข้อมูลลับและตรวจเนื้อหาไฟล์ที่มาจากบุคคลอื่น
- หากเชื่อมต่อมีปัญหา ตรวจ `GET /health` ควรได้ 200 และ `POST /mcp` ที่ไม่มี Token ควรได้ 401 พร้อม WWW-Authenticate ตรวจด้วยว่า proxy ส่งพาธ `/.well-known/`, `/register`, `/authorize` และ `/token` ครบ

## สัญญาอนุญาต

[MIT](LICENSE)
