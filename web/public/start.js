import init, { run } from "./termwing_web.js";

const wait = document.querySelector("#wait");
const pair = document.querySelector("#confirm") !== null;
let loaded = false;
function fallback() {
    if (loaded) return;
    if (pair) {
        const url = new URL(location.href);
        url.searchParams.set("simple", "1");
        location.replace(url.href);
    } else {
        wait.textContent = "เปิด WebGL 2 หรือ WebGPU เพื่อใช้งาน Termwing";
    }
}
const ready = new MutationObserver(() => {
    if (document.body.dataset.frame) {
        loaded = true;
        ready.disconnect();
        wait.remove();
    }
});
ready.observe(document.body, { attributes: true, attributeFilter: ["data-frame"] });
setTimeout(fallback, 18000);
try {
    await init();
    run(pair);
} catch (error) {
    console.error("Unable to initialize graphics", error.name);
    fallback();
}
