import init, { run } from "./termwing_web.js";
const options = new URLSearchParams(location.search);
const wait = document.querySelector("#wait");
try {
    await init();
    run(options.get("design") === "b", options.has("pair"));
    const timer = setInterval(() => {
        if (document.body.dataset.frame) {
            clearInterval(timer);
            wait.remove();
        }
    }, 50);
} catch (error) {
    console.error(error);
    wait.textContent = "เปิดตัวอย่างไม่ได้ โปรดตรวจสอบการรองรับ WebGL 2";
}
