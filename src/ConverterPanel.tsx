import { useEffect, useRef, useState } from "react";
import { Check, Download } from "lucide-react";
import { api } from "./api";
import type { ConverterStatus } from "./types";

const mb = (n: number) => Math.round(n / 1e6) + " MB";

/** Shows whether PowerPoint files can be rendered, and offers a one-time download. */
export default function ConverterPanel({
  locked = false,
  onChange,
}: {
  locked?: boolean;
  onChange?: () => void;
}) {
  const [status, setStatus] = useState<ConverterStatus | null>(null);
  const [error, setError] = useState("");
  const wasDownloading = useRef(false);
  useEffect(() => {
    let live = true;
    const poll = () =>
      void api
        .converterStatus()
        .then((next) => {
          if (!live) return;
          setStatus(next);
          if (wasDownloading.current && !next.downloading && next.available)
            onChange?.();
          wasDownloading.current = next.downloading;
        })
        .catch(() => undefined);
    poll();
    const timer = setInterval(poll, 1000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, []);
  if (!status) return null;
  if (status.available)
    return (
      <small className="field-hint converter-ready">
        <Check size={12} /> PowerPoint converter ready. PDF always works too.
      </small>
    );
  return (
    <div className="local-model converter-panel">
      {status.downloading ? (
        <>
          <progress
            value={
              status.phase === "downloading" ? status.downloaded : undefined
            }
            max={status.total}
          />
          <small className="field-hint">
            {status.phase === "downloading"
              ? `Downloading the converter… ${mb(status.downloaded)} of ${mb(status.total)}`
              : status.phase === "verifying"
                ? "Checking the download…"
                : "Unpacking the converter. This takes a minute or two…"}
          </small>
          {status.phase === "downloading" && (
            <button
              className="secondary"
              onClick={() => void api.converterCancel()}
            >
              Cancel
            </button>
          )}
        </>
      ) : (
        <>
          <button
            className="secondary"
            disabled={locked}
            onClick={() => {
              setError("");
              void api
                .converterDownload()
                .then(() => api.converterStatus().then(setStatus))
                .catch((e) => setError(String(e)));
            }}
          >
            <Download size={15} />
            Download PowerPoint converter
          </button>
          <small className="field-hint">
            PowerPoint (.pptx) files need a free one-time converter
            (LibreOffice, {mb(status.total)} to download, about 1.5 GB once
            unpacked, kept inside this app). PDF files need nothing.
          </small>
        </>
      )}
      {(status.error || error) && (
        <div className="info-box" role="alert">
          {status.error || error}
        </div>
      )}
    </div>
  );
}
