// Strict IPC contracts, filter schemas, adapter interfaces, and DOM/Window
// augmentations shared across RotMaxxing's injected WebView2 scripts.

/** Exact set of host shortcut keys accepted by `ALLOWED_KEYS` in `src/ipc.rs`. */
export type AllowedKey =
  | 'tiktok'
  | 'instagram'
  | 'downloads'
  | 'settings'
  | 'address'
  | 'download'
  | 'download_clipboard'
  | 'pip'
  | 'fullscreen'
  | 'topmost'
  | 'cleanlink'
  | 'framegrab'
  | 'cleanview'
  | 'splitview'
  | 'reload'
  | 'back'
  | 'forward';

/** Discriminated union mirroring `SiteMsg` in `src/ipc.rs`. */
export type SiteMsg =
  | { t: 'theme'; bg: string }
  | { t: 'toast'; msg: string }
  | { t: 'frame'; data: string }
  | { t: 'pipbusy' }
  | { t: 'pipsettled' }
  | {
      t: 'pipstate';
      open: boolean;
      liked: boolean;
      saved: boolean;
      canLike: boolean;
      canSave: boolean;
      volume: number;
      muted: boolean;
    }
  | { t: 'hidden'; n: number }
  | { t: 'url'; u: string }
  | {
      t: 'dl';
      url: string;
      video?: boolean;
      images: string[];
      name?: string;
    }
  | { t: 'key'; k: AllowedKey };

/** Filter settings persisted by `src/store.rs` and injected via `__RD_DEFAULT_FILTERS`. */
export interface Filters {
  hideSponsored?: boolean;
  hideSuggested?: boolean;
  hideReelsTab?: boolean;
  hideExplore?: boolean;
  hideLive?: boolean;
  hideShop?: boolean;
  hideCounts?: boolean;
  grayscale?: boolean;
  autoAdvance?: boolean;
  mutedKeywords?: string;
  volumeCap?: number;
  lockPipSize?: boolean;
  dmsOnlyInstagram?: boolean;
}

export type SiteId = 'tiktok' | 'instagram';

export type ActionKind = 'like' | 'save';

export type PipActionKind =
  | 'next'
  | 'prev'
  | 'download'
  | 'mute_toggle'
  | 'vol_up'
  | 'vol_down'
  | 'playpause'
  | ActionKind
  | `vol:${number}`;

export interface ActionTarget {
  btn: HTMLElement;
  active: boolean;
}

export interface SiteAdapter {
  readonly id: SiteId;
  cssRules?: (filters: Filters, hide: (sel: string) => void, rules: string[]) => void;
  feedItem: (el: Element | null) => Element | null;
  scanDownloads?: (full?: boolean) => void;
  downloadCurrent: () => void | Promise<void>;
  action: (kind: ActionKind) => ActionTarget | null;
  skip: (dir: number) => void;
  onStart?: () => void;
  onUrlChange?: () => void;
}

export interface TikTokAdStats {
  dropped: number;
  seen: number;
  sample: string[][];
}

export interface WebViewIpc {
  postMessage(message: string): void;
}

export interface ChromeWebView {
  postMessage(message: unknown): void;
}

declare global {
  interface Window {
    ipc?: WebViewIpc;
    chrome?: {
      webview?: ChromeWebView;
    };
    __rotmaxxing?: boolean;
    __RD_DEFAULT_FILTERS?: Filters;
    __RD_CUSTOM_CSS?: string;
    __RD_RAM_SAVER?: boolean;
    __rdSetFilters?: (filters: Filters | null | undefined) => void;
    __rdSetRamSaver?: (on: boolean) => void;
    __rdSkip?: (dir: number) => void;
    __rdSetPipMuted?: (muted: boolean | null) => void;
    __rdPipMedia?: () => HTMLMediaElement | null;
    __rdBindPipButtons?: () => void;
    __rdPipAction?: (kind: PipActionKind | string) => 'ok' | 'none';
    __rdSetSpeed?: (rate: number) => void;
    __rdToggleClean?: () => void;
    __rdGrabFrame?: () => void;
    __rdMirrorVideo?: HTMLVideoElement | null;
    __rdPhotoPipMirror?: HTMLVideoElement | null;
    __rdPhotoPip?: (from?: HTMLVideoElement) => Promise<'ok' | 'none'>;
    __rdPipWindow?: PictureInPictureWindow | null;
    __rdUserPaused?: boolean;
    __rdAds?: TikTokAdStats;
  }

  interface HTMLMediaElement {
    __rdMirror?: boolean;
    __rdSyncingPlay?: boolean;
    __rdSyncing?: boolean;
    __rdKick?: () => void;
    __rdLastFrame?: number;
    __rdAutoPlayed?: boolean;
    __rdSeek?: number;
    __rdLast?: number;
    __rdBlurMuted?: boolean;
  }

  interface HTMLImageElement {
    __retried?: boolean;
  }

  interface HTMLCanvasElement {
    captureStream(frameRequestRate?: number): MediaStream;
  }

  interface XMLHttpRequest {
    __rdFeed?: boolean;
    __rdClean?: string | null;
    __rdCleanJson?: unknown;
    __rdIgUrl?: string;
  }
}

export {};
