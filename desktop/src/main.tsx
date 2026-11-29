import { useState } from "react";
import { createRoot } from "react-dom/client";
import { Channel, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import "./style.css";

type Report = { source_scenes: number; slides: number; motion_notes: string[]; text_boxes: number; images: number; videos: number; embedded_fonts: number; font_notes: string[] };
type Result = { path: string; report: Report };
const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

function App() {
  const [html, setHtml] = useState("");
  const [folder, setFolder] = useState("");
  const [full, setFull] = useState(true);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [result, setResult] = useState<Result>();

  async function pick(kind: "html" | "folder") {
    try {
      const selected = kind === "html"
        ? await open({ title: "시작 HTML 선택", filters: [{ name: "HTML", extensions: ["html", "htm"] }] })
        : await open({ title: "이미지와 영상이 들어 있는 프로젝트 폴더 선택", directory: true });
      if (typeof selected !== "string") return;
      if (kind === "html") setHtml(selected);
      else setFolder(selected);
      setError(""); setResult(undefined);
    } catch (e) { setError(String(e)); }
  }

  async function convert() {
    if (!html || busy) return;
    setBusy(true); setError(""); setStatus("");
    try {
      const output = await save({ title: "PowerPoint 저장", defaultPath: html.replace(/\.html?$/i, full ? "-full.pptx" : "-cover.pptx"),
        filters: [{ name: "PowerPoint", extensions: ["pptx"] }] });
      if (!output) return;
      setResult(undefined);
      const progress = new Channel<string>();
      progress.onmessage = setStatus;
      const report = await invoke<Report>("export_presentation", { html, root: folder || null, output, full, progress });
      setResult({ path: output, report });
    } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }

  return <main>
    <header>
      <div className="mark" aria-hidden="true"><i/><b/></div>
      <h1>HTML 발표를 PowerPoint로</h1>
      <p>표지의 글자와 그림은 편집할 수 있습니다.<br/>이후 장면은 전환과 움직임을 영상으로 담고, 클릭할 때마다 다음 단계로 넘어갑니다.</p>
    </header>
    <section className="inputs" aria-label="변환할 자료">
      <div className="field">
        <div className="field-text"><h2>시작 HTML</h2><p title={html}>{html ? fileName(html) : "발표를 시작할 HTML 파일"}</p></div>
        <button disabled={busy} onClick={() => pick("html")}>{html ? "파일 변경" : "파일 선택"}</button>
      </div>
      <div className="field">
        <div className="field-text"><h2>프로젝트 폴더</h2><p title={folder}>{folder || "기본값은 HTML과 같은 폴더입니다."}</p></div>
        <button disabled={busy} onClick={() => pick("folder")}>{folder ? "폴더 변경" : "폴더 선택"}</button>
      </div>
    </section>
    <p className="hint">사진이나 영상이 HTML 폴더 밖에 있다면 두 위치를 모두 포함하는 상위 폴더를 선택하세요.</p>
    <fieldset disabled={busy}><legend>변환 범위</legend>
      <label><input type="radio" name="scope" checked={full} onChange={() => {setFull(true); setResult(undefined);}}/>전체 발표</label>
      <label><input type="radio" name="scope" checked={!full} onChange={() => {setFull(false); setResult(undefined);}}/>표지만</label>
    </fieldset>
    <footer>
      <button className="export" disabled={!html || busy} onClick={convert}>
        {busy ? "변환 중…" : "PPTX로 저장"}<span aria-hidden="true">{busy ? "…" : "↗"}</span>
      </button>
      
    </footer>
    <div className="status" aria-live="polite" aria-atomic="true">
      {busy && status && <p className="working" role="status">{status}</p>}
      {error && <div className="error" role="alert">{error}</div>}
      {result && <div className="success"><strong>PPTX {result.report.slides}장을 저장했습니다</strong>
        <p>원본 {result.report.source_scenes}장 · 표지 글상자 {result.report.text_boxes}개 · 표지 그림 {result.report.images}개 · 내장 영상 {result.report.videos}개 · 내장 글꼴 {result.report.embedded_fonts}개</p>
        {[...result.report.font_notes, ...result.report.motion_notes].map(note => <p key={note}>{note}</p>)}
        <small>{result.path}</small></div>}
    </div>
  </main>;
}
createRoot(document.getElementById("root")!).render(<App/>);
