import { describe, it, expect, vi, beforeEach } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import Home from '../Home.vue';
import { useWorkspaceNav } from '../../composables/useWorkspaceNav';
import { createRouter, createWebHistory } from 'vue-router';
import type { EditSessionV1 } from '../../types';
import { ref } from 'vue';

// Mock Tauri APIs
vi.mock('@tauri-apps/api/core', () => ({
    convertFileSrc: vi.fn((path: string) => path),
    invoke: vi.fn((cmd, args) => {
        if (cmd === 'init_ffmpeg') return Promise.resolve('FFmpeg initialized');
        if (cmd === 'path_exists') return Promise.resolve(args.path !== '/missing/source.mp4');
        if (cmd === 'read_text_file') {
            if (args.path === '/tmp/session.json') {
                return Promise.resolve(JSON.stringify(buildSession('/loaded/from-file.mp4')));
            }
            return Promise.reject(new Error('missing file'));
        }
        if (cmd === 'write_text_file') return Promise.resolve(null);
        return Promise.resolve(null);
    }),
}));

vi.mock('@tauri-apps/api/event', () => ({
    listen: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({
    open: vi.fn(),
    save: vi.fn(),
    ask: vi.fn(),
}));

// Mock useSettings: one shared instance (like the real module-level ref), so
// tests can assert on the app-wide defaults.
const defaultMockSettings = () => ({
    baseUrl: 'https://test.url',
    model: 'test-model',
    enforceJsonSchema: true,
    glossary: '',
    preClipPadding: 0,
    postClipPadding: 0,
    transcriptionBackend: 'llm',
    localEngine: 'parakeet',
    parakeetModelPath: '',
});
const mockSettings = ref<Record<string, unknown>>(defaultMockSettings());
const mockApiKeyStored = ref(true);
const mockOpenRouterKeyStored = ref(false);
vi.mock('../../composables/useSettings', () => ({
    useSettings: () => ({
        settings: mockSettings,
        apiKeyStored: mockApiKeyStored,
        llmKeyStored: mockApiKeyStored,
        openRouterKeyStored: mockOpenRouterKeyStored,
    }),
}));

// Mock Editor component to avoid testing it again
vi.mock('../../components/Editor.vue', () => ({
    default: {
        // Renders the status slot, where the panel shows the segment count.
        template: '<div class="mock-editor"><slot name="status" /></div>',
        props: ['segments', 'getPlayhead'],
    },
}));

// Mock components
vi.mock('../../components/FileSelector.vue', () => ({
    // Renders the missing-media state it's handed, like the real card does.
    default: {
        props: ['modelValue', 'missing'],
        template:
            '<div class="mock-file-selector"><span v-if="missing">Media file missing</span></div>',
    },
}));
vi.mock('../../components/AnalysisSettings.vue', () => ({
    default: { template: '<div class="mock-analysis-settings"></div>' },
}));
vi.mock('../../components/ViralClipsGenerator.vue', () => ({
    default: { template: '<div class="mock-viral-clips-generator"></div>' },
}));
vi.mock('../../components/PodcastGenerator.vue', () => ({
    default: { template: '<div class="mock-podcast-generator"></div>' },
}));
vi.mock('../../components/SubtitleExport.vue', () => ({
    default: { template: '<div class="mock-subtitle-export"></div>' },
}));
vi.mock('../../components/ErrorOverlay.vue', () => ({
    default: { template: '<div class="mock-error-overlay"></div>' },
}));
vi.mock('../../components/StatusBar.vue', () => ({
    default: { template: '<div class="mock-status-bar"></div>' },
}));

const router = createRouter({
    history: createWebHistory(),
    routes: [
        { path: '/', component: Home },
        { path: '/settings', component: { template: '<div>Settings</div>' } },
    ],
});

function buildSession(inputPath = '/tmp/source.mp4'): EditSessionV1 {
    return {
        version: 1,
        savedAt: '2026-04-07T10:00:00.000Z',
        transcriptWorkspace: {
            inputPath,
            segments: [{ start: '00:00', end: '00:02', speaker: 'Speaker 1', text: 'Saved text' }],
            translations: {
                Spanish: [
                    { start: '00:00', end: '00:02', speaker: 'Speaker 1', text: 'Texto guardado' },
                ],
            },
            currentLanguage: 'Original',
            targetLanguage: 'Spanish',
            context: 'saved context',
            speakerCount: 2,
            removeFillerWords: true,
            trimSilence: false,
            reviewAnalysisRange: true,
            analysisRange: null,
            speakerOrder: ['Speaker 1'],
            lastAnalyzedSettings: {
                context: 'saved context',
                glossary: 'AI',
                speakerCount: 2,
                removeFillerWords: true,
                trimSilence: false,
                transcriptionBackend: 'llm',
                localEngine: 'parakeet',
                parakeetModelPath: '',
                crisperSignature: '',
            },
            rawParakeetSegments: [],
            parakeetCacheKey: '',
            settingsSnapshot: {
                glossary: 'AI',
                transcriptionBackend: 'llm',
                localEngine: 'parakeet',
                parakeetModelPath: '',
            },
        },
        clipWorkspace: {
            count: 3,
            minDuration: 10,
            maxDuration: 120,
            topic: 'topic',
            allowSplicing: true,
            clips: [
                { title: 'Clip 1', reason: 'Reason', segments: [{ start: '00:00', end: '00:10' }] },
            ],
            lastExportPath: '/tmp/export',
            includeSubtitles: true,
            fastMode: true,
            trimBoundarySilence: false,
            selectedClipIndices: [0],
        },
        viralClipsWorkspace: {
            count: 3,
            minDuration: 10,
            maxDuration: 120,
            topic: 'viral',
            allowSplicing: false,
            looped: false,
            vertical: false,
            captions: true,
            intensity: 'punchy',
            transitions: null,
            autoEdit: false,
            faces: [],
            faceSearch: null,
            clips: [],
            lastExportPath: '',
            trimBoundarySilence: false,
        },
        podcastWorkspace: {
            minDurationMinutes: 10,
            maxDurationMinutes: 15,
            startPadding: 0.5,
            endPadding: 0.5,
            introPath: '',
            outroPath: '',
            podcastScript: null,
            lastExportPath: '',
        },
    };
}

describe('Home.vue', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        mockSettings.value = defaultMockSettings();
        const storage = new Map<string, string>();
        Object.defineProperty(globalThis, 'localStorage', {
            value: {
                getItem: vi.fn((key: string) => storage.get(key) ?? null),
                setItem: vi.fn((key: string, value: string) => {
                    storage.set(key, value);
                }),
                removeItem: vi.fn((key: string) => {
                    storage.delete(key);
                }),
                clear: vi.fn(() => {
                    storage.clear();
                }),
            },
            configurable: true,
        });
    });

    it('initializes ffmpeg on mount', async () => {
        const { invoke } = await import('@tauri-apps/api/core');
        mount(Home, {
            global: {
                plugins: [router],
            },
        });

        await flushPromises();

        expect(invoke).toHaveBeenCalledWith('init_ffmpeg');
    });

    it('disables transcript-dependent tabs until a transcript exists', async () => {
        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });

        await flushPromises();

        const { state, steps } = useWorkspaceNav();
        expect(state.activeStep).toBe('source');
        expect(steps.value.filter((step) => step.disabled).map((step) => step.id)).toEqual([
            'transcript',
            'clips',
            'podcast',
        ]);
        wrapper.unmount();
    });

    it('activates the transcript tab once a transcript becomes available', async () => {
        localStorage.setItem('home-edit-session-v1', JSON.stringify(buildSession()));

        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });

        await flushPromises();

        const { state, steps } = useWorkspaceNav();
        expect(steps.value.find((step) => step.id === 'transcript')?.disabled).toBe(false);
        expect(state.activeStep).toBe('transcript');
        wrapper.unmount();
    });

    it('restores an autosaved session on mount', async () => {
        localStorage.setItem('home-edit-session-v1', JSON.stringify(buildSession()));

        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });

        await flushPromises();

        expect(wrapper.text()).toContain('Transcript');
        expect(wrapper.text()).toContain('1 segment');
        expect(wrapper.text()).not.toContain('Media file missing');
        expect(wrapper.find('.mock-viral-clips-generator').exists()).toBe(true);
        expect(wrapper.find('.mock-podcast-generator').exists()).toBe(true);
        expect(wrapper.find('.mock-clip-generator').exists()).toBe(false);
        expect(wrapper.find('.mock-clip-list').exists()).toBe(false);
    });

    it('restores project settings from a session without changing the app defaults', async () => {
        const session = buildSession();
        session.transcriptWorkspace.settingsSnapshot = {
            glossary: 'Rust, Tauri',
            transcriptionBackend: 'hybrid',
            localEngine: 'crisper',
            parakeetModelPath: '/models/parakeet',
        };
        localStorage.setItem('home-edit-session-v1', JSON.stringify(session));

        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });
        await flushPromises();

        const vm = wrapper.vm as unknown as { workspaceSettings: Record<string, unknown> };
        expect(vm.workspaceSettings).toMatchObject({
            glossary: 'Rust, Tauri',
            transcriptionBackend: 'hybrid',
            localEngine: 'crisper',
            parakeetModelPath: '/models/parakeet',
        });
        expect(mockSettings.value).toMatchObject(defaultMockSettings());
    });

    it('applies a default changed in Settings to the open project', async () => {
        localStorage.setItem('home-edit-session-v1', JSON.stringify(buildSession()));
        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });
        await flushPromises();

        mockSettings.value.transcriptionBackend = 'local';
        await flushPromises();

        const vm = wrapper.vm as unknown as { workspaceSettings: Record<string, unknown> };
        expect(vm.workspaceSettings.transcriptionBackend).toBe('local');
    });

    it('loads a session file from disk', async () => {
        const { open } = await import('@tauri-apps/plugin-dialog');
        vi.mocked(open).mockResolvedValue('/tmp/session.json');

        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });

        await flushPromises();
        const loadButton = wrapper
            .findAll('button')
            .find((button) => button.text() === 'Load session');
        expect(loadButton).toBeDefined();
        await loadButton!.trigger('click');
        await flushPromises();

        expect(wrapper.text()).toContain('Transcript');
        expect(wrapper.text()).toContain('1 segment');
    });

    it('restores the clips and faces saved with a recording when it is opened', async () => {
        const { invoke } = await import('@tauri-apps/api/core');
        const defaultInvoke = vi.mocked(invoke).getMockImplementation()!;
        const clip = {
            id: 'c1',
            title: 'Saved clip',
            hookLine: 'Hook',
            reason: 'Reason',
            ranges: [{ start: 0, end: 2, role: 'body', firstSegment: 0, lastSegment: 0 }],
            ratings: { hook: 9, standalone: 8, emotion: 7, info: 6, loopContinuity: 0 },
            signals: { speakerChanges: 0, laughs: 0, wordsPerSecond: 2 },
            score: 80,
            looped: false,
            selected: true,
        };
        const faces = [
            { anchors: [{ time: 1, x: 0.5, y: 0.4 }], ignored: true, speaker: { kind: 'auto' } },
        ];
        vi.mocked(invoke).mockImplementation((cmd, args) => {
            const path = (args as { path?: string } | undefined)?.path;
            if (cmd === 'read_text_file' && path === '/tmp/recording.mp4.transcript.json') {
                return Promise.resolve(
                    JSON.stringify({
                        segments: [{ start: '00:00', end: '00:02', speaker: 'A', text: 'Hi' }],
                        viralClips: { clips: [clip], faces, faceSearch: null },
                    }),
                );
            }
            return defaultInvoke(cmd, args);
        });
        localStorage.setItem('home-edit-session-v1', JSON.stringify(buildSession()));

        const wrapper = mount(Home, { global: { plugins: [router] } });
        await flushPromises();
        const vm = wrapper.vm as unknown as {
            inputPath: string;
            viralClipsState: { clips: { title: string }[]; faces: unknown[] };
        };
        vm.inputPath = '/tmp/recording.mp4';
        await flushPromises();

        expect(vm.viralClipsState.clips.map((c) => c.title)).toEqual(['Saved clip']);
        expect(vm.viralClipsState.faces).toEqual(faces);
        vi.mocked(invoke).mockImplementation(defaultInvoke);
    });

    it('keeps the transcript and its sidecar when a re-analysis fails', async () => {
        const { invoke } = await import('@tauri-apps/api/core');
        const defaultInvoke = vi.mocked(invoke).getMockImplementation()!;
        vi.mocked(invoke).mockImplementation((cmd, args) => {
            if (cmd === 'begin_run') return Promise.resolve(7);
            if (cmd === 'prepare_audio_for_ai') return Promise.reject(new Error('ffmpeg exploded'));
            return defaultInvoke(cmd, args);
        });
        localStorage.setItem('home-edit-session-v1', JSON.stringify(buildSession()));

        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });
        await flushPromises();

        await (wrapper.vm as unknown as { processFile: () => Promise<void> }).processFile();
        await flushPromises();
        // Let the debounced autosave fire.
        await new Promise((resolve) => setTimeout(resolve, 900));
        await flushPromises();

        expect(wrapper.text()).toContain('1 segment');
        const emptySidecarWrites = vi.mocked(invoke).mock.calls.filter(([cmd, args]) => {
            if (cmd !== 'write_text_file') return false;
            const { path, content } = args as { path: string; content: string };
            return path.endsWith('.transcript.json') && JSON.parse(content).segments.length === 0;
        });
        expect(emptySidecarWrites).toHaveLength(0);
        vi.mocked(invoke).mockImplementation(defaultInvoke);
    });

    describe('start/end editor before analysis', () => {
        const localSession = () => {
            const session = buildSession();
            session.transcriptWorkspace.settingsSnapshot.transcriptionBackend = 'local';
            return session;
        };

        async function startRun(rangeInvoke: (cmd: string) => unknown) {
            const { invoke } = await import('@tauri-apps/api/core');
            const defaultInvoke = vi.mocked(invoke).getMockImplementation()!;
            vi.mocked(invoke).mockImplementation((cmd, args) => {
                const handled = rangeInvoke(cmd);
                if (handled !== undefined) return Promise.resolve(handled);
                return defaultInvoke(cmd, args);
            });
            localStorage.setItem('home-edit-session-v1', JSON.stringify(localSession()));
            const wrapper = mount(Home, { global: { plugins: [router] } });
            await flushPromises();
            const run = (
                wrapper.vm as unknown as { processFile: () => Promise<void> }
            ).processFile();
            await flushPromises();
            const restore = () => vi.mocked(invoke).mockImplementation(defaultInvoke);
            return { wrapper, run, invoke: vi.mocked(invoke), restore };
        }

        const backend = (cmd: string): unknown => {
            switch (cmd) {
                case 'begin_run':
                    return 7;
                case 'prepare_audio_for_ai':
                    return { path: '/cache/analysis.ogg', size: 1, duration: 600 };
                case 'prepare_preview_audio':
                    return '/cache/analysis_preview.m4a';
                case 'probe_media_info':
                    return {
                        durationSeconds: 600,
                        video: { codec: 'h264', width: 1920, height: 1080, fps: 25 },
                        audio: null,
                    };
                case 'detect_silence':
                    return [
                        { start: 0, end: 12, duration: 12 },
                        { start: 590, end: 600, duration: 10 },
                    ];
                case 'cut_analysis_audio':
                    return { path: '/cache/analysis_range.ogg', size: 1, duration: 578.6 };
                case 'transcribe_with_parakeet':
                    return [{ start: '00:01.000', end: '00:03.000', speaker: 'S1', text: 'Hi' }];
                default:
                    return undefined;
            }
        };

        it('transcribes only the confirmed range and maps times back onto the source', async () => {
            const { wrapper, run, invoke, restore } = await startRun(backend);

            expect(document.querySelector('[data-testid="range-trim-dialog"]')).not.toBeNull();
            document.querySelector<HTMLButtonElement>('[data-testid="range-confirm"]')!.click();
            await run;
            await flushPromises();

            const cut = invoke.mock.calls.find(([cmd]) => cmd === 'cut_analysis_audio');
            const { start, end } = cut![1] as { start: number; end: number };
            expect(start).toBeCloseTo(11.7);
            expect(end).toBeCloseTo(590.3);
            const transcribe = invoke.mock.calls.find(
                ([cmd]) => cmd === 'transcribe_with_parakeet',
            );
            expect((transcribe![1] as { audioPath: string }).audioPath).toBe(
                '/cache/analysis_range.ogg',
            );
            const vm = wrapper.vm as unknown as { segments: { start: string; end: string }[] };
            expect(vm.segments[0].start).toBe('00:12.700');
            expect(vm.segments[0].end).toBe('00:14.700');
            restore();
        });

        it('stops before transcribing when the editor is cancelled', async () => {
            const { wrapper, run, invoke, restore } = await startRun(backend);

            document.querySelector<HTMLButtonElement>('[aria-label="Close"]')!.click();
            await run;
            await flushPromises();

            const commandsCalled = invoke.mock.calls.map(([cmd]) => cmd);
            expect(commandsCalled).not.toContain('cut_analysis_audio');
            expect(commandsCalled).not.toContain('transcribe_with_parakeet');
            expect((wrapper.vm as unknown as { status: string }).status).toBe(
                'Analysis cancelled.',
            );
            restore();
        });
    });

    it('shows a missing-media warning for restored sessions with an invalid source path', async () => {
        localStorage.setItem(
            'home-edit-session-v1',
            JSON.stringify(buildSession('/missing/source.mp4')),
        );

        const wrapper = mount(Home, {
            global: {
                plugins: [router],
            },
        });

        await flushPromises();

        expect(wrapper.text()).toContain('Media file missing');
    });

    it('offers a way to the transcript when it is up to date with the options', async () => {
        localStorage.setItem('home-edit-session-v1', JSON.stringify(buildSession()));
        const wrapper = mount(Home, { global: { plugins: [router] } });
        await flushPromises();

        const { state } = useWorkspaceNav();
        state.activeStep = 'source';
        await flushPromises();

        expect(wrapper.find('[data-testid="analyze-button"]').exists()).toBe(false);
        await wrapper.get('[data-testid="open-transcript"]').trigger('click');
        expect(state.activeStep).toBe('transcript');
        wrapper.unmount();
    });

    it('scrolls the workspace to the top when the step changes', async () => {
        localStorage.setItem('home-edit-session-v1', JSON.stringify(buildSession()));
        const main = document.createElement('main');
        main.id = 'app-main';
        main.scrollTo = vi.fn() as unknown as typeof main.scrollTo;
        document.body.appendChild(main);

        const wrapper = mount(Home, { global: { plugins: [router] } });
        await flushPromises();
        vi.mocked(main.scrollTo).mockClear();

        useWorkspaceNav().state.activeStep = 'clips';
        await flushPromises();

        expect(main.scrollTo).toHaveBeenCalledWith({ top: 0 });
        wrapper.unmount();
        main.remove();
    });
});
