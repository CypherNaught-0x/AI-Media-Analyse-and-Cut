import { describe, expect, it } from 'vitest';
import type { SilenceInterval } from '../../types';
import {
    formatTimecode,
    holdScrubSpeed,
    isWholeFile,
    moveRangeEdge,
    normalizeAnalysisRange,
    shiftOffsets,
    snapToFrame,
    stepFrames,
    suggestAnalysisRange,
} from '../analysisRange';
import { adjustSegmentsWithOffsets } from '../transcriptOffsets';

const silence = (start: number, end: number): SilenceInterval => ({
    start,
    end,
    duration: end - start,
});

describe('suggestAnalysisRange', () => {
    it('starts where the leading silence ends and ends where the trailing one starts', () => {
        const range = suggestAnalysisRange(
            [silence(0, 12), silence(30, 32), silence(580, 600)],
            600,
        );
        expect(range.start).toBeCloseTo(11.7);
        expect(range.end).toBeCloseTo(580.3);
    });

    it('keeps the whole file when sound runs from edge to edge', () => {
        expect(suggestAnalysisRange([silence(30, 32)], 600)).toEqual({ start: 0, end: 600 });
    });

    it('ignores the silence order the detector returned', () => {
        const range = suggestAnalysisRange([silence(590, 600), silence(0.2, 5)], 600);
        expect(range.start).toBeCloseTo(4.7);
        expect(range.end).toBeCloseTo(590.3);
    });

    it('falls back to the whole file when the recording is silent throughout', () => {
        expect(suggestAnalysisRange([silence(0, 600)], 600)).toEqual({ start: 0, end: 600 });
    });
});

describe('frame helpers', () => {
    it('snaps to and steps between frame boundaries', () => {
        expect(snapToFrame(1.013, 25)).toBeCloseTo(1.0);
        expect(stepFrames(1.013, 25, 1)).toBeCloseTo(1.04);
        expect(stepFrames(1.0, 25, -1)).toBeCloseTo(0.96);
    });

    it('formats timecodes with frames', () => {
        expect(formatTimecode(65.48, 25, false)).toBe('01:05:12');
        expect(formatTimecode(3723.04, 25, true)).toBe('1:02:03:01');
    });
});

describe('moveRangeEdge', () => {
    const range = { start: 10, end: 20 };

    it('keeps the start inside the file and before the end', () => {
        expect(moveRangeEdge(range, 'start', -5, 100).start).toBe(0);
        expect(moveRangeEdge(range, 'start', 25, 100).start).toBe(19);
    });

    it('keeps the end inside the file and after the start', () => {
        expect(moveRangeEdge(range, 'end', 150, 100).end).toBe(100);
        expect(moveRangeEdge(range, 'end', 5, 100).end).toBe(11);
    });

    it('recognises the whole file', () => {
        expect(isWholeFile({ start: 0, end: 100 }, 100)).toBe(true);
        expect(isWholeFile(range, 100)).toBe(false);
    });
});

describe('holdScrubSpeed', () => {
    it('waits out the single-frame step, then ramps up and caps', () => {
        expect(holdScrubSpeed(100)).toBe(0);
        expect(holdScrubSpeed(300)).toBe(1);
        expect(holdScrubSpeed(1100)).toBe(2);
        expect(holdScrubSpeed(60_000)).toBe(16);
    });
});

describe('shiftOffsets', () => {
    it('maps timestamps from range-local, silence-trimmed time onto the original timeline', () => {
        // Range starts at 100s; within it, 5s of silence at 10s..15s were removed.
        const offsets = shiftOffsets(
            [
                { min_time: 0, offset: 0 },
                { min_time: 10, offset: 5 },
            ],
            100,
        );
        const [segment] = adjustSegmentsWithOffsets(
            [{ start: '00:12.000', end: '00:14.000', speaker: 'Speaker 1', text: 'hi' }],
            offsets,
        );
        expect(segment.start).toBe('01:57.000');
        expect(segment.end).toBe('01:59.000');
    });

    it('turns an empty table into a plain shift', () => {
        expect(shiftOffsets([], 42)).toEqual([{ min_time: 0, offset: 42 }]);
    });
});

describe('normalizeAnalysisRange', () => {
    it('accepts a valid range and rejects malformed ones', () => {
        expect(normalizeAnalysisRange({ start: 1, end: 2 })).toEqual({ start: 1, end: 2 });
        expect(normalizeAnalysisRange({ start: 2, end: 1 })).toBeNull();
        expect(normalizeAnalysisRange({ start: '1', end: 2 })).toBeNull();
        expect(normalizeAnalysisRange(null)).toBeNull();
    });
});
