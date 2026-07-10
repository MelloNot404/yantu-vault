import React, { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import * as pdfjs from "pdfjs-dist";
import "./App.css";
import { viewportRectToNormalizedPdfRect, normalizedPdfRectToViewportRect } from "./features/pdf-reader/coordinates";
import { renderCrop } from "./features/pdf-reader/renderCrop";
import { classifyPdfLoadError, getPdfLoadErrorMessage, type PdfLoadErrorKind } from "./features/pdf-reader/pdfErrors";

// Configure PDF.js worker
import pdfjsWorkerUrl from "pdfjs-dist/build/pdf.worker.mjs?url";
pdfjs.GlobalWorkerOptions.workerSrc = pdfjsWorkerUrl;

interface Document {
  id: string;
  title: string;
  original_filename: string;
  storage_mode: string;
  original_path?: string;
  managed_relative_path?: string;
  file_hash: string;
  file_size: number;
  page_count?: number;
  last_page: number;
  created_at: string;
  import_status: string;
}

interface QuestionCard {
  id: string;
  document_id: string;
  page_number: number;
  crop_x: number;
  crop_y: number;
  crop_width: number;
  crop_height: number;
  page_rotation: number;
  coordinate_version: number;
  title: string;
  difficulty: string;
  status: string;
  created_at: string;
  relative_path: string;
  absolute_path?: string;
}

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}




export default function App() {
  const [vaultPath, setVaultPath] = useState<string>("");
  const [isInitialized, setIsInitialized] = useState<boolean>(false);
  const [initError, setInitError] = useState<string>("");
  const [customVaultInput, setCustomVaultInput] = useState<string>("");
  const [renderedViewport, setRenderedViewport] = useState<pdfjs.PageViewport | null>(null);

  // App library state
  const [documents, setDocuments] = useState<Document[]>([]);
  const [selectedDoc, setSelectedDoc] = useState<Document | null>(null);
  const [docQuestions, setDocQuestions] = useState<QuestionCard[]>([]);
  const [selectedQuestion, setSelectedQuestion] = useState<QuestionCard | null>(null);
  const [importStatusText, setImportStatusText] = useState<string>("");
  const [pdfLoadErrorKind, setPdfLoadErrorKind] = useState<PdfLoadErrorKind | null>(null);

  // PDF reading state
  const [pdfDoc, setPdfDoc] = useState<pdfjs.PDFDocumentProxy | null>(null);
  const [currentPageNum, setCurrentPageNum] = useState<number>(1);
  const [totalPages, setTotalPages] = useState<number>(0);
  const [zoomScale, setZoomScale] = useState<number>(1.2);
  const [pageRotation, setPageRotation] = useState<number>(0);

  // PDF rendering references
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const renderTaskRef = useRef<any>(null);

  // PDF Crop-Screenshot Selection Overlay state
  const [isCropMode, setIsCropMode] = useState<boolean>(false);
  const [isDragging, setIsDragging] = useState<boolean>(false);
  const [cropStart, setCropStart] = useState<{ x: number; y: number } | null>(null);
  const [cropBox, setCropBox] = useState<Rect | null>(null);
  const [newQuestionTitle, setNewQuestionTitle] = useState<string>("");
  const containerRef = useRef<HTMLDivElement | null>(null);

  // Bounding Highlight Flash state
  const [highlightBox, setHighlightBox] = useState<Rect | null>(null);
  const [isHighlighting, setIsHighlighting] = useState<boolean>(false);

  // Perform bootstrap database/folders initialization
  const doInitialize = async (customPath?: string) => {
    try {
      setInitError("");
      const pathArg = customPath && customPath.trim() !== "" ? customPath : null;
      const resolvedPath = await invoke<string>("init_app", { vaultPath: pathArg });
      setVaultPath(resolvedPath);
      setCustomVaultInput(resolvedPath);
      setIsInitialized(true);
      setImportStatusText("");

      // Perform dynamic security scopes verification
      const checkPath1 = resolvedPath + "/library/pdf/test.pdf";
      const checkPath2 = resolvedPath + "/assets/questions/test.webp";
      const checkPath3 = resolvedPath + "/data/app.db";
      const checkPath4 = resolvedPath + "/vault.json";
      const checkPath5 = resolvedPath + "/backups/bk.zip";

      const r1 = await invoke<any>("verify_path_scope", { path: checkPath1 });
      const r2 = await invoke<any>("verify_path_scope", { path: checkPath2 });
      const r3 = await invoke<any>("verify_path_scope", { path: checkPath3 });
      const r4 = await invoke<any>("verify_path_scope", { path: checkPath4 });
      const r5 = await invoke<any>("verify_path_scope", { path: checkPath5 });

      console.log("=== SECURITY SCOPE VERIFICATION ===");
      console.log(`Allowed (PDF): ${checkPath1} -> fs:${r1.fs_scope_allowed}, asset:${r1.asset_scope_allowed}, policy:${r1.policy_allowed}`);
      console.log(`Allowed (Question): ${checkPath2} -> fs:${r2.fs_scope_allowed}, asset:${r2.asset_scope_allowed}, policy:${r2.policy_allowed}`);
      console.log(`Blocked (DB): ${checkPath3} -> fs:${!r3.fs_scope_allowed}, asset:${!r3.asset_scope_allowed}, policy:${!r3.policy_allowed}`);
      console.log(`Blocked (vault.json): ${checkPath4} -> fs:${!r4.fs_scope_allowed}, asset:${!r4.asset_scope_allowed}, policy:${!r4.policy_allowed}`);
      console.log(`Blocked (backups): ${checkPath5} -> fs:${!r5.fs_scope_allowed}, asset:${!r5.asset_scope_allowed}, policy:${!r5.policy_allowed}`);

      // Fetch documents list on startup
      const docsList = await invoke<Document[]>("get_documents");
      setDocuments(docsList);
      if (docsList.length > 0) {
        setSelectedDoc(docsList[0]);
      }
    } catch (e: any) {
      console.error(e);
      setInitError(e.userFriendlyMessage || (e instanceof Error ? e.message : JSON.stringify(e)));
    }
  };

  useEffect(() => {
    doInitialize();
  }, []);

  // Keyboard shortcut configuration
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Avoid firing if inputs are focused
      const activeEl = document.activeElement;
      const isInputFocused = activeEl && (activeEl.tagName === "INPUT" || activeEl.tagName === "TEXTAREA");
      if (isInputFocused) return;

      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "x") {
        e.preventDefault();
        setIsCropMode((prev) => !prev);
      } else if (e.key === "Escape") {
        if (isCropMode) {
          e.preventDefault();
          cancelCrop();
        }
      } else if (e.key === "PageUp") {
        e.preventDefault();
        changePage(-1);
      } else if (e.key === "PageDown") {
        e.preventDefault();
        changePage(1);
      } else if (e.ctrlKey && e.key === "=") {
        e.preventDefault();
        zoomAdjust(0.2);
      } else if (e.ctrlKey && e.key === "-") {
        e.preventDefault();
        zoomAdjust(-0.2);
      } else if (e.ctrlKey && e.key === "0") {
        e.preventDefault();
        setZoomScale(1.2);
      } else if (e.ctrlKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        handleSelectAndImportFile();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isCropMode, pdfDoc, currentPageNum, totalPages]);

  // Adjust zoom levels
  const zoomAdjust = (delta: number) => {
    setZoomScale((prev) => Math.max(0.4, Math.min(4.0, prev + delta)));
  };

  // Adjust page rotation
  const rotatePage = () => {
    setPageRotation((prev) => (prev + 90) % 360 as any);
  };

  // Trigger page increments
  const changePage = (offset: number) => {
    if (!pdfDoc) return;
    const target = currentPageNum + offset;
    if (target >= 1 && target <= totalPages) {
      setCurrentPageNum(target);
      setHighlightBox(null);
    }
  };

  const handleSelectDoc = async (doc: Document) => {
        setSelectedDoc(doc);
        setPdfLoadErrorKind(null);
    try {
      await invoke("open_document", { documentId: doc.id });
    } catch (e) {
      console.error("Failed to update last opened timestamp:", e);
    }
  };

  // Safe import trigger using dialog plugin
  const handleSelectAndImportFile = async () => {
    try {
      setImportStatusText("正在打开选择框...");
      const selected = await open({
        multiple: false,
        filters: [{ name: "PDF 文件", extensions: ["pdf"] }],
      });

      if (!selected) {
        setImportStatusText("");
        return;
      }

      setImportStatusText("正在导入 PDF 资料...");
      const doc = await invoke<Document>("import_document", { sourcePath: selected });
      setDocuments((prev) => [...prev, doc]);
      setSelectedDoc(doc);
      setImportStatusText(`成功导入: ${doc.title}`);
    } catch (e: any) {
      console.error(e);
      const msg = e.userFriendlyMessage || JSON.stringify(e);
      setImportStatusText(`导入失败: ${msg}`);
    }
  };

  // Triggered when document selection changes
  useEffect(() => {
    if (!selectedDoc) {
      setPdfDoc(null);
      setTotalPages(0);
      setDocQuestions([]);
      return;
    }

    // Resolve file protocol src
    const loadPdfFile = async () => {
      try {
        setImportStatusText("正在加载文档...");
        setPdfLoadErrorKind(null);
        const absolutePath = await invoke<string>("get_document_path", { documentId: selectedDoc.id });
        const assetUrl = convertFileSrc(absolutePath);
        
        // Load PDF.js Document
        const loadingTask = pdfjs.getDocument({
          url: assetUrl,
          withCredentials: false
        });
        const docProxy = await loadingTask.promise;
        setPdfDoc(docProxy);
        setTotalPages(docProxy.numPages);
        setCurrentPageNum(1);
        setHighlightBox(null);

        // Update database with resolved page count if empty
        if (!selectedDoc.page_count) {
          await invoke("update_page_count", { documentId: selectedDoc.id, pageCount: docProxy.numPages });
          selectedDoc.page_count = docProxy.numPages;
        }

        // Fetch question cards
        const questions = await invoke<QuestionCard[]>("get_question_cards", { documentId: selectedDoc.id });
        setDocQuestions(questions);
        setImportStatusText("");
      } catch (e: any) {
        console.error(e);
        const kind = classifyPdfLoadError(e);
        setPdfLoadErrorKind(kind);
        setPdfDoc(null);
        setTotalPages(0);
        setImportStatusText(getPdfLoadErrorMessage(kind));
        try {
          if (kind === "missing") {
            await invoke("mark_document_missing", { documentId: selectedDoc.id });
            setDocuments((prev) => prev.map((doc) => doc.id === selectedDoc.id ? { ...doc, import_status: "missing" } : doc));
            setSelectedDoc((prev) => prev && prev.id === selectedDoc.id ? { ...prev, import_status: "missing" } : prev);
          } else if (kind === "password_required") {
            await invoke("update_document_metadata_status", { documentId: selectedDoc.id, status: "password_required" });
          } else if (kind === "invalid") {
            await invoke("update_document_metadata_status", { documentId: selectedDoc.id, status: "invalid" });
          }
        } catch (err) {
          console.error("Failed to update document load status:", err);
        }
      }
    };

    loadPdfFile();
  }, [selectedDoc]);

  // Load and render page onto Canvas
  useEffect(() => {
    if (!pdfDoc) return;

    const renderPage = async () => {
      try {
        // Cancel ongoing render task
        if (renderTaskRef.current) {
          renderTaskRef.current.cancel();
        }

        const page = await pdfDoc.getPage(currentPageNum);
        const viewport = page.getViewport({ scale: zoomScale, rotation: pageRotation });

        const canvas = canvasRef.current;
        if (!canvas) return;
        
        const context = canvas.getContext("2d");
        if (!context) return;

        // Set dimensions taking into account device pixels
        const dpr = window.devicePixelRatio || 1;
        canvas.width = viewport.width * dpr;
        canvas.height = viewport.height * dpr;
        canvas.style.width = `${viewport.width}px`;
        canvas.style.height = `${viewport.height}px`;

        context.scale(dpr, dpr);

        const renderContext = {
          canvasContext: context,
          viewport: viewport,
          canvas: canvas,
        };

        const renderTask = page.render(renderContext);
        renderTaskRef.current = renderTask;
        await renderTask.promise;
        renderTaskRef.current = null;
        setRenderedViewport(viewport);
      } catch (e: any) {
        if (e.name !== "RenderingCancelledException") {
          console.error("PDF page render error:", e);
        }
      }
    };

    renderPage();
  }, [pdfDoc, currentPageNum, zoomScale, pageRotation]);

  // Crop drawing mouse listeners
  const handleMouseDown = (e: React.MouseEvent) => {
    if (!isCropMode || !pdfDoc || !containerRef.current) return;
    const rect = containerRef.current.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;

    setIsDragging(true);
    setCropStart({ x, y });
    setCropBox({ x, y, w: 0, h: 0 });
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (!isDragging || !cropStart || !containerRef.current) return;
    const rect = containerRef.current.getBoundingClientRect();
    const currentX = e.clientX - rect.left;
    const currentY = e.clientY - rect.top;

    const x = Math.min(cropStart.x, currentX);
    const y = Math.min(cropStart.y, currentY);
    const w = Math.abs(cropStart.x - currentX);
    const h = Math.abs(cropStart.y - currentY);

    setCropBox({ x, y, w, h });
  };
  const handleMouseUp = () => {
    setIsDragging(false);
  };

  const cancelCrop = () => {
    setIsCropMode(false);
    setCropBox(null);
    setCropStart(null);
    setNewQuestionTitle("");
  };

  // Crop executor and database preservation
  const handleConfirmCrop = async () => {
    if (!cropBox || !selectedDoc || !pdfDoc || !canvasRef.current || !containerRef.current) return;
    if (cropBox.w < 5 || cropBox.h < 5) {
      alert("选区太小，请重新选择较清晰的区域！");
      return;
    }

    try {
      setImportStatusText("正在生成高清裁剪图并保存...");
      const page = await pdfDoc.getPage(currentPageNum);

      // 1. Get current rendered viewport
      const currentViewport = page.getViewport({ scale: zoomScale, rotation: pageRotation });

      // 2. Convert CSS coordinates of selection box to normalized PDF coordinates using extracted module
      const normCoords = viewportRectToNormalizedPdfRect(currentViewport, cropBox);

      // 3. Render crop using our renderCrop function at scale = 2.0 with current user rotation
      const { tempCanvas, targetW, targetH } = await renderCrop(page, normCoords, pageRotation, 2.0);

      // 4. Convert temporary canvas output to binary bytes array using canvas.toBlob
      let format = "image/webp";
      let blob = await new Promise<Blob | null>((resolve) => tempCanvas.toBlob(resolve, format, 0.9));
      if (!blob) {
        format = "image/png";
        blob = await new Promise<Blob | null>((resolve) => tempCanvas.toBlob(resolve, format));
      }
      if (!blob) throw new Error("画布导出图片二进制失败");

      const arrayBuffer = await blob.arrayBuffer();
      const bytes = new Uint8Array(arrayBuffer);

      // 5. Invoke save card
      const questionTitle = newQuestionTitle.trim() !== "" ? newQuestionTitle.trim() : `错题截图 (页码 ${currentPageNum})`;
      await invoke("save_question_card", {
        documentId: selectedDoc.id,
        pageNumber: currentPageNum,
        cropX: normCoords.x,
        cropY: normCoords.y,
        cropWidth: normCoords.w,
        cropHeight: normCoords.h,
        pageRotation: pageRotation,
        title: questionTitle,
        imageBytes: Array.from(bytes),
        mimeType: format,
        width: Math.round(targetW),
        height: Math.round(targetH),
      });

      // 6. Reset crop selection and reload questions list
      cancelCrop();
      const questions = await invoke<QuestionCard[]>("get_question_cards", { documentId: selectedDoc.id });
      setDocQuestions(questions);
      setImportStatusText("错题截屏保存成功！");
    } catch (e: any) {
      console.error(e);
      const msg = e.userFriendlyMessage || JSON.stringify(e);
      alert(`保存错题截图失败: ${msg}`);
      setImportStatusText("保存失败。");
    }
  };

  // Jump to specific page and highlight crop selection
  const retryLoadSelectedDocument = () => {
    if (selectedDoc) {
      const doc = selectedDoc;
      setSelectedDoc(null);
      setTimeout(() => setSelectedDoc(doc), 0);
    }
  };

  const handleSelectQuestion = (q: QuestionCard) => {
    setSelectedQuestion(q);
    setCurrentPageNum(q.page_number);
    setPageRotation(q.page_rotation);

    // Set highlight coordinate mapping relative to rotated state
    setHighlightBox({
      x: q.crop_x,
      y: q.crop_y,
      w: q.crop_width,
      h: q.crop_height,
    });

    setIsHighlighting(true);
    
    // Automatically trigger highlight flash reduction fade
    setTimeout(() => {
      setIsHighlighting(false);
    }, 3000);
  };

  // Highlight box rendering coordinates mapping
  const renderHighlightOverlay = () => {
    if (!highlightBox || !renderedViewport || !containerRef.current) return null;

    const viewportRect = normalizedPdfRectToViewportRect(renderedViewport, highlightBox);

    // Map style directly using absolute CSS pixels
    const style: React.CSSProperties = {
      left: `${viewportRect.x}px`,
      top: `${viewportRect.y}px`,
      width: `${viewportRect.w}px`,
      height: `${viewportRect.h}px`,
    };

    return (
      <div 
        className={`absolute border-4 border-red-500 rounded bg-red-500/20 pointer-events-none transition-all duration-1000 ${
          isHighlighting ? "animate-pulse opacity-100 scale-100" : "opacity-40"
        }`} 
        style={style} 
      />
    );
  };

  return (
    <div className="app-container">
      {/* 1. Init View */}
      {!isInitialized ? (
        <div className="init-screen">
          <div className="init-card">
            <h1>研途库 YanTu Vault</h1>
            <p className="subtitle">Windows 本地考研错题管理软件</p>
            {initError && (
              <div className="error-box">
                <strong>初始化失败:</strong>
                <p>{initError}</p>
              </div>
            )}
            <div className="input-group">
              <label>选择或输入 Vault 资料库路径:</label>
              <input
                type="text"
                placeholder="默认使用系统 AppData"
                value={customVaultInput}
                onChange={(e) => setCustomVaultInput(e.target.value)}
              />
            </div>
            <div className="btn-row">
              <button className="btn btn-primary" onClick={() => doInitialize(customVaultInput)}>
                初始化并进入系统
              </button>
            </div>
          </div>
        </div>
      ) : (
        /* 2. Main Application Layout */
        <div className="main-layout">
          {/* Left Navigation and Lists */}
          <div className="sidebar">
            <div className="sidebar-header">
              <h2>研途库 Vault</h2>
              <div className="vault-badge" title={vaultPath}>
                路径: {vaultPath.length > 20 ? vaultPath.substring(0, 17) + "..." : vaultPath}
              </div>
            </div>

            <div className="sidebar-section">
              <div className="section-title">
                <span>PDF 资料库</span>
                <button className="btn-icon" onClick={handleSelectAndImportFile} title="导入 PDF (Ctrl+O)">
                  + 导入
                </button>
              </div>
              <div className="doc-list">
                {documents.length === 0 ? (
                  <p className="empty-text">无资料，请点击导入按钮</p>
                ) : (
                  documents.map((doc) => (
                    <div
                      key={doc.id}
                      className={`doc-item ${selectedDoc?.id === doc.id ? "active" : ""}`}
                      onClick={() => handleSelectDoc(doc)}
                    >
                      <div className="doc-title">
                        {doc.title}
                        {doc.import_status === "missing" && (
                          <span className="missing-badge" style={{ color: "#ff4d4f", fontSize: "0.8em", marginLeft: "8px", fontWeight: "bold" }}>
                            (文件缺失)
                          </span>
                        )}
                      </div>
                      <div className="doc-meta">大小: {(doc.file_size / 1024 / 1024).toFixed(2)} MB</div>
                    </div>
                  ))
                )}
              </div>
            </div>

            <div className="sidebar-section">
              <div className="section-title">已存错题 ({docQuestions.length})</div>
              <div className="question-list">
                {docQuestions.length === 0 ? (
                  <p className="empty-text">当前文档无截图，可在右侧阅读器内框选截图保存</p>
                ) : (
                  docQuestions.map((q) => {
                    const imageUrl = q.absolute_path ? convertFileSrc(q.absolute_path) : "";
                    return (
                      <div
                        key={q.id}
                        className={`question-item ${selectedQuestion?.id === q.id ? "active" : ""}`}
                        onClick={() => handleSelectQuestion(q)}
                      >
                        <div className="question-title">{q.title}</div>
                        <div className="question-meta">页码: {q.page_number} | 旋转: {q.page_rotation}°</div>
                        {imageUrl ? (
                          <div className="question-thumbnail-container" style={{ marginTop: "8px" }}>
                            <img
                              src={imageUrl}
                              alt={q.title}
                              className="question-thumbnail"
                              style={{ maxWidth: "100%", maxHeight: "100px", objectFit: "contain", borderRadius: "4px", border: "1px solid #444", display: "block" }}
                            />
                          </div>
                        ) : (
                          <div className="thumbnail-missing" style={{ marginTop: "8px", fontSize: "0.85em", color: "#999" }}>缩略图缺失</div>
                        )}
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          </div>

          {/* Right PDF Reader Split-pane */}
          <div className="content-pane">
            {selectedDoc ? (
              <div className="pdf-reader">
                {/* PDF Reader Toolbar */}
                <div className="reader-toolbar">
                  <div className="toolbar-left">
                    <h3>{selectedDoc.title}</h3>
                    {importStatusText && <span className="status-text">{importStatusText}</span>}
                  </div>
                  <div className="toolbar-actions">
                    <button
                      className={`btn btn-secondary ${isCropMode ? "btn-active" : ""}`}
                      onClick={() => setIsCropMode((prev) => !prev)}
                      title="框选截图 (Ctrl+Shift+X)"
                    >
                      {isCropMode ? "取消框选" : "框选截图"}
                    </button>
                    <div className="separator" />
                    <button className="btn btn-secondary" onClick={() => changePage(-1)} disabled={currentPageNum <= 1}>
                      上一页
                    </button>
                    <span className="page-indicator">
                      {currentPageNum} / {totalPages}
                    </span>
                    <button
                      className="btn btn-secondary"
                      onClick={() => changePage(1)}
                      disabled={currentPageNum >= totalPages}
                    >
                      下一页
                    </button>
                    <div className="separator" />
                    <button className="btn btn-secondary" onClick={() => zoomAdjust(-0.1)} title="缩小 (Ctrl+-)">
                      缩小
                    </button>
                    <span className="zoom-text">{Math.round(zoomScale * 100)}%</span>
                    <button className="btn btn-secondary" onClick={() => zoomAdjust(0.1)} title="放大 (Ctrl+=)">
                      放大
                    </button>
                    <button className="btn btn-secondary" onClick={rotatePage} title="旋转 (90°)">
                      旋转
                    </button>
                  </div>
                </div>

                {/* PDF rendering frame */}
                <div className="pdf-viewport">
                  {isCropMode && (
                    <div className="crop-tip">
                      进入截题模式：按住鼠标左键并在PDF页面内拖动。Esc退出，确认后保存。
                    </div>
                  )}

                  {pdfLoadErrorKind && (
                    <div className="error-box" role="alert" style={{ marginBottom: "12px" }}>
                      <strong>{getPdfLoadErrorMessage(pdfLoadErrorKind)}</strong>
                      {(pdfLoadErrorKind === "worker_error" || pdfLoadErrorKind === "temporary" || pdfLoadErrorKind === "unknown") && (
                        <button className="btn btn-secondary" onClick={retryLoadSelectedDocument} style={{ marginLeft: "12px" }}>重新加载</button>
                      )}
                    </div>
                  )}

                  <div 
                    ref={containerRef}
                    className="canvas-container"
                    style={{ position: "relative", display: "inline-block" }}
                    onMouseDown={handleMouseDown}
                    onMouseMove={handleMouseMove}
                    onMouseUp={handleMouseUp}
                  >
                    <canvas ref={canvasRef} className="pdf-canvas" />

                    {/* Crop dragging box visual overlay */}
                    {isCropMode && cropBox && (
                      <div
                        className="crop-selection-box"
                        style={{
                          left: `${cropBox.x}px`,
                          top: `${cropBox.y}px`,
                          width: `${cropBox.w}px`,
                          height: `${cropBox.h}px`,
                        }}
                      />
                    )}

                    {/* Jump highlight visual overlay */}
                    {renderHighlightOverlay()}
                  </div>

                  {/* Crop Save Editor Modal (Visible only after selection box exists in crop mode) */}
                  {isCropMode && cropBox && cropBox.w > 10 && !isDragging && (
                    <div className="crop-editor-panel">
                      <h4>保存错题卡片</h4>
                      <input
                        type="text"
                        placeholder="输入错题标题 (选填)"
                        value={newQuestionTitle}
                        onChange={(e) => setNewQuestionTitle(e.target.value)}
                      />
                      <div className="btn-row">
                        <button className="btn btn-primary" onClick={handleConfirmCrop}>
                          保存截图
                        </button>
                        <button className="btn btn-secondary" onClick={cancelCrop}>
                          取消
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            ) : (
              <div className="empty-viewport">
                <h2>请在左侧选择或导入一份 PDF 资料开始学习</h2>
                <button className="btn btn-primary" onClick={handleSelectAndImportFile}>
                  立即导入 PDF
                </button>
                <div className="shortcut-tips">
                  <p><strong>快捷键提示:</strong></p>
                  <ul>
                    <li>导入文档: <code>Ctrl + O</code></li>
                    <li>框选错题: <code>Ctrl + Shift + X</code></li>
                    <li>取消截图: <code>Esc</code></li>
                    <li>翻页: <code>PageUp / PageDown</code></li>
                    <li>缩放: <code>Ctrl + + / -</code></li>
                  </ul>
                </div>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
