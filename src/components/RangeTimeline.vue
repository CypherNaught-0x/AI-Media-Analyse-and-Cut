<script setup lang="ts">
// One timeline strip of the start/end editor: the kept range between two
// draggable handles, the cut-off parts dimmed, detected silence shaded and the
// playhead while previewing. Shows `viewStart..viewEnd`, so the same strip
// serves as the whole-file overview and as the zoomed detail around a cut.
import { computed, ref } from 'vue';
import type { SilenceInterval } from '../types';
import type { AnalysisRange } from '../utils/analysisRange';

type Edge = 'start' | 'end';

const props = withDefaults(
    defineProps<{
        viewStart: number;
        viewEnd: number;
        range: AnalysisRange;
        selected: Edge;
        silences: SilenceInterval[];
        playhead?: number | null;
        compact?: boolean;
        label: string;
    }>(),
    { playhead: null, compact: false },
);

const emit = defineEmits<{
    select: [edge: Edge];
    move: [edge: Edge, seconds: number];
    drag: [active: boolean];
}>();

const track = ref<HTMLElement | null>(null);
const dragging = ref<Edge | null>(null);

const span = computed(() => Math.max(1e-6, props.viewEnd - props.viewStart));

/** Position of `seconds` as a percentage of the strip, clamped to it. */
function pct(seconds: number): number {
    return Math.min(100, Math.max(0, ((seconds - props.viewStart) / span.value) * 100));
}

function inView(seconds: number): boolean {
    return seconds >= props.viewStart && seconds <= props.viewEnd;
}

const visibleSilences = computed(() =>
    props.silences
        .filter((s) => s.end > props.viewStart && s.start < props.viewEnd)
        .map((s) => ({ left: pct(s.start), width: pct(s.end) - pct(s.start) })),
);

const TICK_STEPS = [0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600];
const ticks = computed(() => {
    const step = TICK_STEPS.find((s) => span.value / s <= 10) ?? 3600;
    const first = Math.ceil(props.viewStart / step) * step;
    const out: { left: number; label: string }[] = [];
    for (let t = first; t <= props.viewEnd + 1e-9; t += step) {
        out.push({ left: pct(t), label: tickLabel(t, step) });
    }
    return out;
});

function tickLabel(seconds: number, step: number): string {
    const whole = Math.floor(seconds + 1e-6);
    const h = Math.floor(whole / 3600);
    const m = Math.floor((whole % 3600) / 60);
    const s = whole % 60;
    const pad = (n: number) => String(n).padStart(2, '0');
    const clock = h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
    if (step >= 1) return clock;
    const tenths = Math.round((seconds - whole) * 10);
    return `${clock}.${tenths}`;
}

function timeAt(clientX: number): number {
    const rect = track.value?.getBoundingClientRect();
    if (!rect || rect.width === 0) return props.viewStart;
    const fraction = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    return props.viewStart + fraction * span.value;
}

/** The handle nearer to `seconds`; a click on the track grabs that one. */
function nearestEdge(seconds: number): Edge {
    return Math.abs(seconds - props.range.start) <= Math.abs(seconds - props.range.end)
        ? 'start'
        : 'end';
}

function onPointerDown(event: PointerEvent, edge?: Edge) {
    if (event.button !== 0) return;
    event.preventDefault();
    const seconds = timeAt(event.clientX);
    const target = edge ?? nearestEdge(seconds);
    emit('select', target);
    if (!edge) emit('move', target, seconds);
    dragging.value = target;
    track.value?.setPointerCapture(event.pointerId);
    emit('drag', true);
}

function onPointerMove(event: PointerEvent) {
    if (dragging.value) emit('move', dragging.value, timeAt(event.clientX));
}

function onPointerUp(event: PointerEvent) {
    if (!dragging.value) return;
    dragging.value = null;
    if (track.value?.hasPointerCapture(event.pointerId)) {
        track.value.releasePointerCapture(event.pointerId);
    }
    emit('drag', false);
}
</script>

<template>
    <div class="select-none">
        <div
            ref="track"
            class="relative cursor-pointer touch-none overflow-hidden rounded-md border border-line bg-well"
            :class="compact ? 'h-9' : 'h-12'"
            :aria-label="label"
            role="group"
            :data-testid="`range-timeline-${compact ? 'detail' : 'overview'}`"
            @pointerdown="onPointerDown($event)"
            @pointermove="onPointerMove"
            @pointerup="onPointerUp"
            @pointercancel="onPointerUp"
        >
            <!-- Detected silence. -->
            <div
                v-for="(s, i) in visibleSilences"
                :key="i"
                class="pointer-events-none absolute inset-y-0 bg-fg-faint/15"
                :style="{ left: `${s.left}%`, width: `${s.width}%` }"
            ></div>

            <!-- The kept range, and the dimmed parts that get cut off. -->
            <div
                class="pointer-events-none absolute inset-y-0 border-y-2 border-accent/70 bg-accent/10"
                :style="{
                    left: `${pct(range.start)}%`,
                    width: `${pct(range.end) - pct(range.start)}%`,
                }"
            ></div>
            <div
                class="pointer-events-none absolute inset-y-0 left-0 bg-black/55"
                :style="{ width: `${pct(range.start)}%` }"
            ></div>
            <div
                class="pointer-events-none absolute inset-y-0 right-0 bg-black/55"
                :style="{ width: `${100 - pct(range.end)}%` }"
            ></div>

            <!-- Playhead while previewing. -->
            <div
                v-if="playhead !== null && inView(playhead)"
                class="pointer-events-none absolute inset-y-0 w-px bg-fg"
                :style="{ left: `${pct(playhead)}%` }"
            ></div>

            <!-- Handles; the hit area is wider than the line. -->
            <template v-for="edge in ['start', 'end'] as const" :key="edge">
                <div
                    v-if="inView(range[edge])"
                    class="absolute inset-y-0 z-10 flex w-4 -translate-x-1/2 cursor-ew-resize justify-center"
                    :style="{ left: `${pct(range[edge])}%` }"
                    role="slider"
                    :aria-label="edge === 'start' ? 'Start' : 'End'"
                    :aria-valuenow="Number(range[edge].toFixed(3))"
                    :aria-valuemin="0"
                    :data-selected="selected === edge"
                    :data-testid="`range-handle-${edge}`"
                    @pointerdown.stop="onPointerDown($event, edge)"
                >
                    <div
                        class="h-full w-0.5"
                        :class="selected === edge ? 'bg-accent' : 'bg-fg-muted'"
                    ></div>
                    <div
                        class="absolute top-0 h-3 w-2.5 rounded-b-sm"
                        :class="[
                            selected === edge ? 'bg-accent' : 'bg-fg-muted',
                            edge === 'start' ? 'left-1/2' : 'right-1/2',
                        ]"
                    ></div>
                </div>
            </template>
        </div>

        <!-- Time ruler. -->
        <div class="relative mt-1 h-4 font-mono text-[10px] text-fg-subtle">
            <span
                v-for="tick in ticks"
                :key="tick.left"
                class="absolute -translate-x-1/2 whitespace-nowrap"
                :style="{ left: `${tick.left}%` }"
                >{{ tick.label }}</span
            >
        </div>
    </div>
</template>
