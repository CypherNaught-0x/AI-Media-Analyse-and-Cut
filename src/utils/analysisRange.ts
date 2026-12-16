// The part of a recording the analysis runs on: a start and end in seconds of
// the original timeline. Suggested from the leading and trailing silence, then
// fine-tuned by the user before transcription starts.
import type { SegmentOffset, SilenceInterval } from '../types';

export interface AnalysisRange {
    start: number;
    end: number;
}

/** Shortest range the editor allows. */
export const MIN_RANGE_SECONDS = 1;
/** Frame rate assumed when the media has no video stream (or none was probed). */
export const FALLBACK_FPS = 25;
/** A silence this close to the file's edge counts as leading/trailing silence. */
const EDGE_TOLERANCE_SECONDS = 0.5;
/** Kept between the suggested cut and the first/last sound, so no word is clipped. */
const SPEECH_PADDING_SECONDS = 0.3;
/** Arrow keys held this long switch from single frames to continuous scrubbing. */
export const HOLD_DELAY_MS = 300;
const HOLD_RAMP_STEP_MS = 750;
const HOLD_MAX_SPEED = 16;

export function wholeFile(duration: number): AnalysisRange {
    return { start: 0, end: Math.max(0, duration) };
}

/**
 * Where the recording's sound starts and stops: the end of a silence at the
 * very start and the start of one at the very end, each padded a little
 * towards the sound. Falls back to the whole file when nothing is left.
 */
export function suggestAnalysisRange(silences: SilenceInterval[], duration: number): AnalysisRange {
    const sorted = [...silences].sort((a, b) => a.start - b.start);
    let start = 0;
    let end = duration;

    const leading = sorted.find((s) => s.start <= EDGE_TOLERANCE_SECONDS);
    if (leading) start = Math.max(0, leading.end - SPEECH_PADDING_SECONDS);

    const trailing = [...sorted].reverse().find((s) => s.end >= duration - EDGE_TOLERANCE_SECONDS);
    if (trailing && trailing !== leading) {
        end = Math.min(duration, trailing.start + SPEECH_PADDING_SECONDS);
    }

    return end - start >= MIN_RANGE_SECONDS ? { start, end } : wholeFile(duration);
}

export function isWholeFile(range: AnalysisRange, duration: number): boolean {
    return range.start <= 0.001 && range.end >= duration - 0.001;
}

/** Nearest frame boundary. */
export function snapToFrame(seconds: number, fps: number): number {
    return Math.round(seconds * fps) / fps;
}

/** `frames` frames away from the frame nearest `seconds`. */
export function stepFrames(seconds: number, fps: number, frames: number): number {
    return (Math.round(seconds * fps) + frames) / fps;
}

/**
 * Moves one end of `range` to `seconds`, keeping it inside the file and at
 * least [`MIN_RANGE_SECONDS`] away from the other end.
 */
export function moveRangeEdge(
    range: AnalysisRange,
    edge: 'start' | 'end',
    seconds: number,
    duration: number,
): AnalysisRange {
    if (edge === 'start') {
        const max = Math.max(0, range.end - MIN_RANGE_SECONDS);
        return { ...range, start: Math.min(Math.max(seconds, 0), max) };
    }
    const min = Math.min(duration, range.start + MIN_RANGE_SECONDS);
    return { ...range, end: Math.max(Math.min(seconds, duration), min) };
}

/**
 * Scrub speed, in seconds of media per second, after an arrow key has been
 * held for `heldMs`: nothing during the initial single-frame step, then real
 * time, doubling every 0.75 s up to 16x.
 */
export function holdScrubSpeed(heldMs: number): number {
    if (heldMs < HOLD_DELAY_MS) return 0;
    const doublings = Math.floor((heldMs - HOLD_DELAY_MS) / HOLD_RAMP_STEP_MS);
    return Math.min(HOLD_MAX_SPEED, 2 ** doublings);
}

/** `H:MM:SS:FF` (frames), the hours only when the media is that long. */
export function formatTimecode(seconds: number, fps: number, withHours: boolean): string {
    const rate = Math.max(1, Math.round(fps));
    const totalFrames = Math.max(0, Math.round(seconds * fps));
    const frames = totalFrames % rate;
    const wholeSeconds = Math.floor(totalFrames / rate);
    const h = Math.floor(wholeSeconds / 3600);
    const m = Math.floor((wholeSeconds % 3600) / 60);
    const s = wholeSeconds % 60;
    const pad = (n: number) => String(n).padStart(2, '0');
    const clock = withHours ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
    return `${clock}:${pad(frames)}`;
}

/**
 * The silence-offset table for audio cut to start at `rangeStart`: every
 * entry also adds the cut-off beginning back, so timestamps land on the
 * original timeline.
 */
export function shiftOffsets(offsets: SegmentOffset[], rangeStart: number): SegmentOffset[] {
    const table = offsets.length > 0 ? offsets : [{ min_time: 0, offset: 0 }];
    return table.map((entry) => ({ ...entry, offset: entry.offset + rangeStart }));
}

/** A stored range, or null when it is missing or malformed. */
export function normalizeAnalysisRange(value: unknown): AnalysisRange | null {
    if (!value || typeof value !== 'object') return null;
    const { start, end } = value as Record<string, unknown>;
    if (typeof start !== 'number' || typeof end !== 'number') return null;
    if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || end <= start) {
        return null;
    }
    return { start, end };
}
