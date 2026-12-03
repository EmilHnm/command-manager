/**
 * Maths for drag-to-select ("rubber band") in a list of equally wide rows.
 * Kept free of the DOM so it can be checked on its own: FilesPane measures the
 * rows and the pointer, this decides what the band touches and how far to
 * scroll.
 *
 * All Y values are in the list's scrolled content space (what `offsetTop`
 * returns), not in viewport pixels, so the band keeps covering the same rows
 * while the list scrolls under a still pointer.
 */

export interface RowBox {
  key: string;
  top: number;
  bottom: number;
}

/** Keys of the rows the band between `y1` and `y2` overlaps (edges touching do not count). */
export const rowsInBand = (rows: RowBox[], y1: number, y2: number): string[] => {
  const top = Math.min(y1, y2);
  const bottom = Math.max(y1, y2);
  return rows.filter((row) => row.bottom > top && row.top < bottom).map((row) => row.key);
};

/** Band before it counts as a drag: a plain click must not select by accident. */
export const BAND_THRESHOLD = 4;

export const exceedsThreshold = (dx: number, dy: number) => Math.hypot(dx, dy) >= BAND_THRESHOLD;

/**
 * How far to scroll per frame while the pointer is near (or beyond) the top
 * or bottom of the visible list: negative scrolls up, positive scrolls down.
 * Speeds up the further past the edge the pointer is.
 */
export const edgeScrollStep = (
  pointerY: number,
  viewTop: number,
  viewBottom: number,
  margin = 28,
  maxStep = 22
): number => {
  if (pointerY < viewTop + margin) {
    const depth = Math.min(viewTop + margin - pointerY, margin * 2);
    return -Math.max(1, Math.round((depth / (margin * 2)) * maxStep));
  }
  if (pointerY > viewBottom - margin) {
    const depth = Math.min(pointerY - (viewBottom - margin), margin * 2);
    return Math.max(1, Math.round((depth / (margin * 2)) * maxStep));
  }
  return 0;
};

/**
 * The selection while a band is active. With a modifier the band adds to what
 * was selected before the drag; without one it replaces it.
 */
export const bandSelection = (
  hit: string[],
  before: ReadonlySet<string>,
  additive: boolean
): Set<string> => (additive ? new Set([...before, ...hit]) : new Set(hit));
