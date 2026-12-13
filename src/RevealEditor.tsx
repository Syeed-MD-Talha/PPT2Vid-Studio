import React, { useEffect, useState } from "react";
import { Layers3, Play, RefreshCw } from "lucide-react";
import type { Slide } from "./types";
export type StageSelection = { segment_id: string; element_ids: string[] };
export default function RevealEditor({
  slide,
  locked,
  onBuild,
  onReset,
}: {
  slide: Slide;
  locked: boolean;
  onBuild: (groups: StageSelection[]) => void;
  onReset: () => void;
}) {
  const [groups, setGroups] = useState<StageSelection[]>([]);
  useEffect(
    () =>
      setGroups(
        slide.segments.map((s) => ({
          segment_id: s.id,
          element_ids:
            slide.reveal_stages?.find((r) => r.segment_id === s.id)
              ?.element_ids || [],
        })),
      ),
    [slide.id, slide.segments, slide.reveal_stages],
  );
  const eligible = slide.elements.filter(
    (e) => ["sp", "pic", "cxnSp"].includes(e.kind) && e.bbox,
  );
  if (!eligible.length)
    return (
      <div className="info-box">
        This page stays flat. Progressive reveals require supported individual
        PPTX shapes, text, images or connectors. Groups and PDF pages keep their
        original raster.
      </div>
    );
  if (slide.segments.length > 8 || !slide.segments.length)
    return (
      <div className="info-box">
        Use 1–8 narration segments to build progressive states for this slide.
      </div>
    );
  return (
    <details className="reveal-editor">
      <summary>
        <Layers3 size={15} />
        Progressive objects <span>EXPERIMENTAL</span>
      </summary>
      <p>
        Choose which objects first appear with each narration segment. Future
        selected objects are removed from earlier slide states. Unselected
        content stays visible.
      </p>
      {slide.segments.map((segment, i) => (
        <details key={segment.id} className="reveal-step">
          <summary>
            {i + 1}. {segment.text.slice(0, 45)}
            {segment.text.length > 45 ? "…" : ""}
            <small>{groups[i]?.element_ids.length || 0} objects</small>
          </summary>
          {eligible.map((e) => (
            <label key={e.id}>
              <input
                type="checkbox"
                disabled={
                  locked ||
                  groups.some((g, j) => j !== i && g.element_ids.includes(e.id))
                }
                checked={groups[i]?.element_ids.includes(e.id) || false}
                onChange={(ev) =>
                  setGroups((current) =>
                    current.map((g, j) =>
                      j !== i
                        ? g
                        : {
                            ...g,
                            element_ids: ev.target.checked
                              ? [...g.element_ids, e.id]
                              : g.element_ids.filter((id) => id !== e.id),
                          },
                    ),
                  )
                }
              />
              <span>{e.text.trim() || `${e.kind} · ${e.id}`}</span>
            </label>
          ))}
        </details>
      ))}
      <button
        className="secondary full"
        disabled={locked || !groups.some((g) => g.element_ids.length)}
        onClick={() => onBuild(groups)}
      >
        <Play size={14} />
        Build clean reveal states
      </button>
      {!!slide.reveal_stages?.length && (
        <>
          <div className="model-state">
            {slide.reveal_stages.length} clean states saved
          </div>
          <button
            className="text-button full"
            disabled={locked}
            onClick={onReset}
          >
            <RefreshCw size={12} />
            Return to original flat slide
          </button>
        </>
      )}
    </details>
  );
}
