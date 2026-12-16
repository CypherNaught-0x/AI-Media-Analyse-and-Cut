<script setup lang="ts">
// Start/end editor shown before analysis: a preview of the frame at the
// selected cut, a whole-file timeline and a zoomed one around the cut.
// Handles move with the mouse; ←/→ step the selected cut one frame, and
// holding them scrubs, faster the longer they are held.
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { AudioLines, ChevronLeft, ChevronRight, Pause, Play } from '@lucide/vue';
import UiDialog from './ui/UiDialog.vue';
import RangeTimeline from './RangeTimeline.vue';
import type { SilenceInterval } from '../types';
import {
    FALLBACK_FPS,
    formatTimecode,
    holdScrubSpeed,
    isWholeFile,
    moveRangeEdge,
    snapToFrame,
    stepFrames,
    type AnalysisRange,
} from '../utils/analysisRange';
import { formatDuration } from '../composables/useTimeFormat';
import { mediaUrl } from '../utils/mediaUrl';

type Edge = 'start' | 'end';

const props = withDefaults(
    defineProps<{
        open: boolean;
        /** What the preview plays: the source video, or audio for audio-only media. */
        mediaPath: string;
        hasVideo: boolean;
        duration: number;
        fps: number | null;
        initialRange: AnalysisRange;
        suggestedRange: AnalysisRange;
        silences: SilenceInterval[];
        teleport?: boolean;
    }>(),
    { teleport: true },
);

const emit = defineEmits<{
    confirm: [range: AnalysisRange];
    cancel: [];
}>();

/** Seconds the zoomed timeline shows around the selected cut. */
const DETAIL_SPAN_SECONDS = 20;
/** Previewing the end plays this much before it. */
const END_PREROLL_SECONDS = 3;

const rate = computed(() => (props.fps && props.fps > 0 ? props.fps : FALLBACK_FPS));
const frameSeconds = computed(() => 1 / rate.value);
const withHours = computed(() => props.duration >= 3600);

const range = ref<AnalysisRange>({ ...props.initialRange });
const selected = ref<Edge>('start');
const surface = ref<HTMLElement | null>(null);

function setEdge(edge: Edge, seconds: number) {
    range.value = moveRangeEdge(range.value, edge, seconds, props.duration);
}

function select(edge: Edge) {
    selected.value = edge;
}

function selectAndFocus(edge: Edge) {
    select(edge);
    surface.value?.focus();
}

function moveSnapped(edge: Edge, seconds: number) {
    setEdge(edge, snapToFrame(seconds, rate.value));
}

function nudge(edge: Edge, frames: number) {
    pause();
    select(edge);
    setEdge(edge, stepFrames(range.value[edge], rate.value, frames));
    surface.value?.focus();
}

const selectedTime = computed(() => range.value[selected.value]);
const timecode = (seconds: number) => formatTimecode(seconds, rate.value, withHours.value);

// ---- Zoomed timeline: centred on the selected cut, but held still while it
// is being dragged, so the handle follows the pointer. ----
const detailCenter = ref(0);
const detailDragging = ref(false);
watch(
    [selectedTime, detailDragging],
    () => {
        if (!detailDragging.value) detailCenter.value = selectedTime.value;
    },
    { immediate: true },
);
const detailView = computed(() => {
    const span = Math.min(DETAIL_SPAN_SECONDS, props.duration);
    const start = Math.min(
        Math.max(0, detailCenter.value - span / 2),
        Math.max(0, props.duration - span),
    );
    return { start, end: start + span };
});

// ---- Video preview ----
const video = ref<HTMLVideoElement | null>(null);
const previewError = ref(false);
const playing = ref(false);
const playhead = ref<number | null>(null);
let stopAt: number | null = null;
let playheadFrame = 0;
let seeking = false;
let pendingSeek: number | null = null;

/** The frame the preview shows: the first kept one, or the last kept one. */
const previewTime = computed(() =>
    selected.value === 'start'
        ? range.value.start
        : Math.max(range.value.start, range.value.end - frameSeconds.value),
);

/** Seeks to `seconds`, dropping intermediate targets while a seek is running. */
function seekTo(seconds: number) {
    const element = video.value;
    if (!element || previewError.value) return;
    if (seeking) {
        pendingSeek = seconds;
        return;
    }
    seeking = true;
    element.currentTime = seconds;
}

function onSeeked() {
    seeking = false;
    if (pendingSeek !== null && !playing.value) {
        const next = pendingSeek;
        pendingSeek = null;
        seekTo(next);
    }
}

function onVideoError() {
    previewError.value = true;
    seeking = false;
    pendingSeek = null;
}

watch(previewTime, (seconds) => {
    if (!playing.value) seekTo(seconds);
});

function togglePlay() {
    const element = video.value;
    if (!element || previewError.value) return;
    if (!element.paused) {
        pause();
        return;
    }
    const from =
        selected.value === 'start'
            ? range.value.start
            : Math.max(range.value.start, range.value.end - END_PREROLL_SECONDS);
    stopAt = selected.value === 'end' ? range.value.end : null;
    seeking = false;
    pendingSeek = null;
    element.currentTime = from;
    void element.play().catch(() => {
        playing.value = false;
    });
}

function pause() {
    video.value?.pause();
}

function trackPlayhead() {
    const element = video.value;
    if (!element || !playing.value) return;
    playhead.value = element.currentTime;
    if (stopAt !== null && element.currentTime >= stopAt) {
        pause();
        return;
    }
    playheadFrame = requestAnimationFrame(trackPlayhead);
}

function onPlay() {
    playing.value = true;
    playheadFrame = requestAnimationFrame(trackPlayhead);
}

function onPause() {
    playing.value = false;
    playhead.value = null;
    stopAt = null;
    cancelAnimationFrame(playheadFrame);
    // Back to the cut frame, so the preview always shows what will be kept.
    seekTo(previewTime.value);
}

// ---- Keyboard: ←/→ one frame, held to scrub; Shift for a second ----
let hold: { dir: 1 | -1; since: number; last: number; frame: number } | null = null;

function holdTick(now: number) {
    if (!hold) return;
    const speed = holdScrubSpeed(now - hold.since);
    const dt = (now - hold.last) / 1000;
    hold.last = now;
    if (speed > 0) {
        setEdge(selected.value, selectedTime.value + hold.dir * speed * dt);
    }
    hold.frame = requestAnimationFrame(holdTick);
}

function startHold(dir: 1 | -1) {
    stopHold(false);
    const now = performance.now();
    hold = { dir, since: now, last: now, frame: requestAnimationFrame(holdTick) };
}

function stopHold(snap: boolean) {
    if (!hold) return;
    cancelAnimationFrame(hold.frame);
    hold = null;
    if (snap) setEdge(selected.value, snapToFrame(selectedTime.value, rate.value));
}

function isControl(target: EventTarget | null): boolean {
    return target instanceof HTMLElement && !!target.closest('button, input, textarea, select');
}

function onKeydown(event: KeyboardEvent) {
    if (!props.open || event.metaKey || event.ctrlKey || event.altKey) return;
    const { key } = event;

    if (key === 'ArrowLeft' || key === 'ArrowRight') {
        event.preventDefault();
        const dir = key === 'ArrowRight' ? 1 : -1;
        if (event.shiftKey) {
            pause();
            stopHold(false);
            setEdge(selected.value, snapToFrame(selectedTime.value + dir, rate.value));
            return;
        }
        // Key repeat is replaced by our own, smoother scrub.
        if (event.repeat) return;
        pause();
        setEdge(selected.value, stepFrames(selectedTime.value, rate.value, dir));
        startHold(dir);
        return;
    }

    const lower = key.toLowerCase();
    if (lower === 'i' || key === '[') {
        event.preventDefault();
        select('start');
    } else if (lower === 'o' || key === ']') {
        event.preventDefault();
        select('end');
    } else if (key === 'ArrowUp' || key === 'ArrowDown') {
        event.preventDefault();
        select(selected.value === 'start' ? 'end' : 'start');
    } else if (key === ' ' && !isControl(event.target)) {
        event.preventDefault();
        togglePlay();
    } else if (key === 'Enter' && !isControl(event.target)) {
        event.preventDefault();
        confirm();
    }
}

function onKeyup(event: KeyboardEvent) {
    if (
        hold &&
        ((event.key === 'ArrowLeft' && hold.dir === -1) ||
            (event.key === 'ArrowRight' && hold.dir === 1))
    ) {
        stopHold(true);
    }
}

function onWindowBlur() {
    stopHold(true);
}

function attachKeys() {
    window.addEventListener('keydown', onKeydown, true);
    window.addEventListener('keyup', onKeyup, true);
    window.addEventListener('blur', onWindowBlur);
}

function detachKeys() {
    window.removeEventListener('keydown', onKeydown, true);
    window.removeEventListener('keyup', onKeyup, true);
    window.removeEventListener('blur', onWindowBlur);
    stopHold(false);
}

watch(
    () => props.open,
    async (open) => {
        if (open) {
            range.value = { ...props.initialRange };
            selected.value = 'start';
            previewError.value = false;
            attachKeys();
            await nextTick();
            seekTo(previewTime.value);
        } else {
            detachKeys();
            pause();
        }
    },
    { immediate: true },
);

onBeforeUnmount(() => {
    detachKeys();
    cancelAnimationFrame(playheadFrame);
});

// ---- Summary and actions ----
const keptSeconds = computed(() => range.value.end - range.value.start);
const isSuggested = computed(
    () =>
        Math.abs(range.value.start - props.suggestedRange.start) < 1e-6 &&
        Math.abs(range.value.end - props.suggestedRange.end) < 1e-6,
);
const keepsWholeFile = computed(() => isWholeFile(range.value, props.duration));

function resetToSuggestion() {
    range.value = { ...props.suggestedRange };
}

function useWholeFile() {
    range.value = { start: 0, end: props.duration };
}

function confirm() {
    stopHold(true);
    pause();
    emit('confirm', { ...range.value });
}

function cancel() {
    stopHold(false);
    pause();
    emit('cancel');
}

const edges: { edge: Edge; label: string; caption: string }[] = [
    { edge: 'start', label: 'Start', caption: 'First frame kept' },
    { edge: 'end', label: 'End', caption: 'Last frame kept' },
];
</script>

<template>
    <UiDialog
        :open="open"
        title="Set start and end"
        description="Only this part of the recording is analyzed. The suggestion skips silence at the beginning and end."
        size="xl"
        :teleport="teleport"
        @close="cancel"
    >
        <div class="space-y-4" data-testid="range-trim-dialog">
            <!-- Preview of the frame at the selected cut. -->
            <div class="relative overflow-hidden rounded-lg border border-line bg-black">
                <video
                    v-if="mediaPath"
                    ref="video"
                    :src="mediaUrl(mediaPath)"
                    preload="auto"
                    playsinline
                    class="mx-auto block w-full object-contain"
                    :class="hasVideo && !previewError ? 'aspect-video max-h-[40vh]' : 'h-0'"
                    @loadedmetadata="seekTo(previewTime)"
                    @seeked="onSeeked"
                    @play="onPlay"
                    @pause="onPause"
                    @error="onVideoError"
                ></video>
                <div
                    v-if="!hasVideo || previewError"
                    class="flex h-28 flex-col items-center justify-center gap-1.5 text-fg-muted"
                >
                    <AudioLines class="h-5 w-5" aria-hidden="true" />
                    <p class="text-[12px]">
                        {{
                            previewError
                                ? 'No picture preview for this format. The timeline still works.'
                                : 'Audio only. Press Space to listen at the cut.'
                        }}
                    </p>
                </div>
                <div
                    class="pointer-events-none absolute top-2 left-2 rounded bg-black/70 px-2 py-1 font-mono text-[11px] text-fg"
                >
                    {{ edges.find((e) => e.edge === selected)?.caption }} ·
                    {{ timecode(selectedTime) }}
                </div>
                <button
                    type="button"
                    class="btn-secondary btn-sm absolute right-2 bottom-2"
                    :disabled="previewError || !mediaPath"
                    :aria-label="playing ? 'Pause' : 'Play at the cut'"
                    data-testid="range-play"
                    @click="togglePlay"
                >
                    <Pause v-if="playing" aria-hidden="true" />
                    <Play v-else aria-hidden="true" />
                    {{
                        playing ? 'Pause' : selected === 'start' ? 'Play from start' : 'Play to end'
                    }}
                </button>
            </div>

            <!-- The two cuts. -->
            <div class="grid grid-cols-2 gap-3">
                <div v-for="item in edges" :key="item.edge" class="flex items-stretch gap-1">
                    <button
                        type="button"
                        class="btn-ghost btn-sm btn-icon self-center"
                        :aria-label="`${item.label} one frame earlier`"
                        @click="nudge(item.edge, -1)"
                    >
                        <ChevronLeft aria-hidden="true" />
                    </button>
                    <button
                        type="button"
                        class="well flex flex-1 flex-col items-start px-3 py-2 text-left transition-colors"
                        :class="
                            selected === item.edge
                                ? 'ring-2 ring-accent'
                                : 'hover:border-line-strong'
                        "
                        :aria-pressed="selected === item.edge"
                        :data-testid="`range-select-${item.edge}`"
                        @click="selectAndFocus(item.edge)"
                    >
                        <span class="field-label mb-0.5">{{ item.label }}</span>
                        <span class="font-mono text-[15px] text-fg">{{
                            timecode(range[item.edge])
                        }}</span>
                    </button>
                    <button
                        type="button"
                        class="btn-ghost btn-sm btn-icon self-center"
                        :aria-label="`${item.label} one frame later`"
                        @click="nudge(item.edge, 1)"
                    >
                        <ChevronRight aria-hidden="true" />
                    </button>
                </div>
            </div>

            <!-- Timelines; this wrapper takes the keyboard focus. -->
            <div
                ref="surface"
                tabindex="0"
                data-autofocus
                class="-m-1.5 space-y-3 rounded-md p-1.5 outline-none focus-visible:ring-2 focus-visible:ring-accent/60"
                aria-label="Start and end timelines. Arrow keys move the selected cut one frame; hold to scrub."
            >
                <div>
                    <p class="field-label">Whole recording</p>
                    <RangeTimeline
                        label="Whole recording"
                        :view-start="0"
                        :view-end="duration"
                        :range="range"
                        :selected="selected"
                        :silences="silences"
                        :playhead="playhead"
                        @select="select"
                        @move="moveSnapped"
                    />
                </div>
                <div>
                    <p class="field-label">
                        Around the {{ selected === 'start' ? 'start' : 'end' }} ({{
                            DETAIL_SPAN_SECONDS
                        }}
                        s)
                    </p>
                    <RangeTimeline
                        label="Zoomed around the selected cut"
                        compact
                        :view-start="detailView.start"
                        :view-end="detailView.end"
                        :range="range"
                        :selected="selected"
                        :silences="silences"
                        :playhead="playhead"
                        @select="select"
                        @move="moveSnapped"
                        @drag="detailDragging = $event"
                    />
                </div>
            </div>

            <p class="hint" data-testid="range-summary">
                Keeps {{ formatDuration(keptSeconds) }} of {{ formatDuration(duration) }}.
                <template v-if="!keepsWholeFile">
                    Cuts {{ formatDuration(range.start) }} at the start and
                    {{ formatDuration(duration - range.end) }} at the end.
                </template>
            </p>
            <p class="hint">
                <kbd class="kbd">←</kbd> <kbd class="kbd">→</kbd> one frame, hold to scrub ·
                <kbd class="kbd">Shift</kbd> one second · <kbd class="kbd">↑</kbd>
                <kbd class="kbd">↓</kbd> or <kbd class="kbd">I</kbd> <kbd class="kbd">O</kbd> switch
                cut · <kbd class="kbd">Space</kbd> play · <kbd class="kbd">Enter</kbd> analyze
            </p>
        </div>

        <template #footer>
            <div class="mr-auto flex gap-2">
                <button
                    type="button"
                    class="btn-ghost"
                    :disabled="isSuggested"
                    data-testid="range-reset"
                    @click="resetToSuggestion"
                >
                    Reset to suggestion
                </button>
                <button
                    type="button"
                    class="btn-ghost"
                    :disabled="keepsWholeFile"
                    data-testid="range-whole-file"
                    @click="useWholeFile"
                >
                    Whole file
                </button>
            </div>
            <button type="button" class="btn-secondary" @click="cancel">Cancel</button>
            <button type="button" class="btn-primary" data-testid="range-confirm" @click="confirm">
                {{ keepsWholeFile ? 'Analyze whole file' : 'Analyze this range' }}
            </button>
        </template>
    </UiDialog>
</template>
