import { useReactFlow } from '@xyflow/react';
import { Maximize, Minimize } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { MouseEvent } from 'react';
import { useAnnounce } from './Announcer';

/** Refit only on an explicit full-screen change, including the browser's Escape shortcut. */
export function GraphFullscreen() {
  const flow = useReactFlow();
  const button = useRef<HTMLButtonElement>(null);
  const [expanded, setExpanded] = useState(false);
  const announce = useAnnounce();
  useEffect(() => {
    const canvas = button.current?.closest('.wf-canvas, .rn-canvas');
    if (!canvas) return;
    let frame = 0;
    function change() {
      const active = document.fullscreenElement === canvas;
      setExpanded(active);
      if (!active) button.current?.focus({ preventScroll: true });
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => void flow.fitView({ padding: 0.08, maxZoom: 1, duration: 0 }));
    }
    canvas.addEventListener('fullscreenchange', change);
    return () => {
      canvas.removeEventListener('fullscreenchange', change);
      cancelAnimationFrame(frame);
    };
  }, [flow]);
  if (!document.fullscreenEnabled) return null;
  const toggle = async (event: MouseEvent<HTMLButtonElement>) => {
    const canvas = event.currentTarget.closest('.wf-canvas, .rn-canvas');
    if (!canvas) return;
    try {
      if (document.fullscreenElement === canvas) await document.exitFullscreen();
      else await canvas.requestFullscreen();
    } catch {
      announce('The browser could not change full screen. Use the zoom and fit controls instead.');
    }
  };
  const label = expanded ? 'Exit full screen' : 'Enter full screen';
  const Icon = expanded ? Minimize : Maximize;
  return <button ref={button} type="button" className="react-flow__controls-button graph-fullscreen"
    onClick={event => void toggle(event)} aria-label={label} title={label}><Icon size={16} aria-hidden="true" /></button>;
}
