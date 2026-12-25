/**
 * Records what the drawing canvases show into a video file, with nothing but the browser's own
 * MediaRecorder: the layers are stacked on a hidden canvas each frame, with the caption written on top.
 */

export interface RecordingScene {
  /** The canvases to stack, bottom first. They may differ in size; each fills the frame. */
  layers: () => (HTMLCanvasElement | null | undefined)[];
  /** Drawn over the layers, in pixels of the page. */
  over?: (context: CanvasRenderingContext2D) => void;
  caption: () => string;
  background: string;
}

export interface Recording {
  /** Ends the recording and returns the video. */
  stop: () => Promise<{ blob: Blob; extension: 'webm' | 'mp4' }>;
}

// VP8 first: it encodes as it goes, while VP9 holds frames back and can leave a short recording empty.
const TYPES = ['video/webm;codecs=vp8', 'video/webm;codecs=vp9', 'video/webm', 'video/mp4'];

export const videoType = (): string | null =>
  typeof MediaRecorder === 'undefined' ? null : TYPES.find((type) => MediaRecorder.isTypeSupported(type)) ?? null;

export function startRecording(scene: RecordingScene): Recording {
  const type = videoType();
  // The drawing itself (on top) sets the size; what lies under it is stretched to fit.
  const base = scene.layers().filter((layer) => layer).at(-1);
  if (!type || !base) throw new Error('This browser cannot record video');
  const frame = document.createElement('canvas');
  // Encoders want even sizes.
  frame.width = base.width - (base.width % 2);
  frame.height = base.height - (base.height % 2);
  const context = frame.getContext('2d')!;
  const scale = frame.width / Math.max(1, base.clientWidth);
  let handle = 0;
  const paint = () => {
    context.fillStyle = scene.background;
    context.fillRect(0, 0, frame.width, frame.height);
    for (const layer of scene.layers()) if (layer?.width) context.drawImage(layer, 0, 0, frame.width, frame.height);
    if (scene.over) {
      context.save();
      context.scale(scale, scale);
      scene.over(context);
      context.restore();
    }
    const caption = scene.caption();
    if (caption) {
      context.font = `${Math.round(18 * scale)}px system-ui, sans-serif`;
      context.textAlign = 'center';
      context.textBaseline = 'middle';
      context.fillStyle = '#ffffff';
      context.shadowColor = '#000000';
      context.shadowBlur = 8 * scale;
      context.fillText(caption, frame.width / 2, frame.height - 36 * scale, frame.width - 32 * scale);
      context.shadowBlur = 0;
    }
    handle = requestAnimationFrame(paint);
  };
  paint();
  const stream = frame.captureStream(30);
  const recorder = new MediaRecorder(stream, { mimeType: type, videoBitsPerSecond: 8_000_000 });
  const chunks: Blob[] = [];
  let begun = () => {};
  const pictures = new Promise<void>((resolve) => { begun = resolve; });
  recorder.ondataavailable = (event) => {
    if (event.data.size) chunks.push(event.data);
    // A single byte comes ahead of the first picture.
    if (event.data.size > 1) begun();
  };
  recorder.start(250);
  return {
    // An encoder stopped while it is still starting gives nothing, so the last frame is held until it has given a picture.
    stop: () => Promise.race([pictures, new Promise((resolve) => setTimeout(resolve, 5000))]).then(() => new Promise((resolve) => {
      recorder.onstop = () => {
        cancelAnimationFrame(handle);
        stream.getTracks().forEach((track) => track.stop());
        resolve({ blob: new Blob(chunks, { type }), extension: type.startsWith('video/mp4') ? 'mp4' : 'webm' });
      };
      recorder.stop();
    })),
  };
}
