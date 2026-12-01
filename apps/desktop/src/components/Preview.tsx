import { useEffect, useState } from "react";
import { fileSrc, formatDuration, type AssetView } from "../api";
import { useI18n } from "../i18n";

const BLOB_LIMIT = 512 * 1024 * 1024;

type Props = { asset: AssetView | null; onReady?: (a: AssetView) => void; onError?: (a: AssetView) => void };

export function Preview({ asset, onReady, onError }: Props) {
  const { t } = useI18n();
  const [failed, setFailed] = useState<{ id: string; unsupported: boolean } | null>(null);
  const [blob, setBlob] = useState<{ id: string; url: string } | null>(null);
  useEffect(() => () => void (blob && URL.revokeObjectURL(blob.url)), [blob]);
  if (!asset) return <div className="preview preview-empty">{t("preview.empty")}</div>;
  const src = blob?.id === asset.id ? blob.url : fileSrc(asset.path);
  const m = asset.media;
  const broken = failed?.id === asset.id;
  // MEDIA_ERR_SRC_NOT_SUPPORTED (4): the WebView has no decoder for this format; anything else: unreadable.
  const fail = (e: { currentTarget: EventTarget }) => {
    const el = e.currentTarget as HTMLMediaElement;
    const unsupported = el.error?.code === 4;
    // Linux WebKitGTK cannot stream media from the asset:// scheme (GStreamer has no handler for it);
    // load moderate files into a blob instead. Windows (WebView2) never takes this path.
    if (unsupported && blob?.id !== asset.id && navigator.userAgent.includes("Linux") && asset.size < BLOB_LIMIT) {
      const id = asset.id;
      fetch(src)
        .then((r) => (r.ok ? r.blob() : Promise.reject(r.status)))
        .then((b) => setBlob({ id, url: URL.createObjectURL(b) }))
        .catch(() => {
          setFailed({ id, unsupported: true });
          onError?.(asset);
        });
      return;
    }
    setFailed({ id: asset.id, unsupported });
    onError?.(asset);
  };
  const ready = () => onReady?.(asset);
  return (
    <div className="preview">
      <div className="stage">
        {broken ? (
          <div className="preview-fallback">
            {asset.thumbnail && <img src={fileSrc(asset.thumbnail)} alt="" />}
            <p className="hint">
              {failed?.unsupported
                ? t("preview.unsupported", { codec: [m.video_codec, m.audio_codec].filter(Boolean).join(" + ") || m.kind })
                : t("preview.missing")}
            </p>
          </div>
        ) : m.kind === "video" ? (
          <video key={asset.id} src={src} controls preload="metadata" onError={fail} onLoadedData={ready} data-testid="preview-video" />
        ) : m.kind === "image" ? (
          <img key={asset.id} src={src} alt={asset.file_name} onError={() => { setFailed({ id: asset.id, unsupported: false }); onError?.(asset); }} onLoad={ready} />
        ) : (
          <div className="audio-stage">
            <span className="thumb-icon">🎵</span>
            <audio key={asset.id} src={src} controls onError={fail} onLoadedData={ready} />
          </div>
        )}
      </div>
      <dl className="meta">
        <dt>{asset.file_name}</dt>
        <dd>
          {[
            t(`kind.${m.kind}`),
            m.width && m.height ? `${m.width}×${m.height}` : null,
            m.fps ? `${(m.fps.num / m.fps.den).toFixed(m.fps.den === 1 ? 0 : 2)} fps${m.vfr ? " (VFR)" : ""}` : null,
            formatDuration(m.duration_ticks) || null,
            m.video_codec,
            m.audio_codec ? `${m.audio_codec}${m.channels ? ` ${m.channels}ch` : ""}` : null,
          ]
            .filter(Boolean)
            .join(" · ")}
        </dd>
      </dl>
    </div>
  );
}
