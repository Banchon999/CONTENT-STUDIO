import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { runPreviewB } from "./SpikePreviewB";

type WorkerStatus = "starting" | "ready" | "crashed" | "stopped";

const LABEL: Record<WorkerStatus, string> = {
  starting: "กำลังเริ่ม…",
  ready: "พร้อมทำงาน",
  crashed: "หยุดทำงาน — กำลังเริ่มใหม่",
  stopped: "ปิดแล้ว",
};

export function App() {
  const [status, setStatus] = useState<WorkerStatus>("starting");

  useEffect(() => {
    invoke<string | null>("spike_mode").then((mode) => {
      if (mode === "preview-b") {
        const c = document.createElement("canvas");
        document.body.appendChild(c);
        runPreviewB(c);
      }
    });
    invoke<WorkerStatus>("worker_status").then(setStatus).catch(() => {});
    const unlisten = listen<WorkerStatus>("worker-status", (e) => setStatus(e.payload));
    requestAnimationFrame(() => invoke("ui_ready").catch(() => {}));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  return (
    <main style={{ fontFamily: "system-ui, sans-serif", padding: 24 }}>
      <h1>AI Content Studio</h1>
      <p>
        AI worker: <strong data-testid="worker-status">{LABEL[status]}</strong>
      </p>
    </main>
  );
}
