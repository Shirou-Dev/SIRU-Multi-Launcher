import { initializeApp } from "https://www.gstatic.com/firebasejs/10.8.0/firebase-app.js";
import { getDatabase, ref, onValue, set, onDisconnect, serverTimestamp } from "https://www.gstatic.com/firebasejs/10.8.0/firebase-database.js";
import { getAuth, signInAnonymously } from "https://www.gstatic.com/firebasejs/10.8.0/firebase-auth.js";

// ⭐️ วางข้อมูลที่คุณก๊อปมาจาก Project Settings ตรงนี้ครับ
const firebaseConfig = {
    apiKey: "AIzaSyDe2w0tM2r0LtcDXki-5E0FThE63-Dubv4",
    databaseURL: "https://siru-launcher-presence-default-rtdb.asia-southeast1.firebasedatabase.app",
    authDomain: "siru-launcher-presence.firebaseapp.com",
    projectId: "siru-launcher-presence",
    storageBucket: "siru-launcher-presence.firebasestorage.app",
    messagingSenderId: "590992363929",
    appId: "1:590992363929:web:c5636f0010a97576e14308",
    measurementId: "G-RZ9JWD1T3L"
};

const app = initializeApp(firebaseConfig);
const db = getDatabase(app);
const auth = getAuth(app);

export async function initPresence() {
    try {
        // 1. ล็อกอินแบบเนียนๆ (Anonymous) เพื่อให้ผ่าน Rules ที่เราตั้งไว้
        const userCredential = await signInAnonymously(auth);
        const uid = userCredential.user.uid;
        const userStatusRef = ref(db, `/presence/${uid}`);
        const connectedRef = ref(db, ".info/connected");

        // 2. ตรวจสอบการเชื่อมต่อกับ Firebase
        onValue(connectedRef, (snap) => {
            if (snap.val() === true) {
                // เมื่อเชื่อมต่อสำเร็จ: เขียนข้อมูลเราลงไป
                set(userStatusRef, {
                    status: "online",
                    last_changed: serverTimestamp()
                });

                // 🛡️ หัวใจความปลอดภัย: ถ้าโปรแกรมปิด หรือเน็ตหลุด ให้ลบข้อมูลตัวเองทิ้งทันที
                onDisconnect(userStatusRef).remove();
            }
        });

        // 3. ติดตามจำนวนคนออนไลน์ทั้งหมด
        const allPresenceRef = ref(db, "presence");
        let lastOnlineCount = -1;

        onValue(allPresenceRef, (snap) => {
            const onlineCount = snap.exists()
                ? (typeof snap.size === 'number' ? snap.size : Object.keys(snap.val() || {}).length)
                : 0;
            if (onlineCount === lastOnlineCount) return;
            lastOnlineCount = onlineCount;

            const counterEl = document.getElementById('onlineCounter');
            if (counterEl) {
                counterEl.innerText = `${onlineCount} Active`;
                // ถ้ามีคนออนไลน์มากกว่า 0 ให้โชว์ป้าย
                if (counterEl.parentElement) {
                    counterEl.parentElement.classList.toggle('hidden', onlineCount === 0);
                }
            }
        });

    } catch (error) {
        console.error("Firebase Presence Error:", error);
    }
}