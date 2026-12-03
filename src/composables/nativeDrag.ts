/**
 * Starting a drag that the OS owns, so local files can be dropped into other
 * applications (a browser's upload area, a chat window, a file manager…).
 *
 * In-app drags are pointer-event drags (see useFileDrag). Once such a drag
 * leaves the window it is handed over to the OS here: the plugin begins a
 * native drag session carrying the file paths while the mouse button is still
 * held down.
 */

/** 1x1 transparent PNG: some platforms refuse a drag without an image. */
const BLANK_ICON =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';

/** The picture that follows the cursor: a file card, with a count when several. */
export const dragIcon = (count: number): string => {
  try {
    const size = 64;
    const canvas = document.createElement('canvas');
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext('2d');
    if (!ctx) return BLANK_ICON;
    ctx.fillStyle = '#744791';
    ctx.beginPath();
    ctx.roundRect(10, 4, 38, 50, 5);
    ctx.fill();
    ctx.fillStyle = 'rgba(255,255,255,0.9)';
    for (const y of [18, 27, 36]) ctx.fillRect(17, y, 24, 3);
    if (count > 1) {
      ctx.fillStyle = '#ef4444';
      ctx.beginPath();
      ctx.arc(46, 46, 14, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = '#ffffff';
      ctx.font = 'bold 16px sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(count > 99 ? '99+' : String(count), 46, 47);
    }
    return canvas.toDataURL('image/png');
  } catch {
    return BLANK_ICON;
  }
};

/**
 * Begin an OS drag of these absolute local paths. Resolves once the drag has
 * started (not when it ends). Rejects when the OS refuses to start it.
 */
export const startNativeDrag = async (paths: string[]): Promise<void> => {
  if (paths.length === 0) return;
  const { startDrag } = await import('@crabnebula/tauri-plugin-drag');
  await startDrag({ item: paths, icon: dragIcon(paths.length), mode: 'copy' });
};

/** True when the pointer is outside the app window (button still held down). */
export const isOutsideWindow = (x: number, y: number): boolean =>
  x <= 0 || y <= 0 || x >= window.innerWidth - 1 || y >= window.innerHeight - 1;
