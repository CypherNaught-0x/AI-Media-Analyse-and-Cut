import { afterEach, describe, expect, it, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { nextTick } from 'vue';
import RangeTrimDialog from '../RangeTrimDialog.vue';

vi.mock('@tauri-apps/api/core', () => ({
    convertFileSrc: (path: string) => path,
}));

function mountDialog() {
    return mount(RangeTrimDialog, {
        props: {
            open: true,
            teleport: false,
            mediaPath: '/media/talk.mp4',
            hasVideo: true,
            duration: 600,
            fps: 25,
            initialRange: { start: 10, end: 590 },
            suggestedRange: { start: 10, end: 590 },
            silences: [],
        },
        attachTo: document.body,
    });
}

const press = (key: string, init: KeyboardEventInit = {}) =>
    window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, ...init }));
const release = (key: string) =>
    window.dispatchEvent(new KeyboardEvent('keyup', { key, bubbles: true }));

function confirmedRange(wrapper: ReturnType<typeof mountDialog>) {
    press('Enter');
    const events = wrapper.emitted('confirm');
    return events![events!.length - 1][0] as { start: number; end: number };
}

describe('RangeTrimDialog', () => {
    afterEach(() => {
        vi.useRealTimers();
        document.body.innerHTML = '';
    });

    it('steps the selected cut one frame per arrow press', async () => {
        const wrapper = mountDialog();
        press('ArrowRight');
        release('ArrowRight');
        press('ArrowRight');
        release('ArrowRight');
        await nextTick();
        expect(confirmedRange(wrapper).start).toBeCloseTo(10.08);
        wrapper.unmount();
    });

    it('moves a second with Shift and switches to the end with O', async () => {
        const wrapper = mountDialog();
        press('o');
        press('ArrowLeft', { shiftKey: true });
        await nextTick();
        const range = confirmedRange(wrapper);
        expect(range.start).toBe(10);
        expect(range.end).toBeCloseTo(589);
        wrapper.unmount();
    });

    it('scrubs while an arrow is held and lands on a frame', async () => {
        vi.useFakeTimers({
            toFake: ['requestAnimationFrame', 'cancelAnimationFrame', 'performance'],
        });
        const wrapper = mountDialog();
        press('ArrowRight');
        vi.advanceTimersByTime(1300); // past the hold delay, then a ramping scrub
        release('ArrowRight');
        await nextTick();

        const { start } = confirmedRange(wrapper);
        expect(start).toBeGreaterThan(10.5);
        expect(start * 25).toBeCloseTo(Math.round(start * 25));
        wrapper.unmount();
    });

    it('keeps the cuts at least a second apart', async () => {
        const wrapper = mountDialog();
        press('i');
        for (let i = 0; i < 700; i++) press('ArrowRight', { shiftKey: true });
        await nextTick();
        const range = confirmedRange(wrapper);
        expect(range.end - range.start).toBeCloseTo(1);
        wrapper.unmount();
    });

    it('cancels from the close button', async () => {
        const wrapper = mountDialog();
        await wrapper.get('[aria-label="Close"]').trigger('click');
        expect(wrapper.emitted('cancel')).toHaveLength(1);
        wrapper.unmount();
    });
});
